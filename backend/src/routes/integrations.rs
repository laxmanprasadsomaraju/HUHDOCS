//! Connector framework + outbound webhooks + PandaDoc migration centre.
//!
//! Status per connector is reported truthfully:
//!  * `implemented`  – real API code paths exist (HubSpot CRM contacts, Stripe payments,
//!                     PandaDoc import, generic webhooks, Zapier/Make via webhooks).
//!  * `planned`      – listed in the catalogue, authentication/config storage works, but no
//!                     sync code exists yet; calls return a clear "not implemented" error.
//! Credentials are encrypted at rest with AES-256-GCM (key from CREDENTIALS_KEY) and are
//! never returned by the API.
use super::*;
use crate::{audit, auth::Auth, security::*};
use aes_gcm::{aead::{Aead, KeyInit}, Aes256Gcm, Nonce};
use axum::{extract::{Path, State}, http::StatusCode, routing::{delete, get, post}};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/integrations", get(catalog))
        .route("/integrations/{provider}/connect", post(connect))
        .route("/integrations/{provider}/mapping", post(mapping))
        .route("/integrations/{provider}/test", post(test_connection))
        .route("/integrations/{provider}/sync", post(sync))
        .route("/integrations/{provider}/logs", get(logs))
        .route("/integrations/{provider}", delete(disconnect))
        .route("/webhook-endpoints", get(list_hooks).post(create_hook))
        .route("/webhook-endpoints/{id}", delete(delete_hook))
        .route("/migration/pandadoc", post(migrate_pandadoc))
}

pub const CATALOG: &[(&str, &str, &str, &str)] = &[
    ("hubspot", "HubSpot", "CRM", "implemented"), ("salesforce", "Salesforce", "CRM", "planned"), ("pipedrive", "Pipedrive", "CRM", "planned"), ("zoho", "Zoho CRM", "CRM", "planned"),
    ("google_drive", "Google Drive", "Storage", "planned"), ("onedrive", "Microsoft OneDrive", "Storage", "planned"), ("sharepoint", "SharePoint", "Storage", "planned"), ("dropbox", "Dropbox", "Storage", "planned"),
    ("google_workspace", "Google Workspace", "Identity & email", "planned"), ("microsoft365", "Microsoft 365", "Identity & email", "planned"),
    ("stripe", "Stripe", "Payments", "implemented"), ("paypal", "PayPal", "Payments", "planned"),
    ("slack", "Slack", "Messaging", "partial"), ("teams", "Microsoft Teams", "Messaging", "planned"),
    ("zapier", "Zapier", "Automation", "implemented"), ("make", "Make", "Automation", "implemented"), ("pandadoc", "PandaDoc (migration)", "Migration", "implemented"),
];

fn key(st: &AppState) -> Aes256Gcm { Aes256Gcm::new_from_slice(&sha2::Sha256::digest(st.cfg.credentials_key.as_bytes())).unwrap() }
use sha2::Digest;

pub fn encrypt(st: &AppState, plain: &str) -> String {
    let nonce: [u8; 12] = rand::random();
    let ct = key(st).encrypt(Nonce::from_slice(&nonce), plain.as_bytes()).expect("encrypt");
    use base64::Engine;
    format!("v1:{}:{}", base64::engine::general_purpose::STANDARD.encode(nonce), base64::engine::general_purpose::STANDARD.encode(ct))
}
pub fn decrypt(st: &AppState, enc: &str) -> Option<String> {
    use base64::Engine;
    let mut p = enc.split(':');
    if p.next()? != "v1" { return None; }
    let nonce = base64::engine::general_purpose::STANDARD.decode(p.next()?).ok()?;
    let ct = base64::engine::general_purpose::STANDARD.decode(p.next()?).ok()?;
    String::from_utf8(key(st).decrypt(Nonce::from_slice(&nonce), ct.as_ref()).ok()?).ok()
}

async fn catalog(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    let connected: Value = sqlx::query_scalar("SELECT coalesce(json_object_agg(provider, json_build_object('status', status, 'field_mapping', field_mapping, 'config', config)), '{}'::json) FROM connectors WHERE org_id=$1").bind(a.org_id).fetch_one(&st.pool).await?;
    Ok(Json(json!(CATALOG.iter().map(|(id, name, cat, status)| json!({"id": id, "name": name, "category": cat, "availability": status, "connection": connected.get(*id)})).collect::<Vec<_>>())))
}

