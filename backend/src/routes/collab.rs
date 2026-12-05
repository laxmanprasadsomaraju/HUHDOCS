//! Real-time collaboration support for the Hocuspocus server in `collab-server/`.
//!
//! Flow: the editor asks the API for a short-lived, HMAC-signed *ticket* for one document
//! (`POST /documents/{id}/collab-ticket`, normal session/API-key auth). The browser hands the
//! ticket to the WebSocket server, which never sees cookies or passwords. The collab server
//! calls the internal endpoints below with `x-collab-secret: $COLLAB_SECRET`:
//!   * `POST /internal/collab/authorize` — verifies the ticket and returns the user's *current*
//!     read/write rights (membership, role, org suspension, document status). The collab server
//!     re-calls it every few seconds per connection, so revoked rights or a document that left
//!     `draft` (approval, sending, signing) take effect on open connections.
//!   * `GET /internal/collab/documents/{id}` — JSON content + stored Yjs state.
//!   * `PUT /internal/collab/documents/{id}` — persists JSON + Yjs state; refused unless editable.
//! Without `COLLAB_SECRET` the internal endpoints are disabled (404).
use super::*;
use crate::{audit, auth::{role_has, Auth}, lifecycle, render};
use axum::{extract::{Path, State}, http::{HeaderMap, StatusCode}, routing::{get, post}};
use base64::Engine;
use hmac::{Hmac, Mac};
use sha2::Sha256;

const TICKET_TTL_SECS: i64 = 120;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/documents/{id}/collab-ticket", post(ticket))
        .route("/internal/collab/authorize", post(authorize))
        .route("/internal/collab/documents/{id}", get(load).put(store))
}

fn secret() -> Option<String> { std::env::var("COLLAB_SECRET").ok().filter(|s| s.len() >= 16) }

fn sign(secret: &str, payload: &str) -> String {
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).expect("hmac key");
    m.update(payload.as_bytes());
    base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(m.finalize().into_bytes())
}

pub fn make_ticket(secret: &str, doc: Uuid, org: Uuid, user: Uuid, now: i64) -> String {
    let payload = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(json!({"d": doc, "o": org, "u": user, "exp": now + TICKET_TTL_SECS}).to_string());
    format!("{payload}.{}", sign(secret, &payload))
}

/// Returns (doc, org, user) when the signature is valid and the ticket is unexpired.
pub fn verify_ticket(secret: &str, t: &str, now: i64) -> Option<(Uuid, Uuid, Uuid)> {
    let (payload, sig) = t.split_once('.')?;
    let mut m = Hmac::<Sha256>::new_from_slice(secret.as_bytes()).ok()?;
    m.update(payload.as_bytes());
    let raw = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(sig).ok()?;
    m.verify_slice(&raw).ok()?; // constant-time
    let v: Value = serde_json::from_slice(&base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(payload).ok()?).ok()?;
    if v["exp"].as_i64()? < now { return None; }
    Some((v["d"].as_str()?.parse().ok()?, v["o"].as_str()?.parse().ok()?, v["u"].as_str()?.parse().ok()?))
}

fn require_secret(h: &HeaderMap) -> AppResult<()> {
    let s = secret().ok_or(AppError::NotFound)?;
    let got = h.get("x-collab-secret").and_then(|v| v.to_str().ok()).unwrap_or("");
    // constant-time comparison via HMAC of both values
    if sign(&s, got) != sign(&s, &s) { return Err(AppError::Unauthorized); }
    Ok(())
}

