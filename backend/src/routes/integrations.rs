//! Integration framework: catalogue, OAuth 2.0 connect (authorization code + PKCE), API-key and
//! webhook connections, token refresh, revocation, field mapping, sync (pull contacts /
//! employees), push (contact update, invoices), file export (signed PDFs to cloud storage),
//! channel notifications, PayPal orders, inbound provider webhooks with signature + replay
//! protection, outbound webhooks and the PandaDoc migration centre.
//!
//! Credentials are encrypted at rest with AES-256-GCM (key from CREDENTIALS_KEY) and are
//! never returned by the API. Every outbound provider call is logged (operation, HTTP status,
//! attempts, duration, records) in `connector_sync_logs`.
//!
//! Verification status is reported truthfully: adapters are exercised against a recorded-shape
//! mock (`scripts/mock-providers/`), not against live provider accounts. `live_verified` stays
//! false until the owner runs `scripts/verify-integrations.sh` with sandbox credentials.
use super::*;
use crate::{audit, auth::Auth, connectors::{self as cx, AuthKind, Capability}, security::*};
use aes_gcm::{aead::{Aead, KeyInit}, Aes256Gcm, Nonce};
use axum::{body::Bytes, extract::{Path, Query, State}, http::{HeaderMap, StatusCode}, response::{IntoResponse, Redirect}, routing::{delete, get, post}};
use std::sync::LazyLock;

static LIMITER: LazyLock<cx::ConnLimiter> = LazyLock::new(|| cx::ConnLimiter::new(std::env::var("CONNECTOR_RATE_PER_MIN").ok().and_then(|v| v.parse().ok()).unwrap_or(120)));

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/integrations", get(catalog))
        .route("/integrations/oauth/callback", get(oauth_callback))
        .route("/integrations/{provider}/oauth/start", post(oauth_start))
        .route("/integrations/{provider}/connect", post(connect))
        .route("/integrations/{provider}/mapping", post(mapping))
        .route("/integrations/{provider}/test", post(test_connection))
        .route("/integrations/{provider}/sync", post(sync))
        .route("/integrations/{provider}/push-contact", post(push_contact))
        .route("/integrations/{provider}/export", post(export_document))
        .route("/integrations/{provider}/notify", post(notify_channel))
        .route("/integrations/{provider}/invoice", post(push_invoice))
        .route("/integrations/{provider}/payment-order", post(payment_order))
        .route("/integrations/{provider}/logs", get(logs))
        .route("/integrations/{provider}/events", get(events))
        .route("/integrations/{provider}", delete(disconnect))
        .route("/integration-hooks/{provider}/{connector_id}", post(inbound_hook).get(inbound_challenge))
        .route("/webhook-endpoints", get(list_hooks).post(create_hook))
        .route("/webhook-endpoints/{id}", delete(delete_hook))
        .route("/migration/pandadoc", post(migrate_pandadoc))
}

fn derive(secret: &str) -> Aes256Gcm { Aes256Gcm::new_from_slice(&sha2::Sha256::digest(secret.as_bytes())).unwrap() }
/// Current key version (`CREDENTIALS_KEY_VERSION`, default 1). Ciphertexts are tagged `v<N>:`.
fn key_version() -> u32 { std::env::var("CREDENTIALS_KEY_VERSION").ok().and_then(|v| v.parse().ok()).filter(|v| *v >= 1).unwrap_or(1) }
/// Key for a version: the current one, or a retired one from `CREDENTIALS_KEY_PREVIOUS`
/// (`"1=<old key>,2=<older>"`) so stored credentials stay readable during rotation.
fn key_for(st: &AppState, v: u32) -> Option<Aes256Gcm> {
    if v == key_version() { return Some(derive(&st.cfg.credentials_key)); }
    std::env::var("CREDENTIALS_KEY_PREVIOUS").ok()?.split(',').find_map(|kv| { let (n, k) = kv.trim().split_once('=')?; (n.parse::<u32>().ok()? == v).then(|| derive(k)) })
}
fn key(st: &AppState) -> Aes256Gcm { derive(&st.cfg.credentials_key) }

#[cfg(test)]
mod key_tests {
    #[test] fn version_tags_parse() {
        assert!(super::needs_rekey("v0:aa:bb") || super::key_version() == 0);
        assert!(!super::needs_rekey(&format!("v{}:aa:bb", super::key_version())));
        assert!(!super::needs_rekey("garbage"));
    }
}
use sha2::Digest;

pub fn encrypt(st: &AppState, plain: &str) -> String {
    let nonce: [u8; 12] = rand::random();
    let ct = key(st).encrypt(Nonce::from_slice(&nonce), plain.as_bytes()).expect("encrypt");
    use base64::Engine;
    format!("v{}:{}:{}", key_version(), base64::engine::general_purpose::STANDARD.encode(nonce), base64::engine::general_purpose::STANDARD.encode(ct))
}
pub fn decrypt(st: &AppState, enc: &str) -> Option<String> {
    use base64::Engine;
    let mut p = enc.split(':');
    let v: u32 = p.next()?.strip_prefix('v')?.parse().ok()?;
    let nonce = base64::engine::general_purpose::STANDARD.decode(p.next()?).ok()?;
    let ct = base64::engine::general_purpose::STANDARD.decode(p.next()?).ok()?;
    if nonce.len() != 12 { return None; }
    String::from_utf8(key_for(st, v)?.decrypt(Nonce::from_slice(&nonce), ct.as_ref()).ok()?).ok()
}
/// True when a ciphertext was written with a retired key version (re-encrypt it).
pub fn needs_rekey(enc: &str) -> bool { enc.split(':').next().and_then(|t| t.strip_prefix('v')).and_then(|n| n.parse::<u32>().ok()).is_some_and(|v| v != key_version()) }

/// Long-lived encrypted columns (short-lived OAuth/SSO state rows expire within minutes).
pub const REKEY_COLUMNS: &[(&str, &str)] = &[("connectors", "encrypted_credentials"), ("sso_connections", "oidc_client_secret_enc")];

/// Re-encrypt every stored credential under the current key version. Idempotent.
pub async fn rekey_all(st: &AppState) -> anyhow::Result<(u64, u64)> {
    let (mut done, mut failed) = (0u64, 0u64);
    for (table, col) in REKEY_COLUMNS {
        let rows: Vec<(Uuid, String)> = sqlx::query_as(&format!("SELECT id, {col} FROM {table} WHERE {col} IS NOT NULL")).fetch_all(&st.pool).await?;
        for (id, enc) in rows {
            if !needs_rekey(&enc) { continue; }
            match decrypt(st, &enc) {
                Some(plain) => { sqlx::query(&format!("UPDATE {table} SET {col}=$2 WHERE id=$1")).bind(id).bind(encrypt(st, &plain)).execute(&st.pool).await?; done += 1; }
                None => { tracing::error!(%table, %id, "credential cannot be decrypted with any configured key"); failed += 1; }
            }
        }
    }
    Ok((done, failed))
}

fn now() -> i64 { chrono::Utc::now().timestamp() }
fn spec_or_404(p: &str) -> AppResult<&'static cx::Spec> { cx::spec(p).ok_or(AppError::NotFound) }
fn auth_name(k: AuthKind) -> &'static str { match k { AuthKind::OAuth2 => "oauth2", AuthKind::ApiKey => "api_key", AuthKind::Webhook => "webhook", AuthKind::ClientCredentials => "client_credentials" } }
fn cap_name(c: &Capability) -> &'static str { match c { Capability::PullContacts => "pull_contacts", Capability::PushContact => "push_contact", Capability::ExportFile => "export_file", Capability::Notify => "notify", Capability::PushInvoice => "push_invoice", Capability::PullEmployees => "pull_employees", Capability::CreatePayment => "create_payment" } }
fn redirect_uri(st: &AppState) -> String { std::env::var("OAUTH_REDIRECT_URI").unwrap_or_else(|_| format!("{}/api/v1/integrations/oauth/callback", st.cfg.public_app_url.trim_end_matches('/'))) }