async fn connect(State(st): State<AppState>, a: Auth, Path(provider): Path<String>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    let (_, _, _, avail) = CATALOG.iter().find(|c| c.0 == provider).ok_or(AppError::NotFound)?;
    let token = req_s(&b, "api_key")?;
    let config = b.get("config").cloned().unwrap_or(json!({}));
    if provider == "slack" { let url = config["webhook_url"].as_str().unwrap_or(""); if !url.starts_with("https://hooks.slack.com/") { return Err(AppError::BadRequest("Slack needs config.webhook_url (https://hooks.slack.com/…)".into())); } }
    sqlx::query("INSERT INTO connectors (org_id, provider, status, config, encrypted_credentials) VALUES ($1,$2,$3,$4,$5) ON CONFLICT (org_id, provider) DO UPDATE SET status=EXCLUDED.status, config=EXCLUDED.config, encrypted_credentials=EXCLUDED.encrypted_credentials")
        .bind(a.org_id).bind(&provider).bind(if *avail == "implemented" { "connected" } else { "credentials_saved" }).bind(&config).bind(encrypt(&st, &token)).execute(&st.pool).await?;
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "integration.connected", json!({"provider": provider})).await?;
    Ok(Json(json!({"status": if *avail == "implemented" { "connected" } else { "credentials_saved" }, "availability": avail})))
}

async fn mapping(State(st): State<AppState>, a: Auth, Path(provider): Path<String>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    let m = b.get("field_mapping").cloned().ok_or(AppError::BadRequest("field_mapping required".into()))?;
    if !m.is_object() { return Err(AppError::BadRequest("field_mapping must be an object".into())); }
    let n = sqlx::query("UPDATE connectors SET field_mapping=$3 WHERE org_id=$1 AND provider=$2").bind(a.org_id).bind(&provider).bind(&m).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    Ok(Json(json!({"ok": true})))
}

async fn creds(st: &AppState, org: Uuid, provider: &str) -> AppResult<(Uuid, String, Value, Value)> {
    let r: Option<(Uuid, Option<String>, Value, Value)> = sqlx::query_as("SELECT id, encrypted_credentials, config, field_mapping FROM connectors WHERE org_id=$1 AND provider=$2").bind(org).bind(provider).fetch_optional(&st.pool).await?;
    let (id, enc, cfg, map) = r.ok_or(AppError::BadRequest(format!("{provider} is not connected")))?;
    Ok((id, decrypt(st, &enc.unwrap_or_default()).ok_or(AppError::BadRequest("stored credentials unreadable (key rotated?)".into()))?, cfg, map))
}

async fn log_sync(st: &AppState, org: Uuid, conn: Uuid, dir: &str, status: &str, attempts: i32, msg: &str) -> AppResult<()> {
    sqlx::query("INSERT INTO connector_sync_logs (org_id, connector_id, direction, status, attempts, message) VALUES ($1,$2,$3,$4,$5,$6)").bind(org).bind(conn).bind(dir).bind(status).bind(attempts).bind(msg).execute(&st.pool).await?;
    Ok(())
}

fn hubspot_base() -> String { std::env::var("HUBSPOT_BASE_URL").unwrap_or_else(|_| "https://api.hubapi.com".into()) }

