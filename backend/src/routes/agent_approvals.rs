//! Human-in-the-loop approvals for AI-agent actions (MCP human mode). See migration 0012.
use crate::{audit, auth::Auth, error::{AppError, AppResult}, AppState};
use axum::{extract::{Path, Query, State}, http::StatusCode, routing::{get, post}, Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/agent-approvals", get(list).post(request))
        .route("/agent-approvals/{id}", get(get_one))
        .route("/agent-approvals/{id}/decision", post(decide))
        .route("/agent-approvals/{id}/consume", post(consume))
}

fn hash_ok(h: &str) -> bool { h.len() == 64 && h.chars().all(|c| c.is_ascii_hexdigit()) }

async fn request(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    let tool = b["tool"].as_str().filter(|t| !t.is_empty() && t.len() <= 64 && t.chars().all(|c| c.is_ascii_alphanumeric() || c == '_')).ok_or(AppError::BadRequest("tool required".into()))?;
    let summary = b["summary"].as_str().map(|s| s.chars().take(2000).collect::<String>()).filter(|s| !s.is_empty()).ok_or(AppError::BadRequest("summary required".into()))?;
    let hash = b["payload_hash"].as_str().filter(|h| hash_ok(h)).ok_or(AppError::BadRequest("payload_hash must be a sha256 hex digest".into()))?;
    let preview = b.get("payload_preview").cloned().unwrap_or(json!({}));
    if preview.to_string().len() > 20_000 { return Err(AppError::BadRequest("payload_preview too large".into())); }
    let id: Uuid = sqlx::query_scalar("INSERT INTO agent_approvals (org_id, requested_by, api_key_hint, tool, summary, payload_hash, payload_preview) VALUES ($1,$2,$3,$4,$5,$6,$7) RETURNING id")
        .bind(a.org_id).bind(a.user_id).bind(if a.via_api_key { "api_key" } else { "session" }).bind(tool).bind(&summary).bind(hash).bind(&preview).fetch_one(&st.pool).await?;
    audit::record_pool(&st.pool, a.org_id, Some(a.user_id), &a.actor(), "agent.approval_requested", json!({"id": id, "tool": tool})).await?;
    let _ = crate::routes::notify(&st.pool, a.org_id, Some(a.user_id), "An AI agent is waiting for your approval", &summary, Some(&format!("/assistant/approvals?id={id}"))).await;
    Ok((StatusCode::CREATED, Json(json!({"id": id, "status": "pending", "approve_url": format!("{}/assistant/approvals?id={id}", st.cfg.public_app_url), "expires_in_seconds": 900}))))
}

async fn get_one(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    sqlx::query("UPDATE agent_approvals SET status='expired' WHERE id=$1 AND status IN ('pending','approved') AND expires_at < now()").bind(id).execute(&st.pool).await?;
    let v: Option<Value> = sqlx::query_scalar("SELECT row_to_json(t) FROM (SELECT id, tool, summary, payload_hash, payload_preview, status, decided_at, expires_at, created_at FROM agent_approvals WHERE id=$1 AND org_id=$2) t").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?.flatten();
    v.map(Json).ok_or(AppError::NotFound)
}

#[derive(Deserialize)]
struct LQ { status: Option<String> }
async fn list(State(st): State<AppState>, a: Auth, Query(q): Query<LQ>) -> AppResult<Json<Value>> {
    sqlx::query("UPDATE agent_approvals SET status='expired' WHERE org_id=$1 AND status IN ('pending','approved') AND expires_at < now()").bind(a.org_id).execute(&st.pool).await?;
    Ok(Json(sqlx::query_scalar("SELECT coalesce(json_agg(t ORDER BY created_at DESC), '[]') FROM (SELECT x.id, x.tool, x.summary, x.payload_preview, x.status, x.expires_at, x.created_at, u.name AS requested_for FROM agent_approvals x LEFT JOIN users u ON u.id=x.requested_by WHERE x.org_id=$1 AND ($2::text IS NULL OR x.status=$2) ORDER BY x.created_at DESC LIMIT 100) t")
        .bind(a.org_id).bind(q.status).fetch_one(&st.pool).await?))
}

/// Only a signed-in person (session) may decide — an API key (the agent itself) never can.
async fn decide(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    if a.via_api_key { return Err(AppError::Forbidden("agent actions must be approved by a person in the Wigmore Doc app, not with an API key".into())); }
    let decision = b["decision"].as_str().filter(|d| *d == "approved" || *d == "rejected").ok_or(AppError::BadRequest("decision must be approved or rejected".into()))?;
    let n = sqlx::query("UPDATE agent_approvals SET status=$3, decided_by=$4, decided_at=now() WHERE id=$1 AND org_id=$2 AND status='pending' AND expires_at > now()")
        .bind(id).bind(a.org_id).bind(decision).bind(a.user_id).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::Conflict("this request is no longer pending (expired, decided or not found)".into())); }
    audit::record_pool(&st.pool, a.org_id, Some(a.user_id), &a.actor(), "agent.approval_decided", json!({"id": id, "decision": decision})).await?;
    Ok(Json(json!({"ok": true, "status": decision})))
}

/// Atomically use an approval once, for exactly the payload that was approved.
async fn consume(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    let hash = b["payload_hash"].as_str().filter(|h| hash_ok(h)).ok_or(AppError::BadRequest("payload_hash required".into()))?;
    let row: Option<(String, String)> = sqlx::query_as("UPDATE agent_approvals SET status='consumed', consumed_at=now() WHERE id=$1 AND org_id=$2 AND status='approved' AND expires_at > now() AND payload_hash=$3 RETURNING tool, summary")
        .bind(id).bind(a.org_id).bind(hash).fetch_optional(&st.pool).await?;
    match row {
        Some((tool, _)) => { audit::record_pool(&st.pool, a.org_id, Some(a.user_id), &a.actor(), "agent.approval_consumed", json!({"id": id, "tool": tool})).await?; Ok(Json(json!({"ok": true, "tool": tool}))) }
        None => {
            let st_: Option<(String, String)> = sqlx::query_as("SELECT status, payload_hash FROM agent_approvals WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
            let why = match st_ { None => "not found".to_string(), Some((_, h)) if h != hash => "the arguments differ from what was approved".into(), Some((s, _)) => format!("approval is {s}") };
            Err(AppError::Conflict(format!("cannot use this approval: {why}")))
        }
    }
}