async fn catalog(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    let connected: Value = sqlx::query_scalar("SELECT coalesce(json_object_agg(provider, json_build_object('id', id, 'status', status, 'field_mapping', field_mapping, 'config', config - 'webhook_url', 'auth_type', auth_type, 'scopes', scopes, 'external_account', external_account, 'last_sync_at', last_sync_at, 'connected_at', created_at)), '{}'::json) FROM connectors WHERE org_id=$1").bind(a.org_id).fetch_one(&st.pool).await?;
    let mut out: Vec<Value> = cx::SPECS.iter().map(|s| json!({
        "id": s.id, "name": s.name, "category": s.category, "auth": auth_name(s.auth), "scopes": s.scopes,
        "capabilities": s.caps.iter().map(cap_name).collect::<Vec<_>>(),
        "oauth_app_configured": s.auth != AuthKind::OAuth2 || cx::client_credentials(s).is_some(),
        "availability": "implemented", "verification": "mock_contract", "live_verified": false, "setup_docs": s.docs,
        // which endpoint this server actually calls: the contract mock (test/demo) or the real provider
        "provider_mode": if cx::mock_base().is_some() { "mock" } else { "live" },
        "connection": connected.get(s.id),
    })).collect();
    out.push(json!({"id": "pandadoc", "name": "PandaDoc (migration)", "category": "Migration", "auth": "api_key", "capabilities": ["import"], "availability": "implemented", "verification": "fixture", "live_verified": false, "connection": connected.get("pandadoc")}));
    Ok(Json(json!(out)))
}

// ───────────── OAuth 2.0 ─────────────

async fn oauth_start(State(st): State<AppState>, a: Auth, Path(provider): Path<String>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    let spec = spec_or_404(&provider)?;
    if spec.auth != AuthKind::OAuth2 { return Err(AppError::BadRequest(format!("{} connects with {}, not OAuth", spec.name, auth_name(spec.auth)))); }
    let (client_id, _) = cx::client_credentials(spec).ok_or_else(|| AppError::BadRequest(format!("The {} OAuth app is not configured: set {}_CLIENT_ID and {}_CLIENT_SECRET (see docs/INTEGRATIONS_SETUP.md)", spec.name, spec.env, spec.env)))?;
    let state = random_token(32);
    let (verifier, challenge) = cx::pkce_pair();
    let redirect = redirect_uri(&st);
    sqlx::query("DELETE FROM oauth_states WHERE created_at < now() - interval '15 minutes'").execute(&st.pool).await?;
    sqlx::query("INSERT INTO oauth_states (state, org_id, user_id, provider, code_verifier, redirect_uri) VALUES ($1,$2,$3,$4,$5,$6)").bind(&state).bind(a.org_id).bind(a.user_id).bind(&provider).bind(encrypt(&st, &verifier)).bind(&redirect).execute(&st.pool).await?;
    Ok(Json(json!({"authorize_url": cx::authorize_url(spec, &client_id, &redirect, &state, &challenge), "state_expires_in": 900, "scopes": spec.scopes})))
}