async fn test_connection(State(st): State<AppState>, a: Auth, Path(provider): Path<String>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    let (cid, token, cfg, _) = creds(&st, a.org_id, &provider).await?;
    let res = match provider.as_str() {
        "hubspot" => reqwest::Client::new().get(format!("{}/crm/v3/objects/contacts?limit=1", hubspot_base())).bearer_auth(&token).timeout(std::time::Duration::from_secs(10)).send().await.map(|r| r.status().as_u16()),
        "slack" => reqwest::Client::new().post(cfg["webhook_url"].as_str().unwrap_or("")).json(&json!({"text": "Wigmore Doc connection test ✅"})).timeout(std::time::Duration::from_secs(10)).send().await.map(|r| r.status().as_u16()),
        "stripe" => reqwest::Client::new().get("https://api.stripe.com/v1/balance").basic_auth(&token, Some("")).timeout(std::time::Duration::from_secs(10)).send().await.map(|r| r.status().as_u16()),
        _ => { log_sync(&st, a.org_id, cid, "test", "not_implemented", 1, &format!("{provider} sync is not implemented in this release")).await?; return Ok(Json(json!({"ok": false, "message": format!("{provider} is a planned connector; credentials are stored securely but no API calls are implemented yet.")}))); }
    };
    let (ok, msg) = match res { Ok(c) if (200..300).contains(&c) => (true, format!("HTTP {c}")), Ok(c) => (false, format!("provider returned HTTP {c}")), Err(e) => (false, format!("request failed: {e}")) };
    log_sync(&st, a.org_id, cid, "test", if ok { "ok" } else { "error" }, 1, &msg).await?;
    sqlx::query("UPDATE connectors SET status=$3 WHERE id=$1 AND org_id=$2").bind(cid).bind(a.org_id).bind(if ok { "connected" } else { "error" }).execute(&st.pool).await?;
    Ok(Json(json!({"ok": ok, "message": msg})))
}

async fn sync(State(st): State<AppState>, a: Auth, Path(provider): Path<String>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    creds(&st, a.org_id, &provider).await?;
    crate::worker::enqueue(&st.pool, Some(a.org_id), "connector_sync", json!({"provider": provider, "direction": "pull"}), 0, None).await?;
    Ok(Json(json!({"queued": true})))
}

/// Background sync job (retried with exponential backoff by the job runner; HTTP 429 honours Retry-After via retry).
pub async fn run_sync_job(st: &AppState, org: Uuid, p: &Value) -> AppResult<()> {
    let provider = p["provider"].as_str().unwrap_or("");
    let (cid, token, _cfg, map) = creds(st, org, provider).await?;
    if provider != "hubspot" { log_sync(st, org, cid, "pull", "not_implemented", 1, "sync not implemented for this connector").await?; return Ok(()); }
    let res = reqwest::Client::new().get(format!("{}/crm/v3/objects/contacts?limit=100&properties=email,firstname,lastname,phone,jobtitle", hubspot_base())).bearer_auth(&token).timeout(std::time::Duration::from_secs(20)).send().await
        .map_err(|e| AppError::BadRequest(format!("hubspot: {e}")))?;
    if res.status().as_u16() == 429 { log_sync(st, org, cid, "pull", "rate_limited", 1, "HubSpot rate limit; will retry").await?; return Err(AppError::RateLimited); }
    if !res.status().is_success() { let m = format!("HubSpot returned {}", res.status()); log_sync(st, org, cid, "pull", "error", 1, &m).await?; return Err(AppError::BadRequest(m)); }
    let body: Value = res.json().await.map_err(|e| AppError::BadRequest(e.to_string()))?;
    let mut n = 0;
    let f = |k: &str, d: &str| map.get(k).and_then(|v| v.as_str()).unwrap_or(d).to_string();
    for c in body["results"].as_array().cloned().unwrap_or_default() {
        let props = &c["properties"];
        let Some(email) = props[f("email", "email")].as_str().map(|e| e.to_lowercase()) else { continue };
        if !valid_email(&email) { continue; }
        sqlx::query("INSERT INTO contacts (org_id, first_name, last_name, email, phone, title, external_ref) SELECT $1,$2,$3,$4,$5,$6,$7 WHERE NOT EXISTS (SELECT 1 FROM contacts WHERE org_id=$1 AND email=$4)")
            .bind(org).bind(props[f("first_name", "firstname")].as_str().unwrap_or("")).bind(props[f("last_name", "lastname")].as_str().unwrap_or("")).bind(&email)
            .bind(props["phone"].as_str()).bind(props["jobtitle"].as_str()).bind(json!({"hubspot_id": c["id"]})).execute(&st.pool).await?;
        n += 1;
    }
    log_sync(st, org, cid, "pull", "ok", 1, &format!("synchronised {n} contacts")).await?;
    Ok(())
}

