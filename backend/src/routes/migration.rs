//! PandaDoc migration centre: wizard runs with preview (dry run), field mapping, validation,
//! duplicate detection, per-item results, resumable imports and history.
//!
//! Input is JSON shaped like PandaDoc public API v1 list responses (`contacts`, `documents`,
//! `templates`) plus the product catalogue (`products`, API v2 shape `{title, sku, price, currency}`).
//! What PandaDoc does NOT expose is reported, never invented:
//!   * template layout/blocks (imported as text), pricing-table formulas, workspaces/folders;
//!   * signature evidence for completed documents stays PandaDoc's — the signed PDF is stored
//!     byte-for-byte with its SHA-256, and our audit log records that it was imported.
use super::*;
use crate::{audit, auth::Auth, security::sha256_hex};
use axum::{extract::{Path, State}, http::StatusCode, routing::{get, post}};
use base64::Engine;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/migration/runs", get(list_runs).post(start_run))
        .route("/migration/runs/{id}", get(get_run))
        .route("/migration/runs/{id}/resume", post(resume_run))
        .route("/migration/fields", get(fields))
}

/// Target fields per entity and the PandaDoc source field used by default.
pub const DEFAULT_MAPPING: &[(&str, &[(&str, &str)])] = &[
    ("contacts", &[("email", "email"), ("first_name", "first_name"), ("last_name", "last_name"), ("company", "company"), ("phone", "phone"), ("title", "job_title")]),
    ("products", &[("sku", "sku"), ("name", "title"), ("unit_price", "price"), ("currency", "currency"), ("description", "description")]),
    ("templates", &[("name", "name")]),
    ("documents", &[("name", "name"), ("status", "status"), ("date_completed", "date_completed")]),
];

async fn fields(_a: Auth) -> Json<Value> {
    Json(json!(DEFAULT_MAPPING.iter().map(|(e, f)| json!({"entity": e, "fields": f.iter().map(|(t, s)| json!({"target": t, "default_source": s})).collect::<Vec<_>>()})).collect::<Vec<_>>()))
}

fn pick(item: &Value, src: &str) -> Option<String> {
    let mut v = item; for p in src.split('.') { v = v.get(p)?; }
    match v { Value::String(s) if !s.trim().is_empty() => Some(s.trim().to_string()), Value::Number(n) => Some(n.to_string()), _ => None }
}
pub fn mapped(entity: &str, item: &Value, mapping: &Value) -> serde_json::Map<String, Value> {
    let defs = DEFAULT_MAPPING.iter().find(|(e, _)| *e == entity).map(|x| x.1).unwrap_or(&[]);
    defs.iter().filter_map(|(target, def)| { let src = mapping.get(entity).and_then(|m| m.get(*target)).and_then(|s| s.as_str()).unwrap_or(def); pick(item, src).map(|v| (target.to_string(), json!(v))) }).collect()
}

/// Validation per entity; returns an error message for invalid rows.
pub fn validate(entity: &str, m: &serde_json::Map<String, Value>, item: &Value) -> Result<(), String> {
    let g = |k: &str| m.get(k).and_then(|v| v.as_str()).unwrap_or("");
    match entity {
        "contacts" => { let e = g("email"); if !e.contains('@') || e.len() > 254 || e.contains(' ') { return Err(format!("invalid email '{e}'")); } }
        "products" => { if g("sku").is_empty() { return Err("missing SKU".into()); } if g("name").is_empty() { return Err("missing name".into()); } g("unit_price").parse::<rust_decimal::Decimal>().map_err(|_| format!("invalid price '{}'", g("unit_price")))?; }
        "templates" => { if g("name").is_empty() { return Err("missing template name".into()); } }
        "documents" => {
            if g("name").is_empty() { return Err("missing document name".into()); }
            if item.get("id").and_then(|v| v.as_str()).is_none() { return Err("missing PandaDoc document id".into()); }
            if let Some(pdf) = item.get("pdf_base64").and_then(|v| v.as_str()) { let b = base64::engine::general_purpose::STANDARD.decode(pdf).map_err(|_| "pdf_base64 is not valid base64".to_string())?; if !b.starts_with(b"%PDF-") { return Err("pdf_base64 is not a PDF".into()); } }
        }
        _ => return Err(format!("unsupported entity '{entity}'")),
    }
    Ok(())
}