async fn ticket(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    if a.via_api_key { return Err(AppError::Forbidden("collaboration requires an interactive user session".into())); }
    let s = secret().ok_or(AppError::Conflict("real-time collaboration is not configured (COLLAB_SECRET)".into()))?;
    let d = super::documents::load_doc(&st, a.org_id, id).await?;
    let url = std::env::var("COLLAB_PUBLIC_URL").unwrap_or_else(|_| "auto".into());
    Ok(Json(json!({"ticket": make_ticket(&s, id, a.org_id, a.user_id, chrono::Utc::now().timestamp()), "url": url, "document_id": id,
        "write": a.can("write") && lifecycle::editable(d["status"].as_str().unwrap_or("")) && d["deleted_at"].is_null(), "expires_in": TICKET_TTL_SECS, "user": {"id": a.user_id, "name": a.name}})))
}

/// Current rights of a user on a document, evaluated from the database every time.
pub async fn rights(st: &AppState, doc: Uuid, org: Uuid, user: Uuid) -> AppResult<Value> {
    let m: Option<(String, String, bool)> = sqlx::query_as("SELECT m.role, u.name, o.suspended FROM memberships m JOIN users u ON u.id=m.user_id JOIN organizations o ON o.id=m.org_id WHERE m.org_id=$1 AND m.user_id=$2")
        .bind(org).bind(user).fetch_optional(&st.pool).await?;
    let d: Option<(String, Option<chrono::DateTime<chrono::Utc>>, i32, bool)> = sqlx::query_as("SELECT status, deleted_at, revision, ydoc IS NULL FROM documents WHERE id=$1 AND org_id=$2").bind(doc).bind(org).fetch_optional(&st.pool).await?;
    let (Some((role, name, suspended)), Some((status, deleted, revision, ydoc_missing))) = (m, d) else { return Ok(json!({"read": false, "write": false})); };
    let read = !suspended && deleted.is_none() && role_has(&role, "read");
    let write = read && role_has(&role, "write") && lifecycle::editable(&status);
    Ok(json!({"read": read, "write": write, "status": status, "revision": revision, "external_change": ydoc_missing, "user": {"id": user, "name": name, "role": role}}))
}

async fn authorize(State(st): State<AppState>, h: HeaderMap, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    require_secret(&h)?;
    let s = secret().unwrap();
    let now = chrono::Utc::now().timestamp();
    // Either a fresh ticket (connect) or the identity established at connect (periodic re-check).
    let (doc, org, user) = match b.get("ticket").and_then(|t| t.as_str()) {
        Some(t) => verify_ticket(&s, t, now).ok_or(AppError::Unauthorized)?,
        None => (parse_uuid(&req_s(&b, "document_id")?)?, parse_uuid(&req_s(&b, "org_id")?)?, parse_uuid(&req_s(&b, "user_id")?)?),
    };
    if let Some(name) = b.get("document_name").and_then(|v| v.as_str()) { if name != doc.to_string() { return Err(AppError::Forbidden("ticket is for another document".into())); } }
    let mut r = rights(&st, doc, org, user).await?;
    r["document_id"] = json!(doc); r["org_id"] = json!(org);
    Ok(Json(r))
}

async fn load(State(st): State<AppState>, h: HeaderMap, Path(id): Path<Uuid>, axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>) -> AppResult<Json<Value>> {
    require_secret(&h)?;
    let org = parse_uuid(q.get("org_id").ok_or(AppError::BadRequest("org_id required".into()))?)?;
    let row: Option<(Value, Option<Vec<u8>>, String, i32)> = sqlx::query_as("SELECT content, ydoc, status, revision FROM documents WHERE id=$1 AND org_id=$2 AND deleted_at IS NULL").bind(id).bind(org).fetch_optional(&st.pool).await?;
    let (content, ydoc, status, revision) = row.ok_or(AppError::NotFound)?;
    Ok(Json(json!({"content": content, "ydoc": ydoc.map(|y| base64::engine::general_purpose::STANDARD.encode(y)), "status": status, "revision": revision})))
}