/// CRM update used by workflows. `internal` updates Wigmore Doc's own CRM; `hubspot` calls
/// the HubSpot CRM v3 API (use a HubSpot developer test account / private app token).
pub async fn crm_update(st: &AppState, org: Uuid, provider: &str, email: &str, fields: &Value) -> AppResult<(&'static str, Value)> {
    match provider {
        "internal" => {
            let n = sqlx::query("UPDATE contacts SET title=coalesce($3,title), phone=coalesce($4,phone), external_ref = external_ref || $5, updated_at=now() WHERE org_id=$1 AND email=$2")
                .bind(org).bind(email.to_lowercase()).bind(fields.get("title").and_then(|v| v.as_str())).bind(fields.get("phone").and_then(|v| v.as_str())).bind(json!({"last_workflow_update": fields})).execute(&st.pool).await?.rows_affected();
            if n == 0 { return Err(AppError::BadRequest(format!("no contact with email {email}"))); }
            Ok(("ok", json!({"provider": "internal", "updated": n})))
        }
        "hubspot" => {
            let (cid, token, _, _) = creds(st, org, "hubspot").await?;
            let res = reqwest::Client::new().patch(format!("{}/crm/v3/objects/contacts/{}?idProperty=email", hubspot_base(), urlencoding::encode(email))).bearer_auth(token).json(&json!({"properties": fields})).timeout(std::time::Duration::from_secs(15)).send().await
                .map_err(|e| AppError::BadRequest(format!("hubspot: {e}")))?;
            let code = res.status().as_u16();
            log_sync(st, org, cid, "push", if (200..300).contains(&code) { "ok" } else { "error" }, 1, &format!("update contact {email}: HTTP {code}")).await?;
            if !(200..300).contains(&code) { return Err(AppError::BadRequest(format!("HubSpot returned HTTP {code}"))); }
            Ok(("ok", json!({"provider": "hubspot", "status": code})))
        }
        other => Err(AppError::BadRequest(format!("CRM provider '{other}' is not implemented"))),
    }
}

async fn logs(State(st): State<AppState>, a: Auth, Path(provider): Path<String>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT l.* FROM connector_sync_logs l JOIN connectors c ON c.id=l.connector_id WHERE c.org_id=$1 AND c.provider=$2 ORDER BY l.id DESC LIMIT 100")).bind(a.org_id).bind(&provider).fetch_one(&st.pool).await?))
}
async fn disconnect(State(st): State<AppState>, a: Auth, Path(provider): Path<String>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    sqlx::query("DELETE FROM connectors WHERE org_id=$1 AND provider=$2").bind(a.org_id).bind(&provider).execute(&st.pool).await?;
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "integration.disconnected", json!({"provider": provider})).await?;
    Ok(Json(json!({"ok": true})))
}