#[derive(serde::Deserialize)]
struct CbQ { code: Option<String>, state: Option<String>, error: Option<String>, realm_id: Option<String>, #[serde(rename = "realmId")] realm_id2: Option<String> }

/// Public endpoint the provider redirects the browser to. The single-use `state` (15 min) binds
/// the callback to the organisation and user that started it, so it cannot be replayed or
/// forged across tenants; the PKCE verifier never leaves the server.
async fn oauth_callback(State(st): State<AppState>, Query(q): Query<CbQ>) -> AppResult<Redirect> {
    let app = st.cfg.public_app_url.trim_end_matches('/').to_string();
    let state = q.state.clone().unwrap_or_default();
    let row: Option<(Uuid, Option<Uuid>, String, String, String)> = sqlx::query_as("DELETE FROM oauth_states WHERE state=$1 AND created_at > now() - interval '15 minutes' RETURNING org_id, user_id, provider, code_verifier, redirect_uri").bind(&state).fetch_optional(&st.pool).await?;
    let Some((org, user, provider, venc, redirect)) = row else { return Ok(Redirect::to(&format!("{app}/integrations?error=invalid_or_expired_state"))) };
    if let Some(e) = q.error { return Ok(Redirect::to(&format!("{app}/integrations?provider={provider}&error={}", urlencoding::encode(&e)))); }
    let spec = spec_or_404(&provider)?;
    let (cid, secret) = cx::client_credentials(spec).ok_or(AppError::BadRequest("OAuth app not configured".into()))?;
    let verifier = decrypt(&st, &venc).unwrap_or_default();
    let code = q.code.unwrap_or_default();
    let form = vec![("grant_type", "authorization_code".to_string()), ("code", code), ("redirect_uri", redirect), ("client_id", cid.clone()), ("client_secret", secret.clone()), ("code_verifier", verifier)];
    let url = cx::provider_url(spec.token_url);
    let r = cx::send(|| reqwest::Client::new().post(&url).form(&form), 2).await.map_err(AppError::BadRequest)?;
    let conn_id = upsert_conn(&st, org, &provider, "pending", user).await?;
    if !(200..300).contains(&r.status) || r.body["access_token"].as_str().is_none() {
        log_call(&st, org, conn_id, "oauth.token", "error", &r, None, "token exchange failed").await?;
        return Ok(Redirect::to(&format!("{app}/integrations?provider={provider}&error=token_exchange_failed")));
    }
    let mut tok = r.body.clone();
    if let Some(e) = cx::expiry(&tok, now()) { tok["expires_at"] = json!(e); }
    if let Some(realm) = q.realm_id.or(q.realm_id2) { tok["realm_id"] = json!(realm); }
    // Xero: discover the tenant (organisation) the user granted
    if provider == "xero" {
        let at = tok["access_token"].as_str().unwrap_or("").to_string(); let u = cx::provider_url("https://api.xero.com/connections");
        if let Ok(c) = cx::send(|| reqwest::Client::new().get(&u).bearer_auth(&at), 2).await { tok["tenant_id"] = c.body[0]["tenantId"].clone(); }
    }
    let account = tok["instance_url"].as_str().or(tok["api_domain"].as_str()).or(tok["team"]["name"].as_str()).or(tok["realm_id"].as_str()).or(tok["tenant_id"].as_str()).or(tok["hub_domain"].as_str()).map(String::from);
    let scopes: Vec<String> = tok["scope"].as_str().map(|s| s.split([' ', ',']).filter(|x| !x.is_empty()).map(String::from).collect()).unwrap_or_else(|| spec.scopes.iter().map(|s| s.to_string()).collect());
    sqlx::query("UPDATE connectors SET status='connected', auth_type='oauth2', encrypted_credentials=$3, scopes=$4, external_account=$5, connected_by=$6, webhook_secret=coalesce(webhook_secret,$7) WHERE id=$1 AND org_id=$2")
        .bind(conn_id).bind(org).bind(encrypt(&st, &tok.to_string())).bind(&scopes).bind(&account).bind(user).bind(random_token(24)).execute(&st.pool).await?;
    log_call(&st, org, conn_id, "oauth.token", "ok", &r, None, "authorised").await?;
    audit::record_pool(&st.pool, org, None, &format!("user:{}", user.map(|u| u.to_string()).unwrap_or_default()), "integration.connected", json!({"provider": provider, "auth": "oauth2", "scopes": scopes})).await?;
    Ok(Redirect::to(&format!("{app}/integrations?connected={provider}")))
}

async fn upsert_conn(st: &AppState, org: Uuid, provider: &str, status: &str, user: Option<Uuid>) -> AppResult<Uuid> {
    Ok(sqlx::query_scalar("INSERT INTO connectors (org_id, provider, status, connected_by) VALUES ($1,$2,$3,$4) ON CONFLICT (org_id, provider) DO UPDATE SET connected_by=EXCLUDED.connected_by RETURNING id").bind(org).bind(provider).bind(status).bind(user).fetch_one(&st.pool).await?)
}

/// API key / webhook / client-credential connections.
async fn connect(State(st): State<AppState>, a: Auth, Path(provider): Path<String>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    let config = b.get("config").cloned().unwrap_or(json!({}));
    if provider == "pandadoc" {
        let token = req_s(&b, "api_key")?;
        sqlx::query("INSERT INTO connectors (org_id, provider, status, config, encrypted_credentials, auth_type) VALUES ($1,'pandadoc','connected',$2,$3,'api_key') ON CONFLICT (org_id, provider) DO UPDATE SET config=EXCLUDED.config, encrypted_credentials=EXCLUDED.encrypted_credentials").bind(a.org_id).bind(&config).bind(encrypt(&st, &token)).execute(&st.pool).await?;
        return Ok(Json(json!({"status": "connected"})));
    }
    let spec = spec_or_404(&provider)?;
    let creds = match spec.auth {
        AuthKind::ApiKey => { let k = req_s(&b, "api_key")?; if provider == "bamboohr" && config["subdomain"].as_str().map(|s| s.is_empty() || !s.chars().all(|c| c.is_ascii_alphanumeric() || c == '-')).unwrap_or(true) { return Err(AppError::BadRequest("BambooHR needs config.subdomain (your company's BambooHR subdomain)".into())); } json!({"api_key": k}) }
        AuthKind::ClientCredentials => json!({"client_id": req_s(&b, "client_id")?, "client_secret": req_s(&b, "client_secret")?}),
        AuthKind::Webhook => {
            let url = req_s(&b, "webhook_url").or_else(|_| config["webhook_url"].as_str().map(String::from).ok_or(AppError::BadRequest("'webhook_url' is required".into())))?;
            let ok = match provider.as_str() { "teams" => cx::teams_url_ok(&url), "zapier" => url.starts_with("https://hooks.zapier.com/"), "make" => url::Url::parse(&url).ok().and_then(|u| u.host_str().map(|h| h.ends_with(".make.com"))).unwrap_or(false) && url.starts_with("https://"), _ => false };
            if !ok { return Err(AppError::BadRequest(format!("{} webhook URL is not a recognised {} endpoint", spec.name, spec.name))); }
            json!({"webhook_url": url})
        }
        AuthKind::OAuth2 => {
            // Slack also supports an incoming-webhook connection with no OAuth app.
            if provider == "slack" { let url = config["webhook_url"].as_str().or(b["webhook_url"].as_str()).unwrap_or(""); if !url.starts_with("https://hooks.slack.com/") { return Err(AppError::BadRequest("Use OAuth (Connect) or provide an incoming webhook URL (https://hooks.slack.com/…)".into())); } json!({"webhook_url": url}) }
            else if let Some(t) = s(&b, "access_token") { json!({"access_token": t, "instance_url": config["instance_url"], "api_domain": config["api_domain"], "realm_id": config["realm_id"], "tenant_id": config["tenant_id"]}) }
            else { return Err(AppError::BadRequest(format!("{} connects with OAuth: POST /integrations/{provider}/oauth/start", spec.name))); }
        }
    };
    let mut cfg = config.clone(); if let Some(o) = cfg.as_object_mut() { o.remove("webhook_url"); }
    let id = upsert_conn(&st, a.org_id, &provider, "connected", Some(a.user_id)).await?;
    sqlx::query("UPDATE connectors SET status='connected', config=$3, encrypted_credentials=$4, auth_type=$5, webhook_secret=coalesce(webhook_secret,$6) WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(&cfg).bind(encrypt(&st, &creds.to_string())).bind(if creds.get("webhook_url").is_some() { "webhook" } else { auth_name(spec.auth) }).bind(random_token(24)).execute(&st.pool).await?;
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "integration.connected", json!({"provider": provider, "auth": auth_name(spec.auth)})).await?;
    Ok(Json(json!({"id": id, "status": "connected", "availability": "implemented"})))
}

async fn mapping(State(st): State<AppState>, a: Auth, Path(provider): Path<String>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    let m = b.get("field_mapping").cloned().ok_or(AppError::BadRequest("field_mapping required".into()))?;
    let Some(obj) = m.as_object() else { return Err(AppError::BadRequest("field_mapping must be an object".into())) };
    const ALLOWED: &[&str] = &["email", "first_name", "last_name", "phone", "title", "company", "income_account", "item_ref", "account_code", "folder", "channel"];
    for (k, v) in obj { if !ALLOWED.contains(&k.as_str()) { return Err(AppError::BadRequest(format!("unknown mapping field '{k}' (allowed: {})", ALLOWED.join(", ")))); } if !v.as_str().map(|x| !x.is_empty() && x.len() < 200).unwrap_or(false) { return Err(AppError::BadRequest(format!("mapping for '{k}' must be a provider field name"))); } }
    let n = sqlx::query("UPDATE connectors SET field_mapping=$3 WHERE org_id=$1 AND provider=$2").bind(a.org_id).bind(&provider).bind(&m).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    Ok(Json(json!({"ok": true})))
}

pub struct Conn { pub id: Uuid, pub provider: String, pub creds: Value, pub config: Value, pub mapping: Value, pub webhook_secret: Option<String> }

pub async fn load_conn(st: &AppState, org: Uuid, provider: &str) -> AppResult<Conn> {
    let r: Option<(Uuid, Option<String>, Value, Value, String, Option<String>)> = sqlx::query_as("SELECT id, encrypted_credentials, config, field_mapping, status, webhook_secret FROM connectors WHERE org_id=$1 AND provider=$2").bind(org).bind(provider).fetch_optional(&st.pool).await?;
    let (id, enc, config, mapping, status, ws) = r.ok_or(AppError::BadRequest(format!("{provider} is not connected")))?;
    if status == "revoked" || status == "pending" { return Err(AppError::BadRequest(format!("{provider} is not connected ({status})"))); }
    let plain = decrypt(st, &enc.unwrap_or_default()).ok_or(AppError::BadRequest("stored credentials unreadable (key rotated?)".into()))?;
    let creds = serde_json::from_str::<Value>(&plain).ok().filter(|v| v.is_object()).unwrap_or_else(|| json!({"access_token": plain, "api_key": plain}));
    let mut c = Conn { id, provider: provider.to_string(), creds, config, mapping, webhook_secret: ws };
    refresh_if_needed(st, org, &mut c).await?;
    Ok(c)
}

async fn refresh_if_needed(st: &AppState, org: Uuid, c: &mut Conn) -> AppResult<()> {
    if !cx::needs_refresh(&c.creds, now()) { return Ok(()); }
    let spec = spec_or_404(&c.provider)?;
    let (cid, secret) = cx::client_credentials(spec).ok_or(AppError::BadRequest("OAuth app not configured; cannot refresh token".into()))?;
    let form = vec![("grant_type", "refresh_token".to_string()), ("refresh_token", c.creds["refresh_token"].as_str().unwrap_or("").to_string()), ("client_id", cid), ("client_secret", secret)];
    let url = cx::provider_url(spec.token_url);
    let r = cx::send(|| reqwest::Client::new().post(&url).form(&form), 3).await.map_err(AppError::BadRequest)?;
    if !(200..300).contains(&r.status) {
        log_call(st, org, c.id, "oauth.refresh", "error", &r, None, "refresh failed; reconnect required").await?;
        sqlx::query("UPDATE connectors SET status='reauth_required' WHERE id=$1").bind(c.id).execute(&st.pool).await?;
        return Err(AppError::BadRequest(format!("{} token refresh failed; reconnect the integration", spec.name)));
    }
    for (k, v) in r.body.as_object().cloned().unwrap_or_default() { c.creds[k] = v; }
    if let Some(e) = cx::expiry(&r.body, now()) { c.creds["expires_at"] = json!(e); }
    sqlx::query("UPDATE connectors SET encrypted_credentials=$2, status='connected' WHERE id=$1").bind(c.id).bind(encrypt(st, &c.creds.to_string())).execute(&st.pool).await?;
    log_call(st, org, c.id, "oauth.refresh", "ok", &r, None, "token refreshed").await?;
    Ok(())
}

async fn log_call(st: &AppState, org: Uuid, conn: Uuid, op: &str, status: &str, r: &cx::Resp, records: Option<i32>, msg: &str) -> AppResult<()> {
    let dir = if op.starts_with("pull") { "pull" } else if op.starts_with("oauth") || op == "test" { "test" } else { "push" };
    sqlx::query("INSERT INTO connector_sync_logs (org_id, connector_id, direction, status, attempts, message, http_status, duration_ms, records, operation) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10)")
        .bind(org).bind(conn).bind(dir).bind(status).bind(r.attempts as i32).bind(msg).bind(r.status as i32).bind(r.ms.min(i32::MAX as u128) as i32).bind(records).bind(op).execute(&st.pool).await?;
    Ok(())
}
async fn log_sync(st: &AppState, org: Uuid, conn: Uuid, dir: &str, status: &str, attempts: i32, msg: &str) -> AppResult<()> {
    sqlx::query("INSERT INTO connector_sync_logs (org_id, connector_id, direction, status, attempts, message, operation) VALUES ($1,$2,$3,$4,$5,$6,$3)").bind(org).bind(conn).bind(dir).bind(status).bind(attempts).bind(msg).execute(&st.pool).await?;
    Ok(())
}

fn rate(org: Uuid, provider: &str) -> AppResult<()> { if LIMITER.check(&format!("{org}:{provider}")) { Ok(()) } else { Err(AppError::RateLimited) } }

fn bearer(c: &Conn) -> String { c.creds["access_token"].as_str().unwrap_or("").to_string() }
fn base(c: &Conn) -> String { cx::spec(&c.provider).map(|s| cx::api_base(s, &c.creds)).unwrap_or_default() }

/// Authenticated request builder for a connection.
fn req(c: &Conn, method: reqwest::Method, url: &str) -> reqwest::RequestBuilder {
    let u = cx::provider_url(url);
    let rb = reqwest::Client::new().request(method, u);
    match c.provider.as_str() {
        "zoho" => rb.header("Authorization", format!("Zoho-oauthtoken {}", bearer(c))),
        "stripe" => rb.basic_auth(c.creds["api_key"].as_str().unwrap_or(""), Some("")),
        "bamboohr" => rb.basic_auth(c.creds["api_key"].as_str().unwrap_or(""), Some("x")).header("Accept", "application/json"),
        "xero" => rb.bearer_auth(bearer(c)).header("xero-tenant-id", c.creds["tenant_id"].as_str().unwrap_or("")).header("Accept", "application/json"),
        "quickbooks" => rb.bearer_auth(bearer(c)).header("Accept", "application/json"),
        _ => rb.bearer_auth(bearer(c)),
    }
}

async fn call(st: &AppState, org: Uuid, c: &Conn, op: &str, build: impl Fn() -> reqwest::RequestBuilder) -> AppResult<cx::Resp> {
    rate(org, &c.provider)?;
    let r = match cx::send(build, 3).await { Ok(r) => r, Err(e) => { log_sync(st, org, c.id, if op.starts_with("pull") { "pull" } else { "push" }, "error", 1, &e).await?; return Err(AppError::BadRequest(e)); } };
    if r.status == 429 { log_call(st, org, c.id, op, "rate_limited", &r, None, "provider rate limit after retries").await?; return Err(AppError::RateLimited); }
    if r.status == 401 { sqlx::query("UPDATE connectors SET status='reauth_required' WHERE id=$1").bind(c.id).execute(&st.pool).await?; }
    if !(200..300).contains(&r.status) {
        let detail = r.body.to_string(); let detail: String = detail.chars().take(300).collect();
        log_call(st, org, c.id, op, "error", &r, None, &format!("HTTP {}: {detail}", r.status)).await?;
        return Err(AppError::BadRequest(format!("{} returned HTTP {}", c.provider, r.status)));
    }
    Ok(r)
}

async fn test_connection(State(st): State<AppState>, a: Auth, Path(provider): Path<String>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    let c = load_conn(&st, a.org_id, &provider).await?;
    let b = base(&c);
    let res = match provider.as_str() {
        "hubspot" => call(&st, a.org_id, &c, "test", || req(&c, reqwest::Method::GET, &format!("{b}/crm/v3/objects/contacts?limit=1"))).await,
        "salesforce" => call(&st, a.org_id, &c, "test", || req(&c, reqwest::Method::GET, &format!("{b}/services/data/v60.0/limits"))).await,
        "pipedrive" => call(&st, a.org_id, &c, "test", || req(&c, reqwest::Method::GET, &format!("{b}/api/v1/users/me"))).await,
        "zoho" => call(&st, a.org_id, &c, "test", || req(&c, reqwest::Method::GET, &format!("{b}/crm/v6/org"))).await,
        "google_drive" => call(&st, a.org_id, &c, "test", || req(&c, reqwest::Method::GET, &format!("{b}/drive/v3/about?fields=user"))).await,
        "onedrive" | "sharepoint" => call(&st, a.org_id, &c, "test", || req(&c, reqwest::Method::GET, &format!("{b}/v1.0/me"))).await,
        "dropbox" => call(&st, a.org_id, &c, "test", || req(&c, reqwest::Method::POST, "https://api.dropboxapi.com/2/users/get_current_account")).await,
        "slack" if c.creds["webhook_url"].is_string() => { let u = cx::provider_url(c.creds["webhook_url"].as_str().unwrap()); let cl = guard(&st, &u).await?; call(&st, a.org_id, &c, "test", || cl.post(&u).json(&json!({"text": "Wigmore Doc connection test"}))).await }
        "slack" => call(&st, a.org_id, &c, "test", || req(&c, reqwest::Method::POST, "https://slack.com/api/auth.test")).await,
        "teams" | "zapier" | "make" => { let u = cx::provider_url(c.creds["webhook_url"].as_str().unwrap_or("")); let cl = guard(&st, &u).await?; call(&st, a.org_id, &c, "test", || cl.post(&u).json(&teams_card("Wigmore Doc connection test", "If you can read this, notifications are working.", None))).await }
        "stripe" => call(&st, a.org_id, &c, "test", || req(&c, reqwest::Method::GET, "https://api.stripe.com/v1/balance")).await,
        "paypal" => paypal_token(&st, a.org_id, &c).await.map(|_| cx::Resp { status: 200, body: json!({}), attempts: 1, ms: 0 }),
        "quickbooks" => { let realm = c.creds["realm_id"].as_str().unwrap_or("").to_string(); call(&st, a.org_id, &c, "test", || req(&c, reqwest::Method::GET, &format!("{b}/v3/company/{realm}/companyinfo/{realm}"))).await }
        "xero" => call(&st, a.org_id, &c, "test", || req(&c, reqwest::Method::GET, &format!("{b}/api.xro/2.0/Organisation"))).await,
        "bamboohr" => { let u = bamboo_base(&c); call(&st, a.org_id, &c, "test", || req(&c, reqwest::Method::GET, &format!("{u}/v1/meta/fields"))).await }
        _ => return Err(AppError::BadRequest(format!("{provider} has no connection test"))),
    };
    let (ok, msg) = match &res {
        Ok(r) if provider == "slack" && r.body.get("ok").map(|v| v == &json!(false)).unwrap_or(false) => (false, format!("Slack error: {}", r.body["error"].as_str().unwrap_or("unknown"))),
        Ok(r) => (true, format!("HTTP {}", r.status)), Err(e) => (false, e.to_string()) };
    if let Ok(r) = &res { log_call(&st, a.org_id, c.id, "test", if ok { "ok" } else { "error" }, r, None, &msg).await?; }
    sqlx::query("UPDATE connectors SET status=$3 WHERE id=$1 AND org_id=$2").bind(c.id).bind(a.org_id).bind(if ok { "connected" } else { "error" }).execute(&st.pool).await?;
    Ok(Json(json!({"ok": ok, "message": msg})))
}

fn bamboo_base(c: &Conn) -> String { format!("https://api.bamboohr.com/api/gateway.php/{}", c.config["subdomain"].as_str().unwrap_or("")) }

async fn sync(State(st): State<AppState>, a: Auth, Path(provider): Path<String>, body: Option<Json<Value>>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    let spec = spec_or_404(&provider)?;
    if !spec.caps.iter().any(|c| matches!(c, Capability::PullContacts | Capability::PullEmployees)) { return Err(AppError::BadRequest(format!("{} does not support pull sync", spec.name))); }
    load_conn(&st, a.org_id, &provider).await?;
    if body.map(|b| b["wait"].as_bool().unwrap_or(false)).unwrap_or(false) {
        let n = pull(&st, a.org_id, &provider).await?;
        return Ok(Json(json!({"queued": false, "synchronised": n})));
    }
    crate::worker::enqueue(&st.pool, Some(a.org_id), "connector_sync", json!({"provider": provider, "direction": "pull"}), 0, None).await?;
    Ok(Json(json!({"queued": true})))
}

/// Background sync job (the job runner retries with exponential backoff).
pub async fn run_sync_job(st: &AppState, org: Uuid, p: &Value) -> AppResult<()> { pull(st, org, p["provider"].as_str().unwrap_or("")).await.map(|_| ()) }

/// Pull contacts (CRMs) or employees (HR) into Wigmore contacts, following pagination (max 20 pages).
pub async fn pull(st: &AppState, org: Uuid, provider: &str) -> AppResult<i64> {
    let c = load_conn(st, org, provider).await?;
    let b = base(&c);
    let mut cursor: Option<String> = None; let mut n = 0i64; let mut pages = 0;
    loop {
        pages += 1;
        let url = match provider {
            "hubspot" => format!("{b}/crm/v3/objects/contacts?limit=100&properties=email,firstname,lastname,phone,jobtitle{}", cursor.as_ref().map(|c| format!("&after={c}")).unwrap_or_default()),
            "salesforce" => match &cursor { Some(next) => format!("{b}{next}"), None => format!("{b}/services/data/v60.0/query?q={}", urlencoding::encode("SELECT Id, Email, FirstName, LastName, Phone, Title FROM Contact WHERE Email != null ORDER BY LastModifiedDate DESC LIMIT 2000")) },
            "pipedrive" => format!("{b}/api/v1/persons?limit=100&start={}", cursor.clone().unwrap_or("0".into())),
            "zoho" => format!("{b}/crm/v6/Contacts?fields=Email,First_Name,Last_Name,Phone,Title&per_page=200{}", cursor.as_ref().map(|c| if c.chars().all(|x| x.is_ascii_digit()) { format!("&page={c}") } else { format!("&page_token={c}") }).unwrap_or_default()),
            "bamboohr" => format!("{}/v1/employees/directory", bamboo_base(&c)),
            _ => return Err(AppError::BadRequest(format!("{provider} does not support pull sync"))),
        };
        let r = call(st, org, &c, "pull.contacts", || req(&c, reqwest::Method::GET, &url)).await?;
        let recs = cx::records(provider, &r.body);
        let mut page_n = 0;
        for rec in &recs {
            let Some(m) = cx::map_contact(provider, rec, &c.mapping) else { continue };
            let email = m["email"].as_str().unwrap_or("");
            if !valid_email(email) { continue; }
            sqlx::query("INSERT INTO contacts (org_id, first_name, last_name, email, phone, title, external_ref) SELECT $1,$2,$3,$4,$5,$6,$7 WHERE NOT EXISTS (SELECT 1 FROM contacts WHERE org_id=$1 AND email=$4)").bind(org).bind(m["first_name"].as_str().unwrap_or("")).bind(m["last_name"].as_str().unwrap_or("")).bind(email).bind(m["phone"].as_str()).bind(m["title"].as_str()).bind(json!({format!("{provider}_id"): m["external_id"]})).execute(&st.pool).await?;
            // keep existing contacts in sync (provider is the source for mapped fields)
            sqlx::query("UPDATE contacts SET first_name=CASE WHEN $3<>'' THEN $3 ELSE first_name END, last_name=CASE WHEN $4<>'' THEN $4 ELSE last_name END, phone=coalesce($5,phone), title=coalesce($6,title), external_ref=external_ref || $7, updated_at=now() WHERE org_id=$1 AND email=$2")
                .bind(org).bind(email).bind(m["first_name"].as_str().unwrap_or("")).bind(m["last_name"].as_str().unwrap_or("")).bind(m["phone"].as_str()).bind(m["title"].as_str()).bind(json!({format!("{provider}_id"): m["external_id"]})).execute(&st.pool).await?;
            page_n += 1;
        }
        n += page_n;
        log_call(st, org, c.id, "pull.contacts", "ok", &r, Some(page_n as i32), &format!("page {pages}: {} records, {page_n} contacts", recs.len())).await?;
        cursor = cx::next_page(provider, &r.body);
        if cursor.is_none() || pages >= 20 { break; }
    }
    sqlx::query("UPDATE connectors SET last_sync_at=now() WHERE id=$1").bind(c.id).execute(&st.pool).await?;
    Ok(n)
}

async fn push_contact(State(st): State<AppState>, a: Auth, Path(provider): Path<String>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    let email = req_s(&b, "email")?.to_lowercase();
    let fields = b.get("fields").cloned().unwrap_or(json!({}));
    let (status, out) = crm_update(&st, a.org_id, &provider, &email, &fields).await?;
    Ok(Json(json!({"status": status, "result": out})))
}

/// CRM update used by workflows and the push endpoint. `internal` updates Wigmore's own CRM.
/// Wigmore field names (title, phone, first_name, last_name) are translated per provider.
pub async fn crm_update(st: &AppState, org: Uuid, provider: &str, email: &str, fields: &Value) -> AppResult<(&'static str, Value)> {
    if provider == "internal" {
        let n = sqlx::query("UPDATE contacts SET title=coalesce($3,title), phone=coalesce($4,phone), external_ref = external_ref || $5, updated_at=now() WHERE org_id=$1 AND email=$2")
            .bind(org).bind(email.to_lowercase()).bind(fields.get("title").and_then(|v| v.as_str())).bind(fields.get("phone").and_then(|v| v.as_str())).bind(json!({"last_workflow_update": fields})).execute(&st.pool).await?.rows_affected();
        if n == 0 { return Err(AppError::BadRequest(format!("no contact with email {email}"))); }
        return Ok(("ok", json!({"provider": "internal", "updated": n})));
    }
    let c = load_conn(st, org, provider).await?;
    let b = base(&c);
    let tr = |names: [&str; 4]| -> Value { let mut o = serde_json::Map::new(); for (k, v) in fields.as_object().cloned().unwrap_or_default() { let key = match k.as_str() { "first_name" => names[0], "last_name" => names[1], "phone" => names[2], "title" => names[3], other => other }; o.insert(c.mapping.get(&k).and_then(|x| x.as_str()).unwrap_or(key).to_string(), v); } Value::Object(o) };
    let r = match provider {
        "hubspot" => { let body = json!({"properties": tr(["firstname", "lastname", "phone", "jobtitle"])}); call(st, org, &c, "push.contact", || req(&c, reqwest::Method::PATCH, &format!("{b}/crm/v3/objects/contacts/{}?idProperty=email", urlencoding::encode(email))).json(&body)).await? }
        "salesforce" => {
            let q = format!("{b}/services/data/v60.0/query?q={}", urlencoding::encode(&format!("SELECT Id FROM Contact WHERE Email = '{}' LIMIT 1", email.replace('\'', "\\'"))));
            let found = call(st, org, &c, "push.contact.lookup", || req(&c, reqwest::Method::GET, &q)).await?;
            let id = found.body["records"][0]["Id"].as_str().ok_or_else(|| AppError::BadRequest(format!("no Salesforce contact with email {email}")))?.to_string();
            let body = tr(["FirstName", "LastName", "Phone", "Title"]);
            call(st, org, &c, "push.contact", || req(&c, reqwest::Method::PATCH, &format!("{b}/services/data/v60.0/sobjects/Contact/{id}")).json(&body)).await?
        }
        "pipedrive" => {
            let found = call(st, org, &c, "push.contact.lookup", || req(&c, reqwest::Method::GET, &format!("{b}/api/v1/persons/search?fields=email&exact_match=true&term={}", urlencoding::encode(email)))).await?;
            let id = found.body["data"]["items"][0]["item"]["id"].as_i64().ok_or_else(|| AppError::BadRequest(format!("no Pipedrive person with email {email}")))?;
            let mut body = tr(["first_name", "last_name", "phone", "job_title"]); if let Some(p) = body.get("phone").cloned() { body["phone"] = json!([{"value": p, "primary": true}]); }
            call(st, org, &c, "push.contact", || req(&c, reqwest::Method::PUT, &format!("{b}/api/v1/persons/{id}")).json(&body)).await?
        }
        "zoho" => {
            let found = call(st, org, &c, "push.contact.lookup", || req(&c, reqwest::Method::GET, &format!("{b}/crm/v6/Contacts/search?email={}", urlencoding::encode(email)))).await?;
            let id = found.body["data"][0]["id"].as_str().ok_or_else(|| AppError::BadRequest(format!("no Zoho contact with email {email}")))?.to_string();
            let mut rec = tr(["First_Name", "Last_Name", "Phone", "Title"]); rec["id"] = json!(id);
            let body = json!({"data": [rec]});
            call(st, org, &c, "push.contact", || req(&c, reqwest::Method::PUT, &format!("{b}/crm/v6/Contacts")).json(&body)).await?
        }
        other => return Err(AppError::BadRequest(format!("CRM provider '{other}' is not supported"))),
    };
    log_call(st, org, c.id, "push.contact", "ok", &r, Some(1), &format!("updated {email}")).await?;
    Ok(("ok", json!({"provider": provider, "status": r.status})))
}

/// Upload a document's signed PDF (or its current PDF render) to cloud storage.
async fn export_document(State(st): State<AppState>, a: Auth, Path(provider): Path<String>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    let doc = parse_uuid(&req_s(&b, "document_id")?)?;
    let out = export_signed(&st, a.org_id, &provider, doc).await?;
    audit::record_pool(&st.pool, a.org_id, Some(doc), &a.actor(), "integration.exported", json!({"provider": provider, "file": out})).await?;
    Ok(Json(out))
}

pub async fn export_signed(st: &AppState, org: Uuid, provider: &str, doc: Uuid) -> AppResult<Value> {
    let row: Option<(String, String, Option<String>)> = sqlx::query_as("SELECT title, status, file_key FROM documents WHERE id=$1 AND org_id=$2 AND deleted_at IS NULL").bind(doc).bind(org).fetch_optional(&st.pool).await?;
    let (title, status, key) = row.ok_or(AppError::NotFound)?;
    if status != "completed" { return Err(AppError::BadRequest("only completed (signed) documents can be exported to storage".into())); }
    let bytes = super::documents::read_object(st, org, &key.ok_or(AppError::BadRequest("signed PDF not available yet".into()))?).await?;
    let safe: String = title.chars().map(|ch| if ch.is_alphanumeric() || " -_".contains(ch) { ch } else { '_' }).collect::<String>().trim().chars().take(80).collect();
    let name = format!("{safe}-signed.pdf");
    let c = load_conn(st, org, provider).await?;
    let folder = c.mapping["folder"].as_str().or(c.config["folder"].as_str()).unwrap_or("Wigmore Doc").to_string();
    let sha = sha256_hex(&bytes);
    let r = match provider {
        "google_drive" => {
            let boundary = format!("wigmore{}", random_token(12));
            let meta = json!({"name": name, "mimeType": "application/pdf", "appProperties": {"wigmore_document_id": doc.to_string(), "sha256": sha}, "parents": c.config["folder_id"].as_str().map(|f| vec![f])});
            let mut body = format!("--{boundary}\r\nContent-Type: application/json; charset=UTF-8\r\n\r\n{meta}\r\n--{boundary}\r\nContent-Type: application/pdf\r\n\r\n").into_bytes();
            body.extend_from_slice(&bytes); body.extend_from_slice(format!("\r\n--{boundary}--\r\n").as_bytes());
            call(st, org, &c, "export.file", || req(&c, reqwest::Method::POST, "https://www.googleapis.com/upload/drive/v3/files?uploadType=multipart&fields=id,name,webViewLink").header("Content-Type", format!("multipart/related; boundary={boundary}")).body(body.clone())).await?
        }
        "onedrive" => call(st, org, &c, "export.file", || req(&c, reqwest::Method::PUT, &format!("https://graph.microsoft.com/v1.0/me/drive/root:/{}/{}:/content", urlencoding::encode(&folder), urlencoding::encode(&name))).header("Content-Type", "application/pdf").body(bytes.clone())).await?,
        "sharepoint" => {
            let site = c.config["site_id"].as_str().ok_or(AppError::BadRequest("SharePoint needs config.site_id".into()))?.to_string();
            call(st, org, &c, "export.file", || req(&c, reqwest::Method::PUT, &format!("https://graph.microsoft.com/v1.0/sites/{}/drive/root:/{}/{}:/content", urlencoding::encode(&site), urlencoding::encode(&folder), urlencoding::encode(&name))).header("Content-Type", "application/pdf").body(bytes.clone())).await?
        }
        "dropbox" => {
            let arg = json!({"path": format!("/{folder}/{name}"), "mode": "add", "autorename": true, "mute": false}).to_string();
            // Dropbox-API-Arg must be ASCII: escape non-ASCII as \uXXXX
            let arg: String = arg.chars().map(|ch| if ch.is_ascii() { ch.to_string() } else { format!("\\u{:04x}", ch as u32) }).collect();
            call(st, org, &c, "export.file", || req(&c, reqwest::Method::POST, "https://content.dropboxapi.com/2/files/upload").header("Dropbox-API-Arg", arg.clone()).header("Content-Type", "application/octet-stream").body(bytes.clone())).await?
        }
        other => return Err(AppError::BadRequest(format!("{other} is not a storage integration"))),
    };
    let remote = json!({"id": r.body["id"].as_str().or(r.body["path_display"].as_str()), "name": r.body["name"], "url": r.body["webViewLink"].as_str().or(r.body["webUrl"].as_str())});
    log_call(st, org, c.id, "export.file", "ok", &r, Some(1), &format!("uploaded {name} ({} bytes, sha256 {sha})", bytes.len())).await?;
    Ok(json!({"provider": provider, "filename": name, "bytes": bytes.len(), "sha256": sha, "remote": remote}))
}

fn teams_card(title: &str, text: &str, link: Option<&str>) -> Value {
    let mut body = vec![json!({"type": "TextBlock", "size": "Medium", "weight": "Bolder", "text": title}), json!({"type": "TextBlock", "text": text, "wrap": true})];
    let actions: Vec<Value> = link.map(|l| vec![json!({"type": "Action.OpenUrl", "title": "Open in Wigmore Doc", "url": l})]).unwrap_or_default();
    if body.is_empty() { body.push(json!({})); }
    json!({"type": "message", "attachments": [{"contentType": "application/vnd.microsoft.card.adaptive", "content": {"$schema": "http://adaptivecards.io/schemas/adaptive-card.json", "type": "AdaptiveCard", "version": "1.4", "body": body, "actions": actions}}]})
}

async fn notify_channel(State(st): State<AppState>, a: Auth, Path(provider): Path<String>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    let text = req_s(&b, "text")?;
    let out = notify(&st, a.org_id, &provider, b["title"].as_str().unwrap_or("Wigmore Doc"), &text, b["link"].as_str(), b["channel"].as_str()).await?;
    Ok(Json(out))
}

/// Post a notification to Slack (OAuth bot or incoming webhook), Teams, Zapier or Make.
pub async fn notify(st: &AppState, org: Uuid, provider: &str, title: &str, text: &str, link: Option<&str>, channel: Option<&str>) -> AppResult<Value> {
    let c = load_conn(st, org, provider).await?;
    let r = match provider {
        "slack" if c.creds["webhook_url"].is_string() => { let u = cx::provider_url(c.creds["webhook_url"].as_str().unwrap()); let cl = guard(st, &u).await?; let body = json!({"text": format!("*{title}*\n{text}{}", link.map(|l| format!("\n<{l}|Open in Wigmore Doc>")).unwrap_or_default())}); call(st, org, &c, "notify", || cl.post(&u).json(&body)).await? }
        "slack" => {
            let ch = channel.or(c.mapping["channel"].as_str()).or(c.config["channel"].as_str()).ok_or(AppError::BadRequest("Slack needs a channel (config.channel or mapping.channel)".into()))?.to_string();
            let body = json!({"channel": ch, "text": format!("{title}: {text}"), "blocks": [{"type": "section", "text": {"type": "mrkdwn", "text": format!("*{title}*\n{text}")}}], "unfurl_links": false});
            let r = call(st, org, &c, "notify", || req(&c, reqwest::Method::POST, "https://slack.com/api/chat.postMessage").json(&body)).await?;
            if r.body["ok"] == json!(false) { log_call(st, org, c.id, "notify", "error", &r, None, &format!("Slack: {}", r.body["error"])).await?; return Err(AppError::BadRequest(format!("Slack error: {}", r.body["error"].as_str().unwrap_or("unknown")))); }
            r
        }
        "teams" => { let u = cx::provider_url(c.creds["webhook_url"].as_str().unwrap_or("")); let cl = guard(st, &u).await?; let body = teams_card(title, text, link); call(st, org, &c, "notify", || cl.post(&u).json(&body)).await? }
        "zapier" | "make" => { let u = cx::provider_url(c.creds["webhook_url"].as_str().unwrap_or("")); let cl = guard(st, &u).await?; let body = json!({"title": title, "text": text, "link": link, "org_id": org}); call(st, org, &c, "notify", || cl.post(&u).json(&body)).await? }
        other => return Err(AppError::BadRequest(format!("{other} is not a messaging integration"))),
    };
    log_call(st, org, c.id, "notify", "ok", &r, Some(1), title).await?;
    Ok(json!({"ok": true, "provider": provider, "status": r.status}))
}

async fn push_invoice(State(st): State<AppState>, a: Auth, Path(provider): Path<String>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    let quote = parse_uuid(&req_s(&b, "quote_id")?)?;
    let out = invoice(&st, a.org_id, &provider, quote).await?;
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "integration.invoice_pushed", json!({"provider": provider, "quote_id": quote, "result": out})).await?;
    Ok(Json(out))
}

