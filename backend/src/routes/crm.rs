use super::*;
use crate::{audit, auth::Auth};
use axum::{extract::{Path, Query, State}, http::StatusCode, routing::{get, post}};
use std::collections::HashMap;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/companies", get(list_companies).post(create_company))
        .route("/companies/{id}", get(get_company).put(update_company).delete(delete_company))
        .route("/contacts", get(list_contacts).post(create_contact))
        .route("/contacts/{id}", get(get_contact).put(update_contact).delete(delete_contact))
        .route("/contacts/{id}/erase", post(erase_contact))
        .route("/contacts/{id}/export", get(export_contact))
}

async fn list_companies(State(st): State<AppState>, a: Auth, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let like = format!("%{}%", q.get("q").cloned().unwrap_or_default());
    let limit: i64 = q.get("limit").and_then(|l| l.parse().ok()).unwrap_or(100).min(500);
    let offset: i64 = q.get("offset").and_then(|l| l.parse().ok()).unwrap_or(0);
    let items: Value = sqlx::query_scalar(&list_sql("SELECT c.*, (SELECT count(*) FROM contacts x WHERE x.company_id=c.id AND x.erased_at IS NULL) AS contact_count,
        (SELECT coalesce(sum((totals->>'tcv')::numeric),0) FROM quotes qq WHERE qq.company_id=c.id AND qq.status='accepted') AS won_value
        FROM companies c WHERE c.org_id=$1 AND c.name ILIKE $2 ORDER BY c.name LIMIT $3 OFFSET $4")).bind(a.org_id).bind(&like).bind(limit).bind(offset).fetch_one(&st.pool).await?;
    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM companies WHERE org_id=$1 AND name ILIKE $2").bind(a.org_id).bind(&like).fetch_one(&st.pool).await?;
    Ok(Json(json!({"items": items, "total": total})))
}

async fn create_company(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let id: Uuid = sqlx::query_scalar("INSERT INTO companies (org_id, name, domain, industry, country, vat_number, owner_id) VALUES ($1,$2,$3,$4,$5,$6,$7) RETURNING id")
        .bind(a.org_id).bind(req_s(&b, "name")?).bind(s(&b, "domain")).bind(s(&b, "industry")).bind(s(&b, "country")).bind(s(&b, "vat_number")).bind(a.user_id).fetch_one(&st.pool).await?;
    crate::worker::emit(&st.pool, a.org_id, "crm.record_updated", json!({"type":"company","id": id})).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id}))))
}