async fn store(State(st): State<AppState>, h: HeaderMap, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    require_secret(&h)?;
    let org = parse_uuid(&req_s(&b, "org_id")?)?;
    let content = b.get("content").cloned().ok_or(AppError::BadRequest("content required".into()))?;
    if content.get("type").and_then(|t| t.as_str()) != Some("doc") { return Err(AppError::BadRequest("content must be a ProseMirror doc".into())); }
    let ydoc = base64::engine::general_purpose::STANDARD.decode(req_s(&b, "ydoc")?).map_err(|_| AppError::BadRequest("ydoc must be base64".into()))?;
    if ydoc.len() > 20_000_000 || serde_json::to_vec(&content).map(|v| v.len()).unwrap_or(0) > 5_000_000 { return Err(AppError::BadRequest("document too large".into())); }
    let editors: Vec<Uuid> = b.get("editors").and_then(|e| e.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().and_then(|s| s.parse().ok())).collect()).unwrap_or_default();
    let mut tx = st.pool.begin().await?;
    let row: Option<(String, i32, Value)> = sqlx::query_as("SELECT status, revision, variables FROM documents WHERE id=$1 AND org_id=$2 AND deleted_at IS NULL FOR UPDATE").bind(id).bind(org).fetch_optional(&mut *tx).await?;
    let (status, rev, vars) = row.ok_or(AppError::NotFound)?;
    // The single source of truth for locking: only drafts accept collaborative changes.
    if !lifecycle::editable(&status) { return Err(AppError::Conflict(format!("document is {status} and locked for editing"))); }
    // Only users who can still write may be credited with a store.
    for u in &editors { let r = rights(&st, id, org, *u).await?; if !r["write"].as_bool().unwrap_or(false) { return Err(AppError::Forbidden("an editor in this store no longer has write access".into())); } }
    let text = render::to_plain_text(&content, vars.as_object().unwrap_or(&Default::default()));
    sqlx::query("UPDATE documents SET content=$3, ydoc=$4, ydoc_revision=coalesce(ydoc_revision,0)+1, revision=$5, search=to_tsvector('simple', title || ' ' || $6), updated_at=now() WHERE id=$1 AND org_id=$2")
        .bind(id).bind(org).bind(&content).bind(&ydoc).bind(rev + 1).bind(&text).execute(&mut *tx).await?;
    tx.commit().await?;
    audit::record_pool(&st.pool, org, Some(id), &format!("collaboration ({} editor(s))", editors.len()), "document.collab_saved", json!({"revision": rev + 1, "editors": editors})).await?;
    Ok((StatusCode::OK, Json(json!({"revision": rev + 1}))))
}

#[cfg(test)]
mod tests {
    use super::*;
    const S: &str = "0123456789abcdef0123456789abcdef";
    #[test] fn ticket_roundtrip() { let (d, o, u) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()); let t = make_ticket(S, d, o, u, 1000); assert_eq!(verify_ticket(S, &t, 1000), Some((d, o, u))); }
    #[test] fn ticket_expires() { let t = make_ticket(S, Uuid::nil(), Uuid::nil(), Uuid::nil(), 1000); assert!(verify_ticket(S, &t, 1000 + TICKET_TTL_SECS + 1).is_none()); }
    #[test] fn ticket_wrong_secret() { let t = make_ticket(S, Uuid::nil(), Uuid::nil(), Uuid::nil(), 1000); assert!(verify_ticket("another-secret-value-123456", &t, 1000).is_none()); }
    #[test] fn ticket_tampered_payload() {
        let (d, o, u) = (Uuid::new_v4(), Uuid::new_v4(), Uuid::new_v4()); let t = make_ticket(S, d, o, u, 1000); let (_, sig) = t.split_once('.').unwrap();
        let forged = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(json!({"d": d, "o": Uuid::new_v4(), "u": u, "exp": 99999}).to_string());
        assert!(verify_ticket(S, &format!("{forged}.{sig}"), 1000).is_none());
    }
    #[test] fn ticket_garbage() { assert!(verify_ticket(S, "nope", 0).is_none()); assert!(verify_ticket(S, "a.b", 0).is_none()); }
}