/// Create a draft invoice in QuickBooks or Xero from an accepted/approved quote. Amounts come
/// from the deterministic CPQ engine's stored totals; nothing is recalculated here.
pub async fn invoice(st: &AppState, org: Uuid, provider: &str, quote: Uuid) -> AppResult<Value> {
    let q: Option<(String, String, Value, Value, String, Option<String>, Option<String>)> = sqlx::query_as("SELECT q.number, q.currency, q.input, q.totals, q.status, coalesce(co.name, ''), ct.email FROM quotes q LEFT JOIN companies co ON co.id=q.company_id LEFT JOIN contacts ct ON ct.id=q.contact_id WHERE q.id=$1 AND q.org_id=$2").bind(quote).bind(org).fetch_optional(&st.pool).await?;
    let (number, currency, input, totals, status, company, email) = q.ok_or(AppError::NotFound)?;
    if !matches!(status.as_str(), "approved" | "accepted" | "sent") { return Err(AppError::BadRequest(format!("quote is {status}; only approved, sent or accepted quotes can be invoiced"))); }
    let customer = company.filter(|c| !c.is_empty()).or(email.clone()).unwrap_or_else(|| "Customer".into());
    let lines = input["lines"].as_array().cloned().unwrap_or_default();
    let c = load_conn(st, org, provider).await?;
    let b = base(&c);
    // idempotency: reserve (org, provider, quote) before calling the provider; a repeat returns the
    // invoice already created instead of a second one. A stale reservation (crash mid-call, > 10 min)
    // is taken over.
    let reserved: Option<i32> = sqlx::query_scalar("INSERT INTO integration_pushes (org_id, provider, kind, local_id) VALUES ($1,$2,'invoice',$3) ON CONFLICT (org_id, provider, kind, local_id) DO UPDATE SET created_at=now() WHERE integration_pushes.remote_id IS NULL AND integration_pushes.created_at < now() - interval '10 minutes' RETURNING 1")
        .bind(org).bind(provider).bind(quote).fetch_optional(&st.pool).await?;
    if reserved.is_none() {
        let prev: Option<Option<String>> = sqlx::query_scalar("SELECT remote_id FROM integration_pushes WHERE org_id=$1 AND provider=$2 AND kind='invoice' AND local_id=$3").bind(org).bind(provider).bind(quote).fetch_optional(&st.pool).await?;
        return match prev.flatten() {
            Some(id) => Ok(json!({"provider": provider, "quote": number, "remote_invoice_id": id, "engine_total": totals["total"], "currency": currency, "status": "draft", "duplicate": true})),
            None => Err(AppError::Conflict("an invoice for this quote is already being created; try again in a moment".into())),
        };
    }
    let r = match provider {
        "xero" => {
            let acct = c.mapping["account_code"].as_str().unwrap_or("200");
            let items: Vec<Value> = lines.iter().map(|l| json!({"Description": l["name"].as_str().or(l["sku"].as_str()).unwrap_or("Item"), "Quantity": l["quantity"].as_str().and_then(|x| x.parse::<f64>().ok()).unwrap_or(1.0), "UnitAmount": l["unit_price"].as_str().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0), "DiscountRate": l["discount_pct"].as_str().and_then(|x| x.parse::<f64>().ok()), "AccountCode": acct})).collect();
            let body = json!({"Invoices": [{"Type": "ACCREC", "Contact": {"Name": customer, "EmailAddress": email}, "Reference": number, "CurrencyCode": currency, "Status": "DRAFT", "LineAmountTypes": "Exclusive", "LineItems": items}]});
            call(st, org, &c, "push.invoice", || req(&c, reqwest::Method::POST, &format!("{b}/api.xro/2.0/Invoices")).json(&body)).await
        }
        "quickbooks" => {
            let realm = c.creds["realm_id"].as_str().ok_or(AppError::BadRequest("QuickBooks realm (company) id missing; reconnect".into()))?.to_string();
            let item = c.mapping["item_ref"].as_str().unwrap_or("1"); let cust = c.config["customer_ref"].as_str().unwrap_or("1");
            let items: Vec<Value> = lines.iter().map(|l| { let qty = l["quantity"].as_str().and_then(|x| x.parse::<f64>().ok()).unwrap_or(1.0); let up = l["unit_price"].as_str().and_then(|x| x.parse::<f64>().ok()).unwrap_or(0.0); json!({"DetailType": "SalesItemLineDetail", "Amount": (qty * up * 100.0).round() / 100.0, "Description": l["name"].as_str().unwrap_or("Item"), "SalesItemLineDetail": {"ItemRef": {"value": item}, "Qty": qty, "UnitPrice": up}}) }).collect();
            let body = json!({"Line": items, "CustomerRef": {"value": cust}, "DocNumber": number.chars().take(21).collect::<String>(), "CurrencyRef": {"value": currency}, "PrivateNote": format!("Wigmore Doc quote {number}; engine total {}", totals["total"].as_str().unwrap_or(""))});
            call(st, org, &c, "push.invoice", || req(&c, reqwest::Method::POST, &format!("{b}/v3/company/{realm}/invoice?minorversion=73")).json(&body)).await
        }
        other => Err(AppError::BadRequest(format!("{other} is not an accounting integration"))),
    };
    let r = match r { Ok(r) => r, Err(e) => {
        sqlx::query("DELETE FROM integration_pushes WHERE org_id=$1 AND provider=$2 AND kind='invoice' AND local_id=$3 AND remote_id IS NULL").bind(org).bind(provider).bind(quote).execute(&st.pool).await?;
        return Err(e);
    } };
    let remote_id = r.body["Invoices"][0]["InvoiceID"].as_str().or(r.body["Invoice"]["Id"].as_str()).map(String::from);
    log_call(st, org, c.id, "push.invoice", "ok", &r, Some(1), &format!("invoice for quote {number}")).await?;
    sqlx::query("UPDATE integration_pushes SET remote_id=$4, completed_at=now() WHERE org_id=$1 AND provider=$2 AND kind='invoice' AND local_id=$3").bind(org).bind(provider).bind(quote).bind(remote_id.clone().unwrap_or_else(|| "unknown".into())).execute(&st.pool).await?;
    Ok(json!({"provider": provider, "quote": number, "remote_invoice_id": remote_id, "engine_total": totals["total"], "currency": currency, "status": "draft"}))
}

