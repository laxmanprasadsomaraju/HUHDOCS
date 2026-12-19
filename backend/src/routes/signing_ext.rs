//! Signing extras: in-person (hosted) signing, recipient delegation, sender reassignment,
//! SMS one-time codes, ID verification (Stripe Identity adapter), template roles + settings
//! inheritance, bulk signed-PDF download, audit-trail CSV export and payment reminders.
//!
//! KBA and qualified signatures are NOT provided (see docs/OWNER_ACTIONS.md).
use super::*;
use crate::{audit, auth::{client_ip, Auth}, connectors as cx, security::*};
use axum::{extract::{Path, Query, State}, http::{header, HeaderMap}, response::IntoResponse, routing::{get, post}};
use std::collections::HashMap;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/documents/{id}/recipients/{rid}/in-person", post(in_person))
        .route("/documents/{id}/recipients/{rid}/reassign", post(reassign))
        .route("/documents/{id}/apply-template-roles", post(apply_template_roles))
        .route("/documents/{id}/audit.csv", get(document_audit_csv))
        .route("/documents/bulk-download", post(bulk_download))
        .route("/settings/audit-log/export.csv", get(org_audit_csv))
        .route("/templates/{id}/settings", get(get_template_settings).put(put_template_settings))
        .route("/payments/{id}/remind", post(remind_payment))
        .route("/public/sign/{token}/delegate", post(delegate))
        .route("/public/sign/{token}/idv/start", post(idv_start))
        .route("/signing/capabilities", get(capabilities))
}

async fn capabilities(a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(json!({
        "auth_methods": {"email_link": true, "email_otp": true, "access_code": true, "sms_otp": crate::sms::available(), "id_verification": idv_key().is_some(), "kba": false},
        "signature_levels": {"SES": true, "AES": "controls only (no certification claim)", "QES": std::env::var("QTSP_PROVIDER").map(|v| !v.is_empty()).unwrap_or(false)},
        "in_person": true, "delegation": true, "reassignment": true, "bulk_send": false, "bulk_download": true,
    })))
}

fn idv_key() -> Option<String> { std::env::var("STRIPE_IDENTITY_KEY").or_else(|_| std::env::var("STRIPE_SECRET_KEY")).ok().filter(|k| !k.is_empty()) }

async fn doc_status(st: &AppState, org: Uuid, id: Uuid) -> AppResult<(String, String, bool)> {
    let r: Option<(String, String, bool)> = sqlx::query_as("SELECT status, title, allow_delegation FROM documents WHERE id=$1 AND org_id=$2 AND deleted_at IS NULL").bind(id).bind(org).fetch_optional(&st.pool).await?;
    r.ok_or(AppError::NotFound)
}

/// Hosted signing on the sender's device. A 30-minute single-recipient link is issued to the
/// host (never emailed); the evidence records the host and that the session was in person.
async fn in_person(State(st): State<AppState>, a: Auth, headers: HeaderMap, Path((id, rid)): Path<(Uuid, Uuid)>) -> AppResult<Json<Value>> {
    a.require("send")?;
    let (status, _, _) = doc_status(&st, a.org_id, id).await?;
    if !["sent", "viewed", "partially_signed"].contains(&status.as_str()) { return Err(AppError::Conflict(format!("document is {status}; send it before hosting a signing session"))); }
    let r: Option<(String, String, String)> = sqlx::query_as("SELECT status, name, role FROM recipients WHERE id=$1 AND document_id=$2 AND org_id=$3").bind(rid).bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let (rstatus, name, role) = r.ok_or(AppError::NotFound)?;
    if rstatus == "signed" || rstatus == "declined" { return Err(AppError::Conflict(format!("{name} has already {rstatus}"))); }
    if role != "signer" && role != "approver" { return Err(AppError::BadRequest("only signers and approvers can sign in person".into())); }
    let token = random_token(48);
    sqlx::query("UPDATE recipients SET token_hash=$2, token_expires_at=now() + interval '30 minutes', in_person_host=$3, status=CASE WHEN status='pending' THEN 'sent' ELSE status END WHERE id=$1")
        .bind(rid).bind(sha256_hex(token.as_bytes())).bind(a.user_id).execute(&st.pool).await?;
    let mut tx = st.pool.begin().await?;
    audit::record(&mut tx, a.org_id, Some(id), &a.actor(), "recipient.in_person_started", json!({"recipient_id": rid, "recipient": name, "host": a.email, "expires_in_minutes": 30}), audit::Ctx { ip: Some(&client_ip(&headers)), ua: None }).await?;
    tx.commit().await?;
    Ok(Json(json!({"url": format!("{}/sign/{}?in_person=1", st.cfg.public_app_url, token), "expires_in_minutes": 30, "recipient": name})))
}

