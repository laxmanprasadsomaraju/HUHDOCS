pub mod admin;
pub mod agent_approvals;
pub mod ai;
pub mod ai_grounded;
pub mod automation;
pub mod billing;
pub mod campaigns;
pub mod collab;
pub mod catalogue;
pub mod contracts;
pub mod crm;
pub mod dealrooms;
pub mod documents;
pub mod identity;
pub mod integrations;
pub mod journeys;
pub mod migration;
pub mod onboarding;
pub mod pdf_fields;
pub mod payments;
pub mod platform;
pub mod quick_sign;
pub mod quote_selection;
pub mod reports;
pub mod signing;
pub mod signing_ext;
pub mod sso;
pub mod support;

use crate::{error::{AppError, AppResult}, AppState};
use axum::{routing::get, Json, Router};
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

pub fn router() -> Router<AppState> {
    Router::new()
        .route("/health", get(|| async { Json(json!({"status":"ok","service":"wigmore-api","version":env!("CARGO_PKG_VERSION")})) }))
        .route("/health/ready", get(ready))
        .route("/api/v1/health", get(|| async { Json(json!({"status":"ok"})) }))
        .route("/openapi.yaml", get(|| async { ([("content-type", "application/yaml")], include_str!("../../openapi.yaml")) }))
        .nest("/api/v1", Router::new()
            .merge(identity::routes())
            .merge(crm::routes())
            .merge(catalogue::routes())
            .merge(documents::routes())
            .merge(collab::routes())
            .merge(signing::routes())
            .merge(quote_selection::routes())
            .merge(contracts::routes())
            .merge(automation::routes())
            .merge(dealrooms::routes())
            .merge(reports::routes())
            .merge(payments::routes())
            .merge(ai::routes())
            .merge(integrations::routes())
            .merge(admin::routes())
            .merge(platform::routes())
            .merge(migration::routes())
            .merge(pdf_fields::routes())
            .merge(quick_sign::routes())
            .merge(signing_ext::routes())
            .merge(sso::routes())
            .merge(billing::routes())
            .merge(support::routes())
            .merge(onboarding::routes())
            .merge(agent_approvals::routes())
            .merge(campaigns::routes())
            .merge(journeys::routes()))
}

async fn ready(axum::extract::State(st): axum::extract::State<AppState>) -> (axum::http::StatusCode, Json<Value>) {
    let db = sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(&st.pool).await.is_ok();
    let storage = st.storage.ensure_ready().await.is_ok();
    let gotenberg = match &st.cfg.gotenberg_url { None => json!("not configured"), Some(u) => json!(reqwest::Client::new().get(format!("{u}/health")).timeout(std::time::Duration::from_secs(3)).send().await.map(|r| r.status().is_success()).unwrap_or(false)) };
    let jobs_failed: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE status='failed'").fetch_one(&st.pool).await.unwrap_or(-1);
    let ok = db && storage;
    (if ok { axum::http::StatusCode::OK } else { axum::http::StatusCode::SERVICE_UNAVAILABLE }, Json(json!({"status": if ok {"ready"} else {"degraded"}, "database": db, "storage": {"kind": st.storage.kind(), "ok": storage}, "gotenberg": gotenberg, "failed_jobs": jobs_failed})))
}

pub fn list_sql(inner: &str) -> String { format!("SELECT coalesce(json_agg(t), '[]'::json) FROM ({inner}) t") }
pub fn one_sql(inner: &str) -> String { format!("SELECT row_to_json(t) FROM ({inner}) t") }

pub async fn meter(pool: &PgPool, org: Uuid, metric: &str, qty: i64, unit_cost: &str) -> AppResult<()> {
    sqlx::query("INSERT INTO usage_records (org_id, metric, quantity, unit_cost_eur) VALUES ($1,$2,$3,$4::numeric)").bind(org).bind(metric).bind(qty).bind(unit_cost).execute(pool).await?;
    Ok(())
}

pub async fn plan_limits(pool: &PgPool, org: Uuid) -> AppResult<Value> {
    let v: Value = sqlx::query_scalar(&one_sql("SELECT p.* FROM plans p JOIN organizations o ON o.plan_id=p.id WHERE o.id=$1")).bind(org).fetch_one(pool).await?;
    Ok(v)
}

pub async fn check_document_limit(pool: &PgPool, org: Uuid) -> AppResult<()> {
    let p = plan_limits(pool, org).await?;
    let max = p["max_documents_per_month"].as_i64().unwrap_or(0);
    let used: i64 = sqlx::query_scalar("SELECT count(*) FROM documents WHERE org_id=$1 AND created_at >= date_trunc('month', now())").bind(org).fetch_one(pool).await?;
    if used >= max { return Err(AppError::Limit(format!("your plan allows {max} documents per month"))); }
    Ok(())
}

pub async fn check_feature(pool: &PgPool, org: Uuid, feature: &str) -> AppResult<()> {
    let p = plan_limits(pool, org).await?;
    let flags: Value = sqlx::query_scalar("SELECT feature_flags FROM organizations WHERE id=$1").bind(org).fetch_one(pool).await?;
    let on = flags.get(feature).and_then(|v| v.as_bool()).or_else(|| p["features"].get(feature).and_then(|v| v.as_bool())).unwrap_or(false);
    if !on { return Err(AppError::Limit(format!("'{feature}' is not included in your plan"))); }
    Ok(())
}

pub async fn notify(pool: &PgPool, org: Uuid, user: Option<Uuid>, title: &str, body: &str, link: Option<&str>) -> AppResult<()> {
    sqlx::query("INSERT INTO notifications (org_id, user_id, title, body, link) VALUES ($1,$2,$3,$4,$5)").bind(org).bind(user).bind(title).bind(body).bind(link).execute(pool).await?;
    Ok(())
}

pub async fn email(pool: &PgPool, org: Option<Uuid>, to: &str, subject: &str, body: &str) -> AppResult<()> {
    crate::mailer::queue(pool, org, to, subject, body).await?;
    Ok(())
}

pub async fn activity(pool: &PgPool, org: Uuid, doc: Option<Uuid>, recipient: Option<Uuid>, kind: &str) -> AppResult<()> {
    sqlx::query("INSERT INTO activity_events (org_id, document_id, recipient_id, kind) VALUES ($1,$2,$3,$4)").bind(org).bind(doc).bind(recipient).bind(kind).execute(pool).await?;
    Ok(())
}

pub fn parse_uuid(s: &str) -> AppResult<Uuid> { Uuid::parse_str(s).map_err(|_| AppError::NotFound) }

pub fn s(v: &Value, k: &str) -> Option<String> { v.get(k).and_then(|x| x.as_str()).map(|x| x.to_string()) }
pub fn req_s(v: &Value, k: &str) -> AppResult<String> {
    let x = s(v, k).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()).ok_or_else(|| AppError::BadRequest(format!("'{k}' is required")))?;
    if x.len() > 10_000 { return Err(AppError::BadRequest(format!("'{k}' is too long"))); }
    Ok(x)
}
pub fn valid_email(e: &str) -> bool { let re = regex::Regex::new(r"^[^@\s]+@[^@\s]+\.[^@\s]+$").unwrap(); re.is_match(e) && e.len() <= 254 }