async fn paypal_token(st: &AppState, org: Uuid, c: &Conn) -> AppResult<String> {
    let (id, secret) = (c.creds["client_id"].as_str().unwrap_or("").to_string(), c.creds["client_secret"].as_str().unwrap_or("").to_string());
    let url = cx::provider_url(&format!("{}/v1/oauth2/token", paypal_base(c)));
    let r = call(st, org, c, "oauth.client_credentials", || reqwest::Client::new().post(&url).basic_auth(&id, Some(&secret)).form(&[("grant_type", "client_credentials")])).await?;
    r.body["access_token"].as_str().map(String::from).ok_or(AppError::BadRequest("PayPal returned no access token".into()))
}
fn paypal_base(c: &Conn) -> &'static str { if c.config["live"].as_bool().unwrap_or(false) { "https://api-m.paypal.com" } else { "https://api-m.sandbox.paypal.com" } }

/// Create a PayPal order for a payment that Wigmore already recorded (amount from the payment row).
async fn payment_order(State(st): State<AppState>, a: Auth, Path(provider): Path<String>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    if provider != "paypal" { return Err(AppError::BadRequest("payment orders are created through PayPal; Stripe uses /payments/checkout".into())); }
    let pid = parse_uuid(&req_s(&b, "payment_id")?)?;
    let row: Option<(String, String, String)> = sqlx::query_as("SELECT amount::text, currency, status FROM payments WHERE id=$1 AND org_id=$2").bind(pid).bind(a.org_id).fetch_optional(&st.pool).await?;
    let (amount, currency, status) = row.ok_or(AppError::NotFound)?;
    if status == "succeeded" || status == "refunded" { return Err(AppError::Conflict("payment is already paid".into())); }
    let c = load_conn(&st, a.org_id, "paypal").await?;
    let tok = paypal_token(&st, a.org_id, &c).await?;
    let body = json!({"intent": "CAPTURE", "purchase_units": [{"reference_id": pid.to_string(), "custom_id": pid.to_string(), "amount": {"currency_code": currency, "value": amount}}],
        "payment_source": {"paypal": {"experience_context": {"return_url": format!("{}/payments/return?payment={pid}", st.cfg.public_app_url), "cancel_url": format!("{}/payments/cancel?payment={pid}", st.cfg.public_app_url)}}}});
    let url = format!("{}/v2/checkout/orders", paypal_base(&c));
    // PayPal-Request-Id makes order creation idempotent: retries never create a second order.
    let r = call(&st, a.org_id, &c, "payment.order", || reqwest::Client::new().post(cx::provider_url(&url)).bearer_auth(&tok).header("PayPal-Request-Id", format!("wigmore-{pid}")).json(&body)).await?;
    let approve = r.body["links"].as_array().and_then(|l| l.iter().find(|x| x["rel"] == "payer-action" || x["rel"] == "approve")).and_then(|x| x["href"].as_str()).map(String::from);
    sqlx::query("UPDATE payments SET provider='paypal', provider_ref=$3 WHERE id=$1 AND org_id=$2").bind(pid).bind(a.org_id).bind(r.body["id"].as_str()).execute(&st.pool).await.ok();
    log_call(&st, a.org_id, c.id, "payment.order", "ok", &r, Some(1), &format!("order {} for {amount} {currency}", r.body["id"].as_str().unwrap_or(""))).await?;
    Ok(Json(json!({"order_id": r.body["id"], "status": r.body["status"], "approve_url": approve, "amount": amount, "currency": currency})))
}