/// Replace a recipient who has not signed yet. Their placed fields stay with the slot;
/// the old link is invalidated. Used by the sender (reassign) and by the recipient (delegate).
async fn swap_recipient(st: &AppState, org: Uuid, doc: Uuid, rid: Uuid, new_name: &str, new_email: &str, reason: &str, by: &str, phone: Option<String>) -> AppResult<(String, String)> {
    let email = new_email.trim().to_lowercase();
    if !valid_email(&email) { return Err(AppError::BadRequest("a valid email is required".into())); }
    if new_name.trim().len() < 2 { return Err(AppError::BadRequest("name is required".into())); }
    if reason.chars().count() > 500 { return Err(AppError::BadRequest("reason is too long".into())); }
    let mut tx = st.pool.begin().await?;
    let cur: Option<(String, String, String, String)> = sqlx::query_as("SELECT name, email, status, auth_method FROM recipients WHERE id=$1 AND document_id=$2 AND org_id=$3 FOR UPDATE").bind(rid).bind(doc).bind(org).fetch_optional(&mut *tx).await?;
    let (old_name, old_email, rstatus, auth) = cur.ok_or(AppError::NotFound)?;
    if rstatus == "signed" || rstatus == "declined" { return Err(AppError::Conflict(format!("recipient has already {rstatus}"))); }
    if email == old_email { return Err(AppError::BadRequest("the new recipient must be a different person".into())); }
    let dup: i64 = sqlx::query_scalar("SELECT count(*) FROM recipients WHERE document_id=$1 AND email=$2").bind(doc).bind(&email).fetch_one(&mut *tx).await?;
    if dup > 0 { return Err(AppError::Conflict(format!("{email} is already a recipient of this document"))); }
    // The sender's access code or a previous identity check cannot carry over to another person.
    let new_auth = match auth.as_str() { "access_code" | "id_verification" => "email_otp", "sms_otp" if phone.is_none() => "email_otp", other => other };
    let token = random_token(48);
    sqlx::query("UPDATE recipients SET name=$2, email=$3, contact_id=NULL, auth_method=$4, access_code_hash=NULL, otp_hash=NULL, idv_session=NULL, phone=coalesce($5, phone), in_person_host=NULL,
                 delegated_from = coalesce(delegated_from, '[]'::jsonb) || jsonb_build_array(jsonb_build_object('name',$6::text,'email',$7::text,'by',$8::text,'reason',$9::text,'at',now())),
                 token_hash=$10, token_expires_at=now() + interval '14 days', status=CASE WHEN status='viewed' THEN 'sent' ELSE status END WHERE id=$1")
        .bind(rid).bind(new_name.trim()).bind(&email).bind(new_auth).bind(&phone).bind(&old_name).bind(&old_email).bind(by).bind(reason).bind(sha256_hex(token.as_bytes())).execute(&mut *tx).await?;
    let action = if by.starts_with("recipient") { "recipient.delegated" } else { "recipient.reassigned" };
    audit::record(&mut tx, org, Some(doc), by, action, json!({"recipient_id": rid, "from": {"name": old_name, "email": old_email}, "to": {"name": new_name.trim(), "email": email}, "reason": reason, "auth_method": new_auth}), audit::Ctx { ip: None, ua: None }).await?;
    tx.commit().await?;
    let link = format!("{}/sign/{}", st.cfg.public_app_url, token);
    let title: String = sqlx::query_scalar("SELECT title FROM documents WHERE id=$1").bind(doc).fetch_one(&st.pool).await?;
    let pending: bool = sqlx::query_scalar("SELECT status='pending' FROM recipients WHERE id=$1").bind(rid).fetch_one(&st.pool).await?;
    if !pending {
        super::email(&st.pool, Some(org), &email, &format!("“{title}” has been assigned to you to sign"), &format!("Hi {},\n\n{old_name} {} this document to you{}.\n\nReview and sign: {link}\n\nThis secure link expires in 14 days. Do not forward it.", new_name.trim(), if action == "recipient.delegated" { "delegated" } else { "— via the sender — reassigned" }, if reason.is_empty() { String::new() } else { format!(" (reason: {reason})") })).await?;
    } else {
        sqlx::query("UPDATE recipients SET token_hash=NULL, token_expires_at=NULL WHERE id=$1").bind(rid).execute(&st.pool).await?;
    }
    super::email(&st.pool, Some(org), &old_email, &format!("You are no longer a signer of “{title}”"), &format!("Hi {old_name},\n\nThis document is now with {} <{email}>. Your previous link no longer works.", new_name.trim())).await?;
    let owner: Option<Uuid> = sqlx::query_scalar("SELECT owner_id FROM documents WHERE id=$1").bind(doc).fetch_one(&st.pool).await?;
    super::notify(&st.pool, org, owner, if action == "recipient.delegated" { "Signer delegated" } else { "Signer reassigned" }, &format!("{old_name} → {} on “{title}”", new_name.trim()), Some(&format!("/documents/{doc}"))).await?;
    Ok((email, if pending { String::new() } else { link }))
}

async fn reassign(State(st): State<AppState>, a: Auth, Path((id, rid)): Path<(Uuid, Uuid)>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("send")?;
    let (status, _, _) = doc_status(&st, a.org_id, id).await?;
    if !["sent", "viewed", "partially_signed"].contains(&status.as_str()) { return Err(AppError::Conflict(format!("document is {status}; edit recipients directly before sending"))); }
    let phone = s(&b, "phone"); if let Some(p) = &phone { if !crate::sms::valid_e164(p) { return Err(AppError::BadRequest("phone must be E.164".into())); } }
    let (email, link) = swap_recipient(&st, a.org_id, id, rid, &req_s(&b, "name")?, &req_s(&b, "email")?, &s(&b, "reason").unwrap_or_default(), &a.actor(), phone).await?;
    Ok(Json(json!({"reassigned_to": email, "link": if link.is_empty() { Value::Null } else { json!(link) }})))
}

async fn delegate(State(st): State<AppState>, headers: HeaderMap, Path(token): Path<String>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    let (doc, org, rid) = super::signing::resolve_public(&st, &token, &headers).await?;
    let (_, _, allowed) = doc_status(&st, org, doc).await?;
    if !allowed { return Err(AppError::Forbidden("the sender does not allow delegation for this document".into())); }
    let me: (String, String) = sqlx::query_as("SELECT name, email FROM recipients WHERE id=$1").bind(rid).fetch_one(&st.pool).await?;
    let (email, _) = swap_recipient(&st, org, doc, rid, &req_s(&b, "name")?, &req_s(&b, "email")?, &s(&b, "reason").unwrap_or_default(), &format!("recipient:{rid}<{}>", me.1), None).await?;
    Ok(Json(json!({"delegated_to": email})))
}

// ───────────── ID verification (Stripe Identity adapter) ─────────────

async fn idv_start(State(st): State<AppState>, headers: HeaderMap, Path(token): Path<String>) -> AppResult<Json<Value>> {
    if !st.public_limiter.check(&format!("idv:{}", client_ip(&headers))) { return Err(AppError::RateLimited); }
    let row: Option<(Uuid, Uuid, Uuid, String)> = sqlx::query_as("SELECT r.id, r.org_id, r.document_id, r.auth_method FROM recipients r WHERE r.token_hash=$1 AND r.token_expires_at > now()").bind(sha256_hex(token.as_bytes())).fetch_optional(&st.pool).await?;
    let (rid, org, doc, am) = row.ok_or(AppError::Unauthorized)?;
    if am != "id_verification" { return Err(AppError::BadRequest("this recipient does not use ID verification".into())); }
    let key = idv_key().ok_or(AppError::BadRequest("ID verification is not configured on this server".into()))?;
    let form = [("type", "document".to_string()), ("options[document][require_matching_selfie]", "true".into()), ("metadata[recipient_id]", rid.to_string()), ("metadata[document_id]", doc.to_string()), ("return_url", format!("{}/sign/{}?idv=return", st.cfg.public_app_url, token))];
    let url = cx::provider_url("https://api.stripe.com/v1/identity/verification_sessions");
    let r = cx::send(|| reqwest::Client::new().post(&url).basic_auth(&key, Some("")).header("Idempotency-Key", format!("idv-{rid}-{}", chrono::Utc::now().timestamp() / 600)).form(&form), 3).await.map_err(AppError::BadRequest)?;
    if !(200..300).contains(&r.status) { return Err(AppError::BadRequest(format!("ID verification provider returned HTTP {}", r.status))); }
    let sid = r.body["id"].as_str().ok_or(AppError::BadRequest("provider returned no session".into()))?.to_string();
    sqlx::query("UPDATE recipients SET idv_session=$2 WHERE id=$1").bind(rid).bind(&sid).execute(&st.pool).await?;
    audit::record_pool(&st.pool, org, Some(doc), &format!("recipient:{rid}"), "recipient.idv_started", json!({"provider": "stripe_identity", "session": sid})).await?;
    Ok(Json(json!({"verification_url": r.body["url"], "session": sid})))
}

/// Called by signing::verify_identity for id_verification recipients: true when the provider
/// reports the session `verified`. Only the outcome and the verified name are recorded as
/// evidence; document numbers and images stay with the provider.
pub async fn idv_check(st: &AppState, org: Uuid, doc: Uuid, rid: Uuid) -> AppResult<(bool, Value)> {
    let sid: Option<String> = sqlx::query_scalar("SELECT idv_session FROM recipients WHERE id=$1").bind(rid).fetch_one(&st.pool).await?;
    let sid = sid.ok_or(AppError::BadRequest("start ID verification first".into()))?;
    let key = idv_key().ok_or(AppError::BadRequest("ID verification is not configured".into()))?;
    let url = cx::provider_url(&format!("https://api.stripe.com/v1/identity/verification_sessions/{sid}?expand[]=verified_outputs"));
    let r = cx::send(|| reqwest::Client::new().get(&url).basic_auth(&key, Some("")), 3).await.map_err(AppError::BadRequest)?;
    let status = r.body["status"].as_str().unwrap_or("unknown").to_string();
    let ok = status == "verified" && r.body["metadata"]["recipient_id"].as_str() == Some(&rid.to_string());
    let evidence = json!({"provider": "stripe_identity", "session": sid, "status": status, "verified_name": format!("{} {}", r.body["verified_outputs"]["first_name"].as_str().unwrap_or(""), r.body["verified_outputs"]["last_name"].as_str().unwrap_or("")).trim()});
    let _ = (org, doc);
    Ok((ok, evidence))
}

// ───────────── template roles and settings inheritance ─────────────

const SETTING_KEYS: &[&str] = &["signing_mode", "expires_in_days", "reminder_days", "signature_level", "allow_delegation", "default_auth_method", "message"];

fn validate_settings(v: &Value) -> AppResult<()> {
    let o = v.as_object().ok_or(AppError::BadRequest("settings must be an object".into()))?;
    for (k, x) in o {
        if !SETTING_KEYS.contains(&k.as_str()) { return Err(AppError::BadRequest(format!("unknown setting '{k}'"))); }
        let ok = match k.as_str() {
            "signing_mode" => matches!(x.as_str(), Some("sequential" | "parallel")),
            "signature_level" => matches!(x.as_str(), Some("SES" | "AES" | "QES")),
            "expires_in_days" => x.as_i64().map(|d| (1..=365).contains(&d)).unwrap_or(false),
            "reminder_days" => x.as_i64().map(|d| (1..=30).contains(&d)).unwrap_or(false),
            "allow_delegation" => x.is_boolean(),
            "default_auth_method" => matches!(x.as_str(), Some("email_link" | "email_otp" | "sms_otp" | "id_verification")),
            "message" => x.as_str().map(|m| m.len() <= 2000).unwrap_or(false),
            _ => false,
        };
        if !ok { return Err(AppError::BadRequest(format!("invalid value for '{k}'"))); }
    }
    Ok(())
}
fn validate_roles(v: &Value) -> AppResult<()> {
    let a = v.as_array().ok_or(AppError::BadRequest("roles must be an array".into()))?;
    if a.len() > 20 { return Err(AppError::BadRequest("at most 20 roles".into())); }
    let mut seen = std::collections::HashSet::new();
    for r in a {
        let name = r["role"].as_str().filter(|x| !x.trim().is_empty() && x.len() <= 60).ok_or(AppError::BadRequest("each role needs a 'role' name".into()))?;
        if !seen.insert(name.to_lowercase()) { return Err(AppError::BadRequest(format!("duplicate role '{name}'"))); }
        if let Some(k) = r["kind"].as_str() { if !["signer", "approver", "viewer", "cc"].contains(&k) { return Err(AppError::BadRequest(format!("invalid kind for '{name}'"))); } }
        if let Some(k) = r["auth_method"].as_str() { if !["email_link", "email_otp", "sms_otp", "id_verification"].contains(&k) { return Err(AppError::BadRequest(format!("invalid auth_method for '{name}'"))); } }
    }
    Ok(())
}

async fn get_template_settings(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let r: Option<(Value, Value)> = sqlx::query_as("SELECT settings, roles FROM templates WHERE id=$1 AND (org_id=$2 OR org_id IS NULL)").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let (settings, roles) = r.ok_or(AppError::NotFound)?;
    Ok(Json(json!({"settings": settings, "roles": roles})))
}
async fn put_template_settings(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let settings = b.get("settings").cloned().unwrap_or(json!({})); validate_settings(&settings)?;
    let roles = b.get("roles").cloned().unwrap_or(json!([])); validate_roles(&roles)?;
    let n = sqlx::query("UPDATE templates SET settings=$3, roles=$4, updated_at=now() WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(&settings).bind(&roles).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "template.settings_updated", json!({"template_id": id, "settings": settings, "roles": roles.as_array().map(|r| r.len())})).await?;
    Ok(Json(json!({"ok": true})))
}

/// Inherit template settings into a new document (called from documents::create).
pub async fn inherit_template_settings(st: &AppState, org: Uuid, doc: Uuid, tpl: Uuid) -> AppResult<()> {
    let s: Option<Value> = sqlx::query_scalar("SELECT settings FROM templates WHERE id=$1").bind(tpl).fetch_optional(&st.pool).await?;
    let Some(s) = s else { return Ok(()) };
    sqlx::query("UPDATE documents SET signing_mode=coalesce($3, signing_mode), signature_level=coalesce($4, signature_level), allow_delegation=coalesce($5, allow_delegation), reminder_days=coalesce($6, reminder_days),
                 page_settings = page_settings || jsonb_build_object('inherited_from_template', $7::text) WHERE id=$1 AND org_id=$2")
        .bind(doc).bind(org).bind(s["signing_mode"].as_str()).bind(s["signature_level"].as_str()).bind(s["allow_delegation"].as_bool()).bind(s["reminder_days"].as_i64().map(|x| x as i32)).bind(tpl.to_string()).execute(&st.pool).await?;
    Ok(())
}

/// Fill template roles with people. Each role brings its kind, signing order, auth method and
/// default fields; the caller supplies name/email (and phone for SMS).
async fn apply_template_roles(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let r: Option<(Option<Uuid>, String)> = sqlx::query_as("SELECT template_id, status FROM documents WHERE id=$1 AND org_id=$2 AND deleted_at IS NULL").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let (tpl, status) = r.ok_or(AppError::NotFound)?;
    if status != "draft" { return Err(AppError::Conflict("roles can be applied to drafts only".into())); }
    let tpl = tpl.ok_or(AppError::BadRequest("document was not created from a template".into()))?;
    let (roles, settings): (Value, Value) = sqlx::query_as("SELECT roles, settings FROM templates WHERE id=$1").bind(tpl).fetch_one(&st.pool).await?;
    let assign = b.get("assignments").and_then(|x| x.as_object()).cloned().ok_or(AppError::BadRequest("assignments {role: {name, email}} required".into()))?;
    let mut recipients = vec![];
    for (i, role) in roles.as_array().cloned().unwrap_or_default().iter().enumerate() {
        let rn = role["role"].as_str().unwrap_or("");
        let Some(p) = assign.get(rn) else { if role["required"].as_bool().unwrap_or(true) { return Err(AppError::BadRequest(format!("role '{rn}' needs a person"))); } continue };
        let am = role["auth_method"].as_str().or(settings["default_auth_method"].as_str()).unwrap_or("email_link");
        let mut rec = json!({"name": p["name"], "email": p["email"], "phone": p["phone"], "role": role["kind"].as_str().unwrap_or("signer"), "signing_order": role["signing_order"].as_i64().unwrap_or(i as i64 + 1), "auth_method": am});
        if let Some(f) = role.get("fields").filter(|f| f.is_array()) { rec["fields"] = f.clone(); }
        if let Some(c) = p.get("access_code") { rec["access_code"] = c.clone(); }
        recipients.push((rn.to_string(), rec));
    }
    for k in assign.keys() { if !recipients.iter().any(|(r, _)| r == k) { return Err(AppError::BadRequest(format!("template has no role '{k}'"))); } }
    if recipients.is_empty() { return Err(AppError::BadRequest("template defines no roles".into())); }
    Ok(Json(json!({"recipients": recipients.into_iter().map(|(role, mut r)| { r["template_role"] = json!(role); r }).collect::<Vec<_>>(), "signing_mode": settings["signing_mode"]})))
}

// ───────────── exports ─────────────

fn csv_bytes(rows: Vec<Vec<String>>) -> AppResult<Vec<u8>> {
    let mut w = csv::Writer::from_writer(vec![]);
    for r in rows {
        // neutralise spreadsheet formula injection
        let r: Vec<String> = r.into_iter().map(|c| if c.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{c}") } else { c }).collect();
        w.write_record(&r).map_err(|e| AppError::Other(anyhow::anyhow!(e)))?;
    }
    w.into_inner().map_err(|e| AppError::Other(anyhow::anyhow!(e.to_string())))
}

type AuditRow = (i64, chrono::DateTime<chrono::Utc>, String, String, Option<Uuid>, Option<String>, Option<String>, Value, String, String);
const AUDIT_COLS: &str = "id, created_at, actor, action, document_id, ip, user_agent, details, hash, prev_hash";
fn audit_rows(rows: Vec<AuditRow>) -> Vec<Vec<String>> {
    let mut out = vec![vec!["id", "occurred_at_utc", "actor", "action", "document_id", "ip", "user_agent", "details", "hash", "prev_hash"].into_iter().map(String::from).collect()];
    for (id, at, actor, action, doc, ip, ua, details, hash, prev) in rows { out.push(vec![id.to_string(), at.to_rfc3339(), actor, action, doc.map(|d| d.to_string()).unwrap_or_default(), ip.unwrap_or_default(), ua.unwrap_or_default(), details.to_string(), hash, prev]); }
    out
}

async fn document_audit_csv(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<impl IntoResponse> {
    a.require("read")?;
    let (_, title, _) = doc_status(&st, a.org_id, id).await?;
    let rows: Vec<AuditRow> = sqlx::query_as(&format!("SELECT {AUDIT_COLS} FROM audit_events WHERE org_id=$1 AND document_id=$2 ORDER BY id")).bind(a.org_id).bind(id).fetch_all(&st.pool).await?;
    let safe: String = title.chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-').take(60).collect();
    Ok(([(header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{}-audit-trail.csv\"", safe.trim()))], csv_bytes(audit_rows(rows))?))
}

async fn org_audit_csv(State(st): State<AppState>, a: Auth, Query(q): Query<HashMap<String, String>>) -> AppResult<impl IntoResponse> {
    a.require("audit")?;
    let parse = |k: &str| q.get(k).map(|v| v.parse::<chrono::NaiveDate>().map_err(|_| AppError::BadRequest(format!("{k} must be YYYY-MM-DD")))).transpose();
    let (from, to) = (parse("from")?, parse("to")?);
    let rows: Vec<AuditRow> = sqlx::query_as(&format!("SELECT {AUDIT_COLS} FROM audit_events WHERE org_id=$1 AND ($2::date IS NULL OR created_at >= $2) AND ($3::date IS NULL OR created_at < $3 + 1) AND ($4::text IS NULL OR action ILIKE $4 || '%') ORDER BY id LIMIT 100000"))
        .bind(a.org_id).bind(from).bind(to).bind(q.get("action")).fetch_all(&st.pool).await?;
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "audit.exported", json!({"rows": rows.len(), "from": from, "to": to})).await?;
    Ok(([(header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()), (header::CONTENT_DISPOSITION, "attachment; filename=\"audit-log.csv\"".to_string())], csv_bytes(audit_rows(rows))?))
}

/// ZIP of signed PDFs (as stored at completion, byte-identical) plus a manifest with SHA-256.
async fn bulk_download(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<impl IntoResponse> {
    a.require("read")?;
    let ids: Vec<Uuid> = b.get("document_ids").and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|v| v.as_str().and_then(|s| Uuid::parse_str(s).ok())).collect()).unwrap_or_default();
    let rows: Vec<(Uuid, String, String, Option<chrono::DateTime<chrono::Utc>>)> = if ids.is_empty() {
        sqlx::query_as("SELECT id, title, file_key, completed_at FROM documents WHERE org_id=$1 AND status='completed' AND file_key IS NOT NULL AND deleted_at IS NULL ORDER BY completed_at DESC LIMIT 200").bind(a.org_id).fetch_all(&st.pool).await?
    } else {
        if ids.len() > 200 { return Err(AppError::BadRequest("at most 200 documents per download".into())); }
        sqlx::query_as("SELECT id, title, file_key, completed_at FROM documents WHERE org_id=$1 AND id = ANY($2) AND status='completed' AND file_key IS NOT NULL AND deleted_at IS NULL ORDER BY completed_at DESC").bind(a.org_id).bind(&ids).fetch_all(&st.pool).await?
    };
    if rows.is_empty() { return Err(AppError::BadRequest("no completed documents to download".into())); }
    let skipped = if ids.is_empty() { 0 } else { ids.len() - rows.len() };
    let mut buf = std::io::Cursor::new(Vec::new());
    let mut manifest = vec![vec!["document_id".to_string(), "title".into(), "completed_at_utc".into(), "file".into(), "sha256".into(), "bytes".into()]];
    {
        use std::io::Write;
        let mut z = zip::ZipWriter::new(&mut buf);
        let opt = zip::write::SimpleFileOptions::default().compression_method(zip::CompressionMethod::Stored);
        let mut names = std::collections::HashSet::new();
        for (id, title, key, at) in &rows {
            let bytes = super::documents::read_object(&st, a.org_id, key).await?;
            let base: String = title.chars().map(|c| if c.is_alphanumeric() || c == ' ' || c == '-' { c } else { '_' }).collect::<String>().trim().chars().take(80).collect();
            let mut name = format!("{base}-signed.pdf"); let mut n = 2; while !names.insert(name.clone()) { name = format!("{base}-signed-{n}.pdf"); n += 1; }
            z.start_file(&name, opt).map_err(|e| AppError::Other(anyhow::anyhow!(e)))?; z.write_all(&bytes).map_err(|e| AppError::Other(anyhow::anyhow!(e)))?;
            manifest.push(vec![id.to_string(), title.clone(), at.map(|t| t.to_rfc3339()).unwrap_or_default(), name, sha256_hex(&bytes), bytes.len().to_string()]);
        }
        z.start_file("manifest.csv", opt).map_err(|e| AppError::Other(anyhow::anyhow!(e)))?; z.write_all(&csv_bytes(manifest)?).map_err(|e| AppError::Other(anyhow::anyhow!(e)))?;
        z.finish().map_err(|e| AppError::Other(anyhow::anyhow!(e)))?;
    }
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "documents.bulk_downloaded", json!({"count": rows.len(), "skipped_not_completed": skipped})).await?;
    Ok(([(header::CONTENT_TYPE, "application/zip".to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"signed-documents-{}.zip\"", chrono::Utc::now().format("%Y%m%d"))), (header::HeaderName::from_static("x-skipped-documents"), skipped.to_string())], buf.into_inner()))
}