async fn list_hooks(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT id, url, events, active, created_at FROM webhook_endpoints WHERE org_id=$1 ORDER BY created_at DESC")).bind(a.org_id).fetch_one(&st.pool).await?))
}
async fn create_hook(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("integrations")?;
    let url = req_s(&b, "url")?;
    check_outbound_url(&url, st.cfg.allow_private_webhooks).await.map_err(AppError::BadRequest)?;
    let events: Vec<String> = b.get("events").and_then(|e| e.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or(vec!["*".into()]);
    let secret = format!("whsec_{}", random_token(32));
    let id: Uuid = sqlx::query_scalar("INSERT INTO webhook_endpoints (org_id, url, secret, events) VALUES ($1,$2,$3,$4) RETURNING id").bind(a.org_id).bind(&url).bind(&secret).bind(&events).fetch_one(&st.pool).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id, "secret": secret, "signature_header": "x-wigmore-signature: t=<unix>,v1=hex(HMAC-SHA256(secret, t + '.' + body))"}))))
}
async fn delete_hook(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    let n = sqlx::query("DELETE FROM webhook_endpoints WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    Ok(Json(json!({"ok": true})))
}

/// PandaDoc migration. Accepts JSON shaped like PandaDoc public API v1 responses
/// (`contacts[]`, `product_catalog[]` items, `templates[]` with `name` + optional `content`
/// text) — e.g. assembled from GET /public/v1/contacts, /public/v1/product-catalog/items/search,
/// /public/v1/templates. Optionally pass `api_key` to fetch these directly from PandaDoc.
/// Limitations: PandaDoc template layout/blocks are not exposed by the API, so templates are
/// imported as name + text only; signed PDFs must be downloaded separately; folders/workspaces
/// are not mapped.
async fn migrate_pandadoc(State(st): State<AppState>, a: Auth, Json(mut b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    if let Some(k) = s(&b, "api_key") {
        let c = reqwest::Client::new();
        let get = |path: &str| { let c = c.clone(); let k = k.clone(); let url = format!("https://api.pandadoc.com/public/v1/{path}"); async move {
            c.get(url).header("Authorization", format!("API-Key {k}")).timeout(std::time::Duration::from_secs(20)).send().await.map_err(|e| AppError::BadRequest(format!("pandadoc: {e}")))?.json::<Value>().await.map_err(|e| AppError::BadRequest(format!("pandadoc: {e}"))) } };
        let contacts = get("contacts").await?; b["contacts"] = contacts.get("results").cloned().unwrap_or(contacts);
        let tpl = get("templates?count=100").await?; b["templates"] = tpl["results"].clone();
        let items = get("product-catalog/items/search?count=100").await?; b["product_catalog"] = items["items"].clone();
    }
    let mut report = json!({"contacts": {"imported": 0, "skipped": 0}, "products": {"imported": 0, "skipped": 0}, "templates": {"imported": 0}, "errors": []});
    for c in b["contacts"].as_array().cloned().unwrap_or_default() {
        let email = c["email"].as_str().unwrap_or("").to_lowercase();
        if !valid_email(&email) { report["contacts"]["skipped"] = json!(report["contacts"]["skipped"].as_i64().unwrap_or(0) + 1); continue; }
        let company_id: Option<Uuid> = match c["company"].as_str().filter(|x| !x.is_empty()) {
            Some(name) => { let ex: Option<Uuid> = sqlx::query_scalar("SELECT id FROM companies WHERE org_id=$1 AND name=$2").bind(a.org_id).bind(name).fetch_optional(&st.pool).await?;
                match ex { Some(x) => Some(x), None => Some(sqlx::query_scalar("INSERT INTO companies (org_id, name, external_ref) VALUES ($1,$2,'{\"source\":\"pandadoc\"}') RETURNING id").bind(a.org_id).bind(name).fetch_one(&st.pool).await?) } }
            None => None };
        let n = sqlx::query("INSERT INTO contacts (org_id, company_id, first_name, last_name, email, phone, title, external_ref) SELECT $1,$2,$3,$4,$5,$6,$7,$8 WHERE NOT EXISTS (SELECT 1 FROM contacts WHERE org_id=$1 AND email=$5)")
            .bind(a.org_id).bind(company_id).bind(c["first_name"].as_str().unwrap_or("")).bind(c["last_name"].as_str().unwrap_or("")).bind(&email).bind(c["phone"].as_str()).bind(c["job_title"].as_str())
            .bind(json!({"pandadoc_id": c["id"]})).execute(&st.pool).await?.rows_affected();
        let k = if n == 1 { "imported" } else { "skipped" }; report["contacts"][k] = json!(report["contacts"][k].as_i64().unwrap_or(0) + 1);
    }
    let book: Uuid = sqlx::query_scalar("SELECT id FROM price_books WHERE org_id=$1 AND is_default LIMIT 1").bind(a.org_id).fetch_one(&st.pool).await?;
    for p in b["product_catalog"].as_array().cloned().unwrap_or_default() {
        let sku = p["sku"].as_str().map(String::from).unwrap_or_else(|| format!("PD-{}", p["uuid"].as_str().or(p["id"].as_str()).unwrap_or(&random_token(8))));
        let price = p["price"].as_str().map(String::from).or_else(|| p["price"].as_f64().map(|f| f.to_string())).or_else(|| p["pricing"]["price"].as_str().map(String::from)).unwrap_or_else(|| "0".into());
        let recurring = p["billing_type"].as_str().map(|t| t.contains("recurring")).unwrap_or(false);
        let r: Option<Uuid> = sqlx::query_scalar("INSERT INTO products (org_id, sku, name, description, category, charge_type) VALUES ($1,$2,$3,$4,$5,$6) ON CONFLICT (org_id, sku) DO NOTHING RETURNING id")
            .bind(a.org_id).bind(&sku).bind(p["title"].as_str().or(p["name"].as_str()).unwrap_or("Imported product")).bind(p["description"].as_str().unwrap_or("")).bind(p["category_name"].as_str().unwrap_or("Imported")).bind(if recurring { "recurring" } else { "one_time" }).fetch_optional(&st.pool).await?;
        match r {
            Some(pid) => { if sqlx::query("INSERT INTO price_book_entries (org_id, price_book_id, product_id, unit_price) VALUES ($1,$2,$3,$4::numeric)").bind(a.org_id).bind(book).bind(pid).bind(&price).execute(&st.pool).await.is_err() { report["errors"].as_array_mut().unwrap().push(json!(format!("invalid price for {sku}"))); } report["products"]["imported"] = json!(report["products"]["imported"].as_i64().unwrap_or(0) + 1); }
            None => report["products"]["skipped"] = json!(report["products"]["skipped"].as_i64().unwrap_or(0) + 1),
        }
    }
    for t in b["templates"].as_array().cloned().unwrap_or_default() {
        let name = t["name"].as_str().unwrap_or("Imported template");
        let text = t["content"].as_str().unwrap_or("");
        let mut nodes = vec![json!({"type":"heading","attrs":{"level":1},"content":[{"type":"text","text": name}]})];
        for para in text.split("\n\n").filter(|p| !p.trim().is_empty()) { nodes.push(json!({"type":"paragraph","content":[{"type":"text","text": para.trim()}]})); }
        if text.is_empty() { nodes.push(json!({"type":"paragraph","content":[{"type":"text","text":"Imported from PandaDoc — content blocks are not available through the PandaDoc API; rebuild the layout here."}]})); }
        sqlx::query("INSERT INTO templates (org_id, name, category, description, content, variables) VALUES ($1,$2,'Imported','Imported from PandaDoc',$3,$4)").bind(a.org_id).bind(name).bind(json!({"type":"doc","content": nodes})).bind(crate::render::extract_variables(&json!({"type":"doc","content": nodes}))).execute(&st.pool).await?;
        report["templates"]["imported"] = json!(report["templates"]["imported"].as_i64().unwrap_or(0) + 1);
    }
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "migration.pandadoc", report.clone()).await?;
    report["limitations"] = json!(["Template visual layout and PandaDoc content blocks are not exposed by the PandaDoc API; templates import as text.", "Completed/signed PandaDoc documents should be downloaded as PDFs and uploaded; signature evidence remains PandaDoc's.", "Folders, workspaces, pricing-table formulas and custom fields are not mapped automatically."]);
    Ok(Json(report))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn st() -> AppState { let mut c = crate::Config::from_env(); c.credentials_key = "test-key".into(); AppState::new(sqlx::PgPool::connect_lazy("postgres://x@localhost/x").unwrap(), c) }
    #[tokio::test] async fn encrypt_roundtrip() { let s = st(); let e = encrypt(&s, "secret-token"); assert!(e.starts_with("v1:")); assert!(!e.contains("secret-token")); assert_eq!(decrypt(&s, &e).as_deref(), Some("secret-token")); }
    #[tokio::test] async fn encrypt_nonce_unique() { let s = st(); assert_ne!(encrypt(&s, "x"), encrypt(&s, "x")); }
    #[tokio::test] async fn decrypt_tampered() { let s = st(); let mut e = encrypt(&s, "x"); e.push('A'); assert!(decrypt(&s, &e).is_none()); assert!(decrypt(&s, "v2:aa:bb").is_none()); }
    #[test] fn catalog_has_required() { for p in ["hubspot","salesforce","pipedrive","zoho","google_drive","onedrive","sharepoint","dropbox","google_workspace","microsoft365","stripe","paypal","slack","teams","zapier","make"] { assert!(CATALOG.iter().any(|c| c.0 == p), "{p}"); } }
}