// ───────────── inbound provider webhooks ─────────────

#[derive(serde::Deserialize)]
struct ChallengeQ { challenge: Option<String> }
/// Dropbox verifies a webhook URL with GET ?challenge=… and expects it echoed back.
async fn inbound_challenge(State(st): State<AppState>, Path((provider, cid)): Path<(String, Uuid)>, Query(q): Query<ChallengeQ>) -> AppResult<impl IntoResponse> {
    let ok: Option<Uuid> = sqlx::query_scalar("SELECT id FROM connectors WHERE id=$1 AND provider=$2").bind(cid).bind(&provider).fetch_optional(&st.pool).await?;
    ok.ok_or(AppError::NotFound)?;
    Ok(([("content-type", "text/plain"), ("x-content-type-options", "nosniff")], q.challenge.unwrap_or_default().chars().filter(|c| c.is_ascii_alphanumeric() || *c == '-' || *c == '_').collect::<String>()))
}

async fn inbound_hook(State(st): State<AppState>, Path((provider, cid)): Path<(String, Uuid)>, headers: HeaderMap, body: Bytes) -> AppResult<(StatusCode, Json<Value>)> {
    let row: Option<(Uuid, Option<String>)> = sqlx::query_as("SELECT org_id, webhook_secret FROM connectors WHERE id=$1 AND provider=$2 AND status <> 'revoked'").bind(cid).bind(&provider).fetch_optional(&st.pool).await?;
    let (org, _ws) = row.ok_or(AppError::NotFound)?;
    let h = |k: &str| headers.get(k).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    let spec = spec_or_404(&provider)?;
    let app_secret = std::env::var(format!("{}_{}", spec.env, if provider == "slack" { "SIGNING_SECRET" } else { "CLIENT_SECRET" })).unwrap_or_default();
    if app_secret.is_empty() { return Err(AppError::BadRequest(format!("{} webhook secret is not configured on this server", spec.name))); }
    let uri = format!("{}/api/v1/integration-hooks/{provider}/{cid}", st.cfg.public_app_url.trim_end_matches('/'));
    let verified = match provider.as_str() {
        "slack" => cx::verify_slack(&app_secret, &h("x-slack-request-timestamp"), &body, &h("x-slack-signature"), now()),
        "hubspot" => cx::verify_hubspot_v3(&app_secret, "POST", &uri, &body, &h("x-hubspot-request-timestamp"), &h("x-hubspot-signature-v3"), now()),
        "dropbox" => cx::verify_dropbox(&app_secret, &body, &h("x-dropbox-signature")),
        _ => Err("provider does not send webhooks to Wigmore"),
    };
    if let Err(e) = verified { tracing::warn!(provider, reason = e, "inbound webhook rejected"); return Err(AppError::Unauthorized); }
    let payload: Value = serde_json::from_slice(&body).unwrap_or(json!({"raw": String::from_utf8_lossy(&body)}));
    if provider == "slack" && payload["type"] == "url_verification" { return Ok((StatusCode::OK, Json(json!({"challenge": payload["challenge"]})))); }
    // Replay protection: the provider's event id (or the body hash) may be processed once.
    let event_key = match provider.as_str() {
        "slack" => payload["event_id"].as_str().map(String::from),
        "hubspot" => payload.as_array().map(|a| a.iter().map(|e| e["eventId"].to_string()).collect::<Vec<_>>().join(",")),
        _ => None,
    }.filter(|s| !s.is_empty()).unwrap_or_else(|| sha256_hex(&body));
    let fresh = sqlx::query("INSERT INTO integration_events (org_id, provider, event_key, payload) VALUES ($1,$2,$3,$4) ON CONFLICT (provider, event_key) DO NOTHING").bind(org).bind(&provider).bind(&event_key).bind(&payload).execute(&st.pool).await?.rows_affected() == 1;
    if !fresh { return Ok((StatusCode::OK, Json(json!({"duplicate": true})))); }
    if provider == "hubspot" { crate::worker::enqueue(&st.pool, Some(org), "connector_sync", json!({"provider": "hubspot", "direction": "pull", "trigger": "webhook"}), 0, Some(format!("hs-sync-{org}-{}", now() / 60))).await?; }
    Ok((StatusCode::OK, Json(json!({"accepted": true}))))
}