// ───────────── payment reminders ─────────────

async fn remind_payment(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("send")?;
    let n = payment_reminders(&st, Some(a.org_id), Some(id), true).await?;
    if n == 0 { return Err(AppError::Conflict("nothing to remind: the payment is settled, has no payer email, or was reminded in the last hour".into())); }
    Ok(Json(json!({"reminded": n})))
}

/// Pending payments: remind the payer every 3 days (max 5). Manual reminders: at most hourly.
pub async fn payment_reminders(st: &AppState, org: Option<Uuid>, id: Option<Uuid>, manual: bool) -> AppResult<usize> {
    let rows: Vec<(Uuid, Uuid, String, String, String, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT p.id, p.org_id, p.provider_ref, p.amount::text, p.currency, coalesce(p.payer_email, ct.email), coalesce(d.title, q.number) FROM payments p
         LEFT JOIN quotes q ON q.id=p.quote_id LEFT JOIN contacts ct ON ct.id=q.contact_id LEFT JOIN documents d ON d.id=p.document_id
         WHERE p.status='pending' AND ($1::uuid IS NULL OR p.org_id=$1) AND ($2::uuid IS NULL OR p.id=$2) AND coalesce(p.payer_email, ct.email) IS NOT NULL AND p.reminder_count < 5
           AND (($3 AND (p.last_reminder_at IS NULL OR p.last_reminder_at < now() - interval '1 hour')) OR (NOT $3 AND coalesce(p.last_reminder_at, p.created_at) < now() - interval '3 days'))")
        .bind(org).bind(id).bind(manual).fetch_all(&st.pool).await?;
    for (pid, o, reference, amount, cur, email, what) in &rows {
        let email = email.clone().unwrap_or_default();
        let org_name: String = sqlx::query_scalar("SELECT name FROM organizations WHERE id=$1").bind(o).fetch_one(&st.pool).await?;
        super::email(&st.pool, Some(*o), &email, &format!("Payment reminder from {org_name}: {amount} {cur}"), &format!("Hello,\n\nThis is a reminder that a payment of {amount} {cur}{} is outstanding.\n\nPay securely: {}/pay/{reference}\n\nIf you have already paid, please ignore this message.", what.as_ref().map(|w| format!(" for “{w}”")).unwrap_or_default(), st.cfg.public_app_url)).await?;
        sqlx::query("UPDATE payments SET last_reminder_at=now(), reminder_count=reminder_count+1 WHERE id=$1").bind(pid).execute(&st.pool).await?;
        audit::record_pool(&st.pool, *o, None, if manual { "user" } else { "system" }, "payment.reminder_sent", json!({"payment_id": pid, "to": email})).await?;
    }
    Ok(rows.len())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn settings_validation() {
        assert!(validate_settings(&json!({"signing_mode": "parallel", "expires_in_days": 10, "reminder_days": 2, "allow_delegation": false})).is_ok());
        assert!(validate_settings(&json!({"signing_mode": "random"})).is_err());
        assert!(validate_settings(&json!({"expires_in_days": 0})).is_err());
        assert!(validate_settings(&json!({"evil": 1})).is_err());
    }
    #[test] fn roles_validation() {
        assert!(validate_roles(&json!([{"role": "Client"}, {"role": "Vendor", "kind": "approver", "auth_method": "sms_otp"}])).is_ok());
        assert!(validate_roles(&json!([{"role": "Client"}, {"role": "client"}])).is_err());
        assert!(validate_roles(&json!([{"role": ""}])).is_err());
        assert!(validate_roles(&json!([{"role": "X", "kind": "owner"}])).is_err());
    }
    #[test] fn csv_injection_neutralised() { let b = csv_bytes(vec![vec!["=HYPERLINK(\"x\")".into(), "ok".into(), "-1".into()]]).unwrap(); let s = String::from_utf8(b).unwrap(); assert!(s.starts_with("\"'=HYPERLINK") && s.contains("'-1")); }
}
