//! `Idempotency-Key` support for mutating API calls (POST/PUT/PATCH/DELETE).
//!
//! When a client sends `Idempotency-Key`, the first request's response is stored and any retry
//! with the same key, credential, method and path gets the stored response back
//! (`Idempotent-Replayed: true`) instead of executing again — so retried agent/MCP/integration
//! calls cannot create duplicate documents, quotes, payments or emails.
//!   * same key + different body → 422 (key reuse)
//!   * same key while the first request is still running → 409
//!   * 5xx responses are not stored (the client may retry)
//! Keys are scoped by a hash of the caller's credential, so tenants cannot collide; stored
//! responses expire after 24 h. Multipart uploads are excluded (bodies are not buffered).
use crate::{security::sha256_hex, AppState};
use axum::{body::{to_bytes, Body}, extract::{Request, State}, http::{HeaderValue, Method, StatusCode}, middleware::Next, response::{IntoResponse, Response}};

const MAX_BODY: usize = 2 * 1024 * 1024;

pub fn scope(credential: &str, key: &str, method: &Method, path: &str) -> String { sha256_hex(format!("{}\n{key}\n{method}\n{path}", sha256_hex(credential.as_bytes())).as_bytes()) }

pub async fn layer(State(st): State<AppState>, req: Request, next: Next) -> Response {
    let key = req.headers().get("idempotency-key").and_then(|v| v.to_str().ok()).map(|s| s.trim().to_string());
    let mutating = matches!(*req.method(), Method::POST | Method::PUT | Method::PATCH | Method::DELETE);
    let multipart = req.headers().get("content-type").and_then(|v| v.to_str().ok()).map(|c| c.starts_with("multipart/")).unwrap_or(false);
    let Some(key) = key.filter(|_| mutating && !multipart) else { return next.run(req).await };
    if key.is_empty() || key.len() > 200 { return (StatusCode::BAD_REQUEST, axum::Json(serde_json::json!({"error":"bad_request","message":"Idempotency-Key must be 1–200 characters"}))).into_response(); }
    let cred = req.headers().get("authorization").and_then(|v| v.to_str().ok()).map(String::from)
        .or_else(|| req.headers().get("cookie").and_then(|v| v.to_str().ok()).and_then(|c| c.split(';').map(str::trim).find(|p| p.starts_with("wd_session=")).map(String::from)))
        .unwrap_or_default();
    if cred.is_empty() { return next.run(req).await; } // public endpoints have their own replay protection
    let (parts, body) = req.into_parts();
    let bytes = match to_bytes(body, MAX_BODY).await { Ok(b) => b, Err(_) => return (StatusCode::PAYLOAD_TOO_LARGE, "body too large").into_response() };
    let sc = scope(&cred, &key, &parts.method, parts.uri.path());
    let req_hash = sha256_hex(&bytes);
    let pool = &st.pool;
    let inserted = sqlx::query("INSERT INTO idempotency_keys (scope, request_hash) VALUES ($1,$2) ON CONFLICT (scope) DO NOTHING").bind(&sc).bind(&req_hash).execute(pool).await.map(|r| r.rows_affected()).unwrap_or(0);
    if inserted == 0 {
        let row: Option<(String, Option<i32>, Option<Vec<u8>>, Option<String>, chrono::DateTime<chrono::Utc>)> = sqlx::query_as("SELECT request_hash, status, body, content_type, created_at FROM idempotency_keys WHERE scope=$1").bind(&sc).fetch_optional(pool).await.unwrap_or(None);
        match row {
            Some((_, _, _, _, at)) if at < chrono::Utc::now() - chrono::Duration::hours(24) => { let _ = sqlx::query("DELETE FROM idempotency_keys WHERE scope=$1").bind(&sc).execute(pool).await; }
            Some((h, _, _, _, _)) if h != req_hash => return (StatusCode::UNPROCESSABLE_ENTITY, axum::Json(serde_json::json!({"error":"idempotency_key_reused","message":"this Idempotency-Key was used with a different request body"}))).into_response(),
            Some((_, Some(status), body, ct, _)) => {
                let mut r = Response::new(Body::from(body.unwrap_or_default()));
                *r.status_mut() = StatusCode::from_u16(status as u16).unwrap_or(StatusCode::OK);
                if let Some(ct) = ct.and_then(|c| HeaderValue::from_str(&c).ok()) { r.headers_mut().insert("content-type", ct); }
                r.headers_mut().insert("idempotent-replayed", HeaderValue::from_static("true"));
                return r;
            }
            Some(_) => return (StatusCode::CONFLICT, axum::Json(serde_json::json!({"error":"conflict","message":"a request with this Idempotency-Key is still in progress"}))).into_response(),
            None => {}
        }
        let _ = sqlx::query("INSERT INTO idempotency_keys (scope, request_hash) VALUES ($1,$2) ON CONFLICT (scope) DO NOTHING").bind(&sc).bind(&req_hash).execute(pool).await;
    }
    let res = next.run(Request::from_parts(parts, Body::from(bytes))).await;
    let status = res.status();
    if status.is_server_error() { let _ = sqlx::query("DELETE FROM idempotency_keys WHERE scope=$1").bind(&sc).execute(pool).await; return res; }
    let (rp, rb) = res.into_parts();
    let body = to_bytes(rb, 20 * 1024 * 1024).await.unwrap_or_default();
    let ct = rp.headers.get("content-type").and_then(|v| v.to_str().ok()).map(String::from);
    let _ = sqlx::query("UPDATE idempotency_keys SET status=$2, body=$3, content_type=$4 WHERE scope=$1").bind(&sc).bind(status.as_u16() as i32).bind(body.to_vec()).bind(ct).execute(pool).await;
    Response::from_parts(rp, Body::from(body))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn scope_separates_tenants_paths_and_methods() {
        let a = scope("Bearer k1", "x", &Method::POST, "/api/v1/quotes");
        assert_ne!(a, scope("Bearer k2", "x", &Method::POST, "/api/v1/quotes"));
        assert_ne!(a, scope("Bearer k1", "x", &Method::POST, "/api/v1/documents"));
        assert_ne!(a, scope("Bearer k1", "x", &Method::PUT, "/api/v1/quotes"));
        assert_eq!(a, scope("Bearer k1", "x", &Method::POST, "/api/v1/quotes"));
    }
}