async fn events(State(st): State<AppState>, a: Auth, Path(provider): Path<String>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT id, provider, event_key, received_at FROM integration_events WHERE org_id=$1 AND provider=$2 ORDER BY id DESC LIMIT 100")).bind(a.org_id).bind(&provider).fetch_one(&st.pool).await?))
}

async fn logs(State(st): State<AppState>, a: Auth, Path(provider): Path<String>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT l.id, l.direction, l.operation, l.status, l.attempts, l.http_status, l.duration_ms, l.records, l.message, l.created_at FROM connector_sync_logs l JOIN connectors c ON c.id=l.connector_id WHERE c.org_id=$1 AND c.provider=$2 ORDER BY l.id DESC LIMIT 100")).bind(a.org_id).bind(&provider).fetch_one(&st.pool).await?))
}

/// Revoke the grant at the provider (where it offers revocation), then delete the stored credentials.
async fn disconnect(State(st): State<AppState>, a: Auth, Path(provider): Path<String>) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    let mut revoked = json!("not_applicable");
    if let (Some(spec), Ok(c)) = (cx::spec(&provider), load_conn(&st, a.org_id, &provider).await) {
        if !spec.revoke_url.is_empty() && c.creds["access_token"].is_string() {
            let tok = c.creds["refresh_token"].as_str().or(c.creds["access_token"].as_str()).unwrap_or("").to_string();
            let cc = cx::client_credentials(spec);
            let url = cx::provider_url(&spec.revoke_url.replace("{refresh_token}", &urlencoding::encode(&tok)));
            let res = match provider.as_str() {
                "hubspot" => cx::send(|| reqwest::Client::new().delete(&url), 2).await,
                "slack" | "dropbox" => cx::send(|| reqwest::Client::new().post(&url).bearer_auth(bearer(&c)), 2).await,
                "quickbooks" | "xero" => { let (i, s) = cc.clone().unwrap_or_default(); cx::send(|| reqwest::Client::new().post(&url).basic_auth(&i, Some(&s)).header("Accept", "application/json").json(&json!({"token": tok})), 2).await }
                _ => cx::send(|| reqwest::Client::new().post(&url).form(&[("token", tok.as_str())]), 2).await,
            };
            revoked = match &res { Ok(r) if (200..300).contains(&r.status) => json!("revoked"), Ok(r) => json!(format!("provider returned HTTP {}", r.status)), Err(e) => json!(e) };
            if let Ok(r) = &res { log_call(&st, a.org_id, c.id, "oauth.revoke", if (200..300).contains(&r.status) { "ok" } else { "error" }, r, None, "revocation").await?; }
        }
    }
    sqlx::query("DELETE FROM connectors WHERE org_id=$1 AND provider=$2").bind(a.org_id).bind(&provider).execute(&st.pool).await?;
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "integration.disconnected", json!({"provider": provider, "provider_revocation": revoked})).await?;
    Ok(Json(json!({"ok": true, "provider_revocation": revoked})))
}

async fn list_hooks(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("integrations")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT id, url, events, active, created_at FROM webhook_endpoints WHERE org_id=$1 ORDER BY created_at DESC")).bind(a.org_id).fetch_one(&st.pool).await?))
}
async fn create_hook(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("integrations")?;
    let url = req_s(&b, "url")?;
    crate::net::vet(&url, &crate::net::Policy::from_env(st.cfg.allow_private_webhooks)).await.map_err(AppError::BadRequest)?;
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
    #[test] fn teams_card_shape() { let c = teams_card("T", "x", Some("https://a")); assert_eq!(c["attachments"][0]["contentType"], "application/vnd.microsoft.card.adaptive"); assert_eq!(c["attachments"][0]["content"]["actions"][0]["url"], "https://a"); }
}

/// Pinned, SSRF-checked client for a URL a tenant configured (webhook URLs).
async fn guard(st: &AppState, url: &str) -> AppResult<reqwest::Client> {
    crate::net::guarded_client(url, &crate::net::Policy::from_env(st.cfg.allow_private_webhooks)).await.map_err(|e| AppError::BadRequest(format!("webhook URL rejected: {e}")))
}