async fn get_company(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let v: Option<Value> = sqlx::query_scalar(&one_sql("SELECT c.*,
        (SELECT coalesce(json_agg(x),'[]') FROM (SELECT id, first_name, last_name, email, title FROM contacts WHERE company_id=c.id AND erased_at IS NULL) x) AS contacts,
        (SELECT coalesce(json_agg(x),'[]') FROM (SELECT id, number, status, totals->>'tcv' AS tcv, created_at FROM quotes WHERE company_id=c.id ORDER BY created_at DESC) x) AS quotes,
        (SELECT coalesce(json_agg(x),'[]') FROM (SELECT id, title, status, expiration_date FROM contracts WHERE counterparty_company_id=c.id) x) AS contracts
        FROM companies c WHERE c.id=$1 AND c.org_id=$2")).bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    v.map(Json).ok_or(AppError::NotFound)
}

async fn update_company(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let n = sqlx::query("UPDATE companies SET name=coalesce($3,name), domain=coalesce($4,domain), industry=coalesce($5,industry), country=coalesce($6,country), vat_number=coalesce($7,vat_number), updated_at=now() WHERE id=$1 AND org_id=$2")
        .bind(id).bind(a.org_id).bind(s(&b, "name")).bind(s(&b, "domain")).bind(s(&b, "industry")).bind(s(&b, "country")).bind(s(&b, "vat_number")).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    crate::worker::emit(&st.pool, a.org_id, "crm.record_updated", json!({"type":"company","id": id})).await?;
    Ok(Json(json!({"ok": true})))
}

async fn delete_company(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let n = sqlx::query("DELETE FROM companies WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    Ok(Json(json!({"ok": true})))
}

async fn list_contacts(State(st): State<AppState>, a: Auth, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let like = format!("%{}%", q.get("q").cloned().unwrap_or_default());
    let limit: i64 = q.get("limit").and_then(|l| l.parse().ok()).unwrap_or(100).min(500);
    let offset: i64 = q.get("offset").and_then(|l| l.parse().ok()).unwrap_or(0);
    let items: Value = sqlx::query_scalar(&list_sql("SELECT c.id, c.first_name, c.last_name, c.email, c.phone, c.title, c.company_id, co.name AS company_name, c.marketing_consent, c.tags, c.created_at
        FROM contacts c LEFT JOIN companies co ON co.id=c.company_id WHERE c.org_id=$1 AND c.erased_at IS NULL AND (c.first_name || ' ' || c.last_name ILIKE $2 OR c.email ILIKE $2 OR co.name ILIKE $2)
        ORDER BY c.last_name, c.first_name LIMIT $3 OFFSET $4")).bind(a.org_id).bind(&like).bind(limit).bind(offset).fetch_one(&st.pool).await?;
    let total: i64 = sqlx::query_scalar("SELECT count(*) FROM contacts c LEFT JOIN companies co ON co.id=c.company_id WHERE c.org_id=$1 AND c.erased_at IS NULL AND (c.first_name || ' ' || c.last_name ILIKE $2 OR c.email ILIKE $2 OR co.name ILIKE $2)").bind(a.org_id).bind(&like).fetch_one(&st.pool).await?;
    Ok(Json(json!({"items": items, "total": total})))
}

async fn owned_company(st: &AppState, org: Uuid, id: Option<String>) -> AppResult<Option<Uuid>> {
    match id.filter(|x| !x.is_empty()) {
        None => Ok(None),
        Some(cid) => { let cid = parse_uuid(&cid)?; let ok: Option<Uuid> = sqlx::query_scalar("SELECT id FROM companies WHERE id=$1 AND org_id=$2").bind(cid).bind(org).fetch_optional(&st.pool).await?; ok.map(Some).ok_or(AppError::BadRequest("company not found".into())) }
    }
}

async fn create_contact(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let email = req_s(&b, "email")?.to_lowercase();
    if !valid_email(&email) { return Err(AppError::BadRequest("invalid email".into())); }
    let company = owned_company(&st, a.org_id, s(&b, "company_id")).await?;
    let id: Uuid = sqlx::query_scalar("INSERT INTO contacts (org_id, company_id, first_name, last_name, email, phone, title, marketing_consent, tags) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9) RETURNING id")
        .bind(a.org_id).bind(company).bind(req_s(&b, "first_name")?).bind(s(&b, "last_name").unwrap_or_default()).bind(&email).bind(s(&b, "phone")).bind(s(&b, "title"))
        .bind(b.get("marketing_consent").and_then(|v| v.as_bool()).unwrap_or(false)).bind(clean_tags(&b["tags"]).unwrap_or_default()).fetch_one(&st.pool).await?;
    crate::worker::emit(&st.pool, a.org_id, "crm.record_updated", json!({"type":"contact","id": id})).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id}))))
}