async fn duplicate(st: &AppState, org: Uuid, entity: &str, m: &serde_json::Map<String, Value>, item: &Value) -> AppResult<Option<Uuid>> {
    let g = |k: &str| m.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    Ok(match entity {
        "contacts" => sqlx::query_scalar("SELECT id FROM contacts WHERE org_id=$1 AND lower(email)=lower($2) LIMIT 1").bind(org).bind(g("email")).fetch_optional(&st.pool).await?,
        "products" => sqlx::query_scalar("SELECT id FROM products WHERE org_id=$1 AND sku=$2 LIMIT 1").bind(org).bind(g("sku")).fetch_optional(&st.pool).await?,
        "templates" => sqlx::query_scalar("SELECT id FROM templates WHERE org_id=$1 AND name=$2 LIMIT 1").bind(org).bind(g("name")).fetch_optional(&st.pool).await?,
        "documents" => sqlx::query_scalar("SELECT id FROM documents WHERE org_id=$1 AND external_ref->>'pandadoc_id'=$2 LIMIT 1").bind(org).bind(item["id"].as_str().unwrap_or("")).fetch_optional(&st.pool).await?,
        _ => None,
    })
}

async fn import_one(st: &AppState, a: &Auth, entity: &str, m: &serde_json::Map<String, Value>, item: &Value) -> AppResult<(Uuid, String)> {
    let g = |k: &str| m.get(k).and_then(|v| v.as_str()).unwrap_or("").to_string();
    match entity {
        "contacts" => {
            let company: Option<Uuid> = if g("company").is_empty() { None } else {
                let ex: Option<Uuid> = sqlx::query_scalar("SELECT id FROM companies WHERE org_id=$1 AND lower(name)=lower($2) LIMIT 1").bind(a.org_id).bind(g("company")).fetch_optional(&st.pool).await?;
                match ex { Some(x) => Some(x), None => Some(sqlx::query_scalar("INSERT INTO companies (org_id, name, external_ref) VALUES ($1,$2,'{\"source\":\"pandadoc\"}') RETURNING id").bind(a.org_id).bind(g("company")).fetch_one(&st.pool).await?) } };
            let id: Uuid = sqlx::query_scalar("INSERT INTO contacts (org_id, first_name, last_name, email, phone, title, company_id, external_ref) VALUES ($1,$2,$3,$4,$5,$6,$7,$8) RETURNING id")
                .bind(a.org_id).bind(g("first_name")).bind(g("last_name")).bind(g("email")).bind(g("phone")).bind(g("title")).bind(company).bind(json!({"pandadoc_id": item["id"]})).fetch_one(&st.pool).await?;
            Ok((id, "contact created".into()))
        }
        "products" => {
            let mut tx = st.pool.begin().await?;
            let id: Uuid = sqlx::query_scalar("INSERT INTO products (org_id, sku, name, description, charge_type) VALUES ($1,$2,$3,$4,'one_time') RETURNING id")
                .bind(a.org_id).bind(g("sku")).bind(g("name")).bind(g("description")).fetch_one(&mut *tx).await?;
            let book: Option<Uuid> = sqlx::query_scalar("SELECT id FROM price_books WHERE org_id=$1 AND is_default LIMIT 1").bind(a.org_id).fetch_optional(&mut *tx).await?;
            let book = book.ok_or(AppError::Conflict("no default price book".into()))?;
            sqlx::query("INSERT INTO price_book_entries (org_id, price_book_id, product_id, unit_price, tiers) VALUES ($1,$2,$3,$4::numeric,'[]')").bind(a.org_id).bind(book).bind(id).bind(g("unit_price")).execute(&mut *tx).await?;
            tx.commit().await?;
            Ok((id, "product created (charge type one_time; review recurring items)".into()))
        }
        "templates" => {
            let text = item.get("content_text").and_then(|t| t.as_str()).unwrap_or("");
            let mut nodes = vec![json!({"type":"heading","attrs":{"level":1},"content":[{"type":"text","text": g("name")}]})];
            for p in text.split("\n\n").filter(|p| !p.trim().is_empty()) { nodes.push(json!({"type":"paragraph","content":[{"type":"text","text": p.trim()}]})); }
            if text.is_empty() { nodes.push(json!({"type":"paragraph","content":[{"type":"text","text":"Imported from PandaDoc. The PandaDoc API does not expose template layout or blocks; rebuild the layout here."}]})); }
            let content = json!({"type":"doc","content": nodes});
            let id: Uuid = sqlx::query_scalar("INSERT INTO templates (org_id, name, category, description, content, variables) VALUES ($1,$2,'Imported','Imported from PandaDoc',$3,$4) RETURNING id").bind(a.org_id).bind(g("name")).bind(&content).bind(crate::render::extract_variables(&content)).fetch_one(&st.pool).await?;
            Ok((id, "template created (text only)".into()))
        }
        "documents" => {
            let pd_status = g("status");
            let pdf = item.get("pdf_base64").and_then(|v| v.as_str()).map(|p| base64::engine::general_purpose::STANDARD.decode(p).unwrap_or_default());
            let content = json!({"type":"doc","content":[{"type":"heading","attrs":{"level":1},"content":[{"type":"text","text": g("name")}]},{"type":"paragraph","content":[{"type":"text","text": format!("Imported from PandaDoc (status: {pd_status}).")}]}]});
            let id = super::documents::insert_document(st, a, &g("name"), if pdf.is_some() { "pdf" } else { "document" }, content, json!({}), None).await?;
            sqlx::query("UPDATE documents SET external_ref=$3, tags=array_append(tags,'imported:pandadoc') WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(json!({"pandadoc_id": item["id"], "pandadoc_status": pd_status, "recipients": item.get("recipients")})).execute(&st.pool).await?;
            match pdf {
                Some(bytes) if pd_status == "document.completed" => {
                    crate::security::scan_upload(&bytes).await.map_err(AppError::BadRequest)?;
                    let hash = sha256_hex(&bytes);
                    let (_fid, key) = super::documents::put_object(st, a.org_id, &format!("{}.pdf", g("name")), "application/pdf", &bytes).await?;
                    let completed: Option<chrono::DateTime<chrono::Utc>> = g("date_completed").parse().ok();
                    sqlx::query("UPDATE documents SET file_key=$3, status='completed', frozen_hash=$4, completed_at=coalesce($5, now()) WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(&key).bind(&hash).bind(completed).execute(&st.pool).await?;
                    audit::record_pool(&st.pool, a.org_id, Some(id), &a.actor(), "migration.signed_pdf_imported", json!({"source": "pandadoc", "pandadoc_id": item["id"], "sha256": hash, "note": "Original signature evidence is held by PandaDoc; the signed PDF was stored unchanged."})).await?;
                    Ok((id, format!("signed PDF archived (sha256 {})", &hash[..16])))
                }
                Some(bytes) => { let (_f, key) = super::documents::put_object(st, a.org_id, &format!("{}.pdf", g("name")), "application/pdf", &bytes).await?; sqlx::query("UPDATE documents SET file_key=$3 WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(key).execute(&st.pool).await?; Ok((id, "PDF imported as draft".into())) }
                None => Ok((id, if pd_status == "document.completed" { "metadata only — upload the signed PDF to archive it".into() } else { "draft created from metadata".into() })),
            }
        }
        _ => Err(AppError::BadRequest("unsupported entity".into())),
    }
}

async fn process(st: &AppState, a: &Auth, run: Uuid, dry: bool) -> AppResult<Value> {
    let (mapping,): (Value,) = sqlx::query_as("SELECT mapping FROM migration_runs WHERE id=$1").bind(run).fetch_one(&st.pool).await?;
    let items: Vec<(i64, String, Value)> = sqlx::query_as("SELECT id, entity, source FROM migration_items WHERE run_id=$1 AND status IN ('pending','failed') ORDER BY id").bind(run).fetch_all(&st.pool).await?;
    let mut seen = std::collections::HashSet::new();
    for (iid, entity, src) in items {
        let m = mapped(&entity, &src, &mapping);
        let dkey = format!("{entity}:{}", match entity.as_str() { "contacts" => m.get("email").and_then(|v| v.as_str()).unwrap_or("").to_lowercase(), "products" => m.get("sku").and_then(|v| v.as_str()).unwrap_or("").to_string(), "templates" => m.get("name").and_then(|v| v.as_str()).unwrap_or("").to_string(), _ => src["id"].as_str().unwrap_or("").to_string() });
        let dup_in_batch = dry && !seen.insert(dkey);
        let (status, target, msg): (&str, Option<Uuid>, String) = match validate(&entity, &m, &src) {
            Err(e) => ("invalid", None, e),
            Ok(()) if dup_in_batch => ("duplicate", None, "duplicate within this import — skipped".into()),
            Ok(()) => match duplicate(st, a.org_id, &entity, &m, &src).await? {
                Some(ex) => ("duplicate", Some(ex), "already exists — skipped".into()),
                None if dry => ("would_create", None, "valid".into()),
                None => match import_one(st, a, &entity, &m, &src).await { Ok((id, msg)) => ("created", Some(id), msg), Err(e) => ("failed", None, e.to_string()) },
            },
        };
        sqlx::query("UPDATE migration_items SET status=$2, target_id=$3, message=$4, mapped=$5, processed_at=now() WHERE id=$1").bind(iid).bind(status).bind(target).bind(&msg).bind(Value::Object(m)).execute(&st.pool).await?;
    }
    let summary: Value = sqlx::query_scalar("SELECT coalesce(json_object_agg(entity, s),'{}') FROM (SELECT entity, json_object_agg(status, n) s FROM (SELECT entity, status, count(*) n FROM migration_items WHERE run_id=$1 GROUP BY entity, status) x GROUP BY entity) y").bind(run).fetch_one(&st.pool).await?;
    let failed: i64 = sqlx::query_scalar("SELECT count(*) FROM migration_items WHERE run_id=$1 AND status IN ('failed','pending')").bind(run).fetch_one(&st.pool).await?;
    let status = if dry { "previewed" } else if failed > 0 { "partial" } else { "completed" };
    sqlx::query("UPDATE migration_runs SET status=$2, summary=$3, finished_at=now() WHERE id=$1").bind(run).bind(status).bind(&summary).execute(&st.pool).await?;
    Ok(json!({"id": run, "status": status, "dry_run": dry, "summary": summary, "limitations": LIMITATIONS}))
}

pub const LIMITATIONS: &[&str] = &[
    "Template layout, content blocks, pricing-table formulas and custom fields are not exposed by the PandaDoc API; templates import as text.",
    "Signature evidence (audit trail, certificates) of completed PandaDoc documents remains PandaDoc's; signed PDFs are archived unchanged with their SHA-256.",
    "Workspaces, folders, users and permissions are not migrated.",
];

async fn start_run(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("integrations")?;
    let dry = b.get("dry_run").and_then(|d| d.as_bool()).unwrap_or(true);
    // Generic CSV (any source system): {"csv": {"contacts": "<csv text>", "products": "<csv text>"}}.
    // Header names become source fields, so `mapping` maps target → CSV column name.
    let source = if b.get("csv").is_some() { "csv" } else { "pandadoc" };
    let data = match b.get("csv") {
        Some(c) => csv_to_data(c).map_err(AppError::BadRequest)?,
        None => b.get("data").cloned().ok_or(AppError::BadRequest("data required: {contacts, products, templates, documents} (PandaDoc JSON) or csv: {contacts, products}".into()))?,
    };
    let mapping = b.get("mapping").cloned().unwrap_or(json!({}));
    let mut tx = st.pool.begin().await?;
    let run: Uuid = sqlx::query_scalar("INSERT INTO migration_runs (org_id, source, dry_run, mapping, created_by) VALUES ($1,$5,$2,$3,$4) RETURNING id").bind(a.org_id).bind(dry).bind(&mapping).bind(a.user_id).bind(source).fetch_one(&mut *tx).await?;
    let mut n = 0;
    for entity in ["contacts", "products", "templates", "documents"] {
        let arr = data.get(entity).and_then(|v| v.get("results").or(Some(v))).and_then(|v| v.as_array()).cloned().unwrap_or_default();
        for it in arr { n += 1; if n > 5000 { return Err(AppError::BadRequest("at most 5000 items per run; split the import".into())); }
            sqlx::query("INSERT INTO migration_items (run_id, entity, source) VALUES ($1,$2,$3)").bind(run).bind(entity).bind(&it).execute(&mut *tx).await?; }
    }
    tx.commit().await?;
    let out = process(&st, &a, run, dry).await?;
    if !dry { audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "migration.run", json!({"run": run, "summary": out["summary"]})).await?; }
    Ok((StatusCode::CREATED, Json(out)))
}

async fn resume_run(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    let r: Option<bool> = sqlx::query_scalar("SELECT dry_run FROM migration_runs WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let was_dry = r.ok_or(AppError::NotFound)?;
    let dry = b.get("dry_run").and_then(|d| d.as_bool()).unwrap_or(false);
    // Executing a previewed run: re-check every item (data may have changed since the preview).
    if was_dry && !dry { sqlx::query("UPDATE migration_items SET status='pending' WHERE run_id=$1 AND status IN ('would_create','duplicate','invalid')").bind(id).execute(&st.pool).await?; sqlx::query("UPDATE migration_runs SET dry_run=false WHERE id=$1").bind(id).execute(&st.pool).await?; }
    Ok(Json(process(&st, &a, id, dry).await?))
}

async fn list_runs(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT r.id, r.source, r.status, r.dry_run, r.summary, r.created_at, r.finished_at, u.name AS created_by FROM migration_runs r LEFT JOIN users u ON u.id=r.created_by WHERE r.org_id=$1 ORDER BY r.created_at DESC LIMIT 100")).bind(a.org_id).fetch_one(&st.pool).await?))
}
async fn get_run(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    let r: Option<Value> = sqlx::query_scalar(&one_sql("SELECT r.*, (SELECT coalesce(json_agg(i ORDER BY i.id),'[]') FROM (SELECT id, entity, status, target_id, message, mapped, source->>'id' AS source_id FROM migration_items WHERE run_id=r.id) i) AS items FROM migration_runs r WHERE r.id=$1 AND r.org_id=$2")).bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    Ok(Json(r.ok_or(AppError::NotFound)?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn default_and_custom_mapping() {
        let c = json!({"id":"c1","email":"a@b.co","first_name":"Ann","company":"Acme","custom":{"phone":"+353"}});
        let m = mapped("contacts", &c, &json!({})); assert_eq!(m["email"], "a@b.co"); assert_eq!(m["company"], "Acme"); assert!(m.get("phone").is_none());
        let m = mapped("contacts", &c, &json!({"contacts":{"phone":"custom.phone"}})); assert_eq!(m["phone"], "+353");
    }
    #[test] fn validation_rules() {
        let v = |e: &str, i: Value| validate(e, &mapped(e, &i, &json!({})), &i);
        assert!(v("contacts", json!({"email":"not-an-email"})).is_err());
        assert!(v("products", json!({"sku":"X","title":"X","price":"abc"})).unwrap_err().contains("invalid price"));
        assert!(v("products", json!({"sku":"X","title":"X","price":"10.50"})).is_ok());
        assert!(v("documents", json!({"id":"d1","name":"N","pdf_base64":"aGVsbG8="})).unwrap_err().contains("not a PDF"));
        assert!(v("documents", json!({"name":"N"})).unwrap_err().contains("id"));
    }
}

/// Parse CSV text per entity into item objects keyed by header. Limits: 5 MB per file, 5000 rows.
/// Handles a UTF-8 BOM, quoted fields, and `;` delimiters (common in Irish/EU Excel exports).
pub fn csv_to_data(c: &Value) -> Result<Value, String> {
    let mut out = serde_json::Map::new();
    for entity in ["contacts", "products"] {
        let Some(text) = c.get(entity).and_then(|v| v.as_str()) else { continue };
        if text.len() > 5 * 1024 * 1024 { return Err(format!("{entity} CSV larger than 5 MB; split it")); }
        let text = text.trim_start_matches('\u{feff}');
        let first = text.lines().next().unwrap_or("");
        let delim = if first.matches(';').count() > first.matches(',').count() { b';' } else { b',' };
        let mut rdr = csv::ReaderBuilder::new().delimiter(delim).flexible(true).trim(csv::Trim::All).from_reader(text.as_bytes());
        let headers: Vec<String> = rdr.headers().map_err(|e| format!("{entity} CSV header: {e}"))?.iter().map(|h| h.to_lowercase().replace(' ', "_")).collect();
        if headers.is_empty() || headers.iter().all(|h| h.is_empty()) { return Err(format!("{entity} CSV has no header row")); }
        let mut rows = vec![];
        for (i, rec) in rdr.records().enumerate() {
            let rec = rec.map_err(|e| format!("{entity} CSV row {}: {e}", i + 2))?;
            if rec.iter().all(|f| f.is_empty()) { continue; }
            let mut o = serde_json::Map::new();
            for (h, v) in headers.iter().zip(rec.iter()) { if !h.is_empty() { o.insert(h.clone(), json!(v)); } }
            o.insert("_row".into(), json!(i + 2));
            rows.push(Value::Object(o));
            if rows.len() > 5000 { return Err("at most 5000 rows per run; split the import".into()); }
        }
        out.insert(entity.into(), Value::Array(rows));
    }
    if out.is_empty() { return Err("csv must contain contacts and/or products".into()); }
    Ok(Value::Object(out))
}

#[cfg(test)]
mod csv_tests {
    use super::*;
    #[test] fn parses_bom_semicolons_and_quotes() {
        let d = csv_to_data(&json!({"contacts": "\u{feff}Email;First Name;Last Name;Company\na@x.ie;Aoife;Byrne;\"Byrne & Co; Ltd\"\n;;;\nb@y.ie;Ben;Ng;Y"})).unwrap();
        let c = d["contacts"].as_array().unwrap();
        assert_eq!(c.len(), 2); assert_eq!(c[0]["email"], "a@x.ie"); assert_eq!(c[0]["first_name"], "Aoife"); assert_eq!(c[0]["company"], "Byrne & Co; Ltd"); assert_eq!(c[1]["_row"], 4);
    }
    #[test] fn maps_csv_headers() {
        let d = csv_to_data(&json!({"products": "SKU,Name,Price\nX1,Widget,10.50"})).unwrap();
        let m = mapped("products", &d["products"][0], &json!({"products": {"name": "name", "unit_price": "price"}}));
        assert_eq!(m["sku"], "X1"); assert_eq!(m["name"], "Widget"); assert_eq!(m["unit_price"], "10.50");
        assert!(csv_to_data(&json!({})).is_err());
    }
}