async fn get_contact(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let v: Option<Value> = sqlx::query_scalar(&one_sql("SELECT c.*, co.name AS company_name,
        (SELECT coalesce(json_agg(x),'[]') FROM (SELECT d.id, d.title, d.status, r.status AS recipient_status FROM recipients r JOIN documents d ON d.id=r.document_id WHERE r.contact_id=c.id) x) AS documents
        FROM contacts c LEFT JOIN companies co ON co.id=c.company_id WHERE c.id=$1 AND c.org_id=$2 AND c.erased_at IS NULL")).bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    v.map(Json).ok_or(AppError::NotFound)
}

async fn update_contact(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    if let Some(e) = s(&b, "email") { if !valid_email(&e) { return Err(AppError::BadRequest("invalid email".into())); } }
    let company = owned_company(&st, a.org_id, s(&b, "company_id")).await?;
    let n = sqlx::query("UPDATE contacts SET first_name=coalesce($3,first_name), last_name=coalesce($4,last_name), email=coalesce($5,email), phone=coalesce($6,phone), title=coalesce($7,title), company_id=coalesce($8,company_id), marketing_consent=coalesce($9,marketing_consent), updated_at=now() WHERE id=$1 AND org_id=$2 AND erased_at IS NULL")
        .bind(id).bind(a.org_id).bind(s(&b, "first_name")).bind(s(&b, "last_name")).bind(s(&b, "email").map(|e| e.to_lowercase())).bind(s(&b, "phone")).bind(s(&b, "title")).bind(company)
        .bind(b.get("marketing_consent").and_then(|v| v.as_bool())).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    if let Some(tags) = clean_tags(&b["tags"]) { sqlx::query("UPDATE contacts SET tags=$3 WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(tags).execute(&st.pool).await?; }
    crate::worker::emit(&st.pool, a.org_id, "crm.record_updated", json!({"type":"contact","id": id})).await?;
    Ok(Json(json!({"ok": true})))
}

async fn delete_contact(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let n = sqlx::query("DELETE FROM contacts WHERE id=$1 AND org_id=$2 AND NOT EXISTS (SELECT 1 FROM recipients WHERE contact_id=$1)").bind(id).bind(a.org_id).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::Conflict("contact not found or referenced by signed records; use erase instead".into())); }
    Ok(Json(json!({"ok": true})))
}

/// GDPR Art. 17 erasure: personal data is overwritten; signed records keep only the
/// signature evidence that the organisation must retain (legal obligation), with the
/// erasure itself recorded in the audit trail.
async fn erase_contact(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("settings")?;
    let n = sqlx::query("UPDATE contacts SET first_name='Erased', last_name='Contact', email=concat('erased+', id, '@invalid'), phone=NULL, title=NULL, marketing_consent=false, erased_at=now(), external_ref='{}' WHERE id=$1 AND org_id=$2 AND erased_at IS NULL")
        .bind(id).bind(a.org_id).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "gdpr.contact_erased", json!({"contact": id})).await?;
    Ok(Json(json!({"erased": true})))
}

/// GDPR Art. 15/20 access & portability for a single data subject.
async fn export_contact(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("settings")?;
    let v: Option<Value> = sqlx::query_scalar(&one_sql("SELECT c.*, (SELECT coalesce(json_agg(r),'[]') FROM recipients r WHERE r.contact_id=c.id) AS signing_records,
        (SELECT coalesce(json_agg(r),'[]') FROM recipients r WHERE r.org_id=c.org_id AND r.email=c.email) AS recipient_records FROM contacts c WHERE c.id=$1 AND c.org_id=$2")).bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let v = v.ok_or(AppError::NotFound)?;
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "gdpr.contact_exported", json!({"contact": id})).await?;
    Ok(Json(json!({"exported_at": chrono::Utc::now(), "subject": v})))
}

/// Tags: trimmed, lower-cased, deduplicated, at most 20 of 40 chars. Accepts an array or "a; b, c".
pub fn clean_tags(v: &Value) -> Option<Vec<String>> {
    let raw: Vec<String> = match v { Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(), Value::String(s) => s.split([',', ';']).map(String::from).collect(), _ => return None };
    let mut out: Vec<String> = raw.into_iter().map(|t| t.trim().to_lowercase().chars().filter(|c| !c.is_control()).take(40).collect::<String>()).filter(|t| !t.is_empty()).collect();
    out.sort(); out.dedup(); out.truncate(20); Some(out)
}
