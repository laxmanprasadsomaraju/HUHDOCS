//! Organisation administration, GDPR controls, usage/billing, and platform administration.
use super::*;
use crate::{audit, auth::Auth};
use axum::{extract::{Path, Query, State}, routing::{get, post}};
use std::collections::HashMap;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/settings/organization", get(get_org).put(update_org))
        .route("/settings/usage", get(usage))
        .route("/settings/plans", get(plans))
        .route("/settings/plan", post(change_plan))
        .route("/settings/audit-log", get(audit_log))
        .route("/settings/audit-log/verify", get(verify_chain))
        .route("/settings/gdpr/export", get(export_org))
        .route("/settings/gdpr/retention/run", post(run_retention))
        .route("/settings/organization/delete", post(delete_org))
        .route("/dev/mailbox", get(mailbox))
        .route("/platform/overview", get(platform_overview))
        .route("/platform/tenants", get(platform_tenants))
        .route("/platform/tenants/{id}/suspend", post(suspend))
}

async fn get_org(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(sqlx::query_scalar(&one_sql("SELECT o.id, o.name, o.slug, o.plan_id, o.data_region, o.brand_color, o.brand_logo_url, o.custom_domain, o.retention_days, o.feature_flags - 'webhook_secret' AS feature_flags, o.created_at FROM organizations o WHERE o.id=$1")).bind(a.org_id).fetch_one(&st.pool).await?))
}

async fn update_org(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("settings")?;
    if let Some(c) = s(&b, "brand_color") { if !regex::Regex::new(r"^#[0-9a-fA-F]{6}$").unwrap().is_match(&c) { return Err(AppError::BadRequest("brand_color must be #RRGGBB".into())); } }
    if let Some(d) = s(&b, "custom_domain") { if !d.is_empty() && !regex::Regex::new(r"^[a-z0-9]([a-z0-9-]*[a-z0-9])?(\.[a-z0-9]([a-z0-9-]*[a-z0-9])?)+$").unwrap().is_match(&d) { return Err(AppError::BadRequest("invalid custom domain".into())); } }
    if let Some(r) = b.get("retention_days").and_then(|x| x.as_i64()) { if !(30..=3650).contains(&r) { return Err(AppError::BadRequest("retention_days must be between 30 and 3650".into())); } }
    if let Some(l) = s(&b, "brand_logo_url") { if !l.is_empty() && !l.starts_with("https://") { return Err(AppError::BadRequest("logo URL must be https".into())); } }
    let flags = b.get("feature_flags").cloned();
    if let Some(f) = &flags { if !f.is_object() { return Err(AppError::BadRequest("feature_flags must be an object".into())); } }
    sqlx::query("UPDATE organizations SET name=coalesce($2,name), brand_color=coalesce($3,brand_color), brand_logo_url=coalesce($4,brand_logo_url), custom_domain=coalesce(nullif($5,''),custom_domain), retention_days=coalesce($6,retention_days), feature_flags=feature_flags || coalesce($7,'{}'::jsonb) WHERE id=$1")
        .bind(a.org_id).bind(s(&b, "name")).bind(s(&b, "brand_color")).bind(s(&b, "brand_logo_url")).bind(s(&b, "custom_domain")).bind(b.get("retention_days").and_then(|x| x.as_i64()).map(|x| x as i32)).bind(flags.clone()).execute(&st.pool).await?;
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "org.settings_updated", json!({"changes": b})).await?;
    Ok(Json(json!({"ok": true})))
}

async fn usage(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    let v: Value = sqlx::query_scalar(&one_sql("SELECT p.id AS plan, p.name AS plan_name, p.monthly_price_eur, p.max_users, p.max_documents_per_month, p.max_storage_mb, p.ai_credits_per_month,
        (SELECT count(*) FROM memberships WHERE org_id=$1) AS users,
        (SELECT count(*) FROM documents WHERE org_id=$1 AND created_at >= date_trunc('month', now())) AS documents_this_month,
        (SELECT coalesce(sum(size_bytes),0) FROM files WHERE org_id=$1) AS storage_bytes,
        (SELECT count(*) FROM ai_requests WHERE org_id=$1 AND created_at >= date_trunc('month', now())) AS ai_requests_this_month,
        (SELECT coalesce(json_object_agg(metric, json_build_object('quantity', q, 'cost_eur', c)), '{}'::json) FROM (SELECT metric, sum(quantity) q, round(sum(quantity*unit_cost_eur),4) c FROM usage_records WHERE org_id=$1 AND occurred_at >= date_trunc('month', now()) GROUP BY metric) x) AS metered_this_month
        FROM organizations o JOIN plans p ON p.id=o.plan_id WHERE o.id=$1")).bind(a.org_id).fetch_one(&st.pool).await?;
    Ok(Json(v))
}

async fn plans(State(st): State<AppState>) -> AppResult<Json<Value>> { Ok(Json(sqlx::query_scalar(&list_sql("SELECT * FROM plans ORDER BY monthly_price_eur")).fetch_one(&st.pool).await?)) }

/// Plan changes are recorded here. Billing collection is not connected to a live payment
/// processor in this build (see KNOWN_LIMITATIONS.md); downgrades are blocked when usage exceeds the target plan.
async fn change_plan(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("billing")?;
    // Paid plans change only through the billing provider (Phase 4). This direct switch remains
    // for platform administrators and for internal (unbilled) organisations.
    let status: Option<String> = sqlx::query_scalar("SELECT status FROM subscriptions WHERE org_id=$1").bind(a.org_id).fetch_optional(&st.pool).await?;
    if !a.is_platform_admin && status.as_deref().is_some_and(|s| s != "internal") { return Err(AppError::Conflict("plan changes go through Settings → Billing (checkout or change plan)".into())); }
    let plan = req_s(&b, "plan_id")?;
    let p: Option<(i32, i32)> = sqlx::query_as("SELECT max_users, max_documents_per_month FROM plans WHERE id=$1").bind(&plan).fetch_optional(&st.pool).await?;
    let (max_users, _) = p.ok_or(AppError::BadRequest("unknown plan".into()))?;
    let users: i64 = sqlx::query_scalar("SELECT count(*) FROM memberships WHERE org_id=$1").bind(a.org_id).fetch_one(&st.pool).await?;
    if users > max_users as i64 { return Err(AppError::Conflict(format!("you have {users} users; the target plan allows {max_users}"))); }
    sqlx::query("UPDATE organizations SET plan_id=$2 WHERE id=$1").bind(a.org_id).bind(&plan).execute(&st.pool).await?;
    sqlx::query("UPDATE subscriptions SET plan_id=$2, updated_at=now() WHERE org_id=$1 AND status='internal'").bind(a.org_id).bind(&plan).execute(&st.pool).await?;
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "billing.plan_changed", json!({"plan": plan})).await?;
    Ok(Json(json!({"plan_id": plan})))
}

async fn audit_log(State(st): State<AppState>, a: Auth, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("audit")?;
    let action = q.get("action").cloned().filter(|x| !x.is_empty());
    let before: i64 = q.get("before").and_then(|x| x.parse().ok()).unwrap_or(i64::MAX);
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT id, document_id, actor, action, ip, details, hash, created_at FROM audit_events WHERE org_id=$1 AND ($2::text IS NULL OR action ILIKE $2 || '%') AND id < $3 ORDER BY id DESC LIMIT 200")).bind(a.org_id).bind(action).bind(before).fetch_one(&st.pool).await?))
}

async fn verify_chain(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("audit")?;
    let (ok, n, bad) = audit::verify_chain(&st.pool, a.org_id).await?;
    Ok(Json(json!({"valid": ok, "events_checked": n, "first_invalid_event": bad})))
}

/// GDPR Art. 20 portability for the whole organisation (JSON). Files are referenced by key.
async fn export_org(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("settings")?;
    let mut out = serde_json::Map::new();
    for (k, sql) in [
        ("organization", "SELECT id, name, slug, plan_id, data_region, created_at FROM organizations WHERE id=$1"),
        ("members", "SELECT u.email, u.name, m.role, m.created_at FROM memberships m JOIN users u ON u.id=m.user_id WHERE m.org_id=$1"),
        ("companies", "SELECT * FROM companies WHERE org_id=$1"), ("contacts", "SELECT * FROM contacts WHERE org_id=$1"),
        ("products", "SELECT * FROM products WHERE org_id=$1"), ("quotes", "SELECT * FROM quotes WHERE org_id=$1"),
        ("documents", "SELECT id, title, kind, status, content, variables, tags, created_at, completed_at, frozen_hash FROM documents WHERE org_id=$1"),
        ("recipients", "SELECT document_id, name, email, role, status, signed_at, declined_at, decline_reason FROM recipients WHERE org_id=$1"),
        ("contracts", "SELECT * FROM contracts WHERE org_id=$1"), ("forms", "SELECT * FROM forms WHERE org_id=$1"), ("form_submissions", "SELECT * FROM form_submissions WHERE org_id=$1"),
        ("workflows", "SELECT id, name, trigger, definition - 'webhook_secret_hash' AS definition, version FROM workflows WHERE org_id=$1"),
        ("payments", "SELECT * FROM payments WHERE org_id=$1"), ("audit_events", "SELECT * FROM audit_events WHERE org_id=$1 ORDER BY id"),
        ("files", "SELECT id, key, filename, mime, size_bytes, sha256, created_at FROM files WHERE org_id=$1"),
    ] { out.insert(k.into(), sqlx::query_scalar::<_, Value>(&list_sql(sql)).bind(a.org_id).fetch_one(&st.pool).await?); }
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "gdpr.org_exported", json!({})).await?;
    Ok(Json(json!({"exported_at": chrono::Utc::now(), "format": "wigmore-export-v1", "data": out})))
}

/// Retention: permanently deletes trashed documents older than 30 days and unsigned drafts
/// beyond the retention window. Completed documents and audit events are retained.
pub async fn retention(st: &AppState, org: Uuid) -> AppResult<u64> {
    let n = sqlx::query("DELETE FROM documents WHERE org_id=$1 AND ((deleted_at IS NOT NULL AND deleted_at < now() - interval '30 days') OR (status IN ('draft','voided','expired','declined') AND updated_at < now() - make_interval(days => (SELECT retention_days FROM organizations WHERE id=$1)))) AND status NOT IN ('completed','partially_signed')")
        .bind(org).execute(&st.pool).await?.rows_affected();
    sqlx::query("DELETE FROM form_submissions WHERE org_id=$1 AND created_at < now() - make_interval(days => (SELECT retention_days FROM organizations WHERE id=$1))").bind(org).execute(&st.pool).await?;
    sqlx::query("DELETE FROM sessions WHERE org_id=$1 AND (expires_at < now() - interval '30 days' OR revoked_at < now() - interval '30 days')").bind(org).execute(&st.pool).await?;
    Ok(n)
}
async fn run_retention(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("settings")?;
    let n = retention(&st, a.org_id).await?;
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "gdpr.retention_run", json!({"documents_deleted": n})).await?;
    Ok(Json(json!({"documents_deleted": n})))
}

async fn delete_org(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("delete_org")?;
    let name: String = sqlx::query_scalar("SELECT name FROM organizations WHERE id=$1").bind(a.org_id).fetch_one(&st.pool).await?;
    if s(&b, "confirm_name").as_deref() != Some(name.as_str()) { return Err(AppError::BadRequest("type the organisation name exactly to confirm deletion".into())); }
    let keys: Vec<String> = sqlx::query_scalar("SELECT key FROM files WHERE org_id=$1").bind(a.org_id).fetch_all(&st.pool).await?;
    for k in keys { let _ = st.storage.delete(&k).await; }
    // audit_events is append-only by trigger; tenant deletion is the one sanctioned purge.
    let mut tx = st.pool.begin().await?;
    sqlx::query("ALTER TABLE audit_events DISABLE TRIGGER audit_events_immutable").execute(&mut *tx).await?;
    sqlx::query("DELETE FROM audit_events WHERE org_id=$1").bind(a.org_id).execute(&mut *tx).await?;
    sqlx::query("ALTER TABLE audit_events ENABLE TRIGGER audit_events_immutable").execute(&mut *tx).await?;
    sqlx::query("ALTER TABLE document_versions DISABLE TRIGGER document_versions_immutable").execute(&mut *tx).await?;
    sqlx::query("DELETE FROM organizations WHERE id=$1").bind(a.org_id).execute(&mut *tx).await?;
    sqlx::query("ALTER TABLE document_versions ENABLE TRIGGER document_versions_immutable").execute(&mut *tx).await?;
    for t in ["activity_events", "deal_room_documents", "deal_room_stakeholders", "deal_room_milestones", "deal_room_comments", "deal_room_views", "connector_sync_logs"] { sqlx::query(&format!("DELETE FROM {t} WHERE org_id=$1")).bind(a.org_id).execute(&mut *tx).await?; }
    tx.commit().await?;
    Ok(Json(json!({"deleted": true})))
}

/// Development mailbox: shows emails the platform would send (SMTP delivery is a deployment concern).
async fn mailbox(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("settings")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT id, to_email, subject, body, created_at FROM outbox_emails WHERE org_id=$1 ORDER BY created_at DESC LIMIT 100")).bind(a.org_id).fetch_one(&st.pool).await?))
}

fn platform(a: &Auth) -> AppResult<()> { if a.is_platform_admin && !a.via_api_key { Ok(()) } else { Err(AppError::Forbidden("platform administrators only".into())) } }

async fn platform_overview(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    platform(&a)?;
    Ok(Json(sqlx::query_scalar(&one_sql("SELECT
        (SELECT count(*) FROM organizations) AS tenants, (SELECT count(*) FROM organizations WHERE suspended) AS suspended, (SELECT count(*) FROM users) AS users,
        (SELECT coalesce(sum(p.monthly_price_eur),0) FROM organizations o JOIN plans p ON p.id=o.plan_id WHERE NOT o.suspended) AS mrr_eur,
        (SELECT coalesce(json_object_agg(plan_id, n),'{}') FROM (SELECT plan_id, count(*) n FROM organizations GROUP BY plan_id) x) AS tenants_by_plan,
        (SELECT coalesce(json_object_agg(metric, json_build_object('quantity', q, 'cost_eur', c)),'{}') FROM (SELECT metric, sum(quantity) q, round(sum(quantity*unit_cost_eur),4) c FROM usage_records WHERE occurred_at >= date_trunc('month', now()) GROUP BY metric) x) AS infrastructure_this_month,
        (SELECT coalesce(sum(cost_eur),0) FROM ai_requests WHERE created_at >= date_trunc('month', now())) AS ai_cost_this_month,
        (SELECT count(*) FROM documents WHERE created_at >= date_trunc('month', now())) AS documents_this_month,
        (SELECT count(*) FROM jobs WHERE status='failed') AS failed_jobs, (SELECT count(*) FROM jobs WHERE status='queued') AS queued_jobs")).fetch_one(&st.pool).await?))
}

async fn platform_tenants(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    platform(&a)?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT o.id, o.name, o.plan_id, o.data_region, o.suspended, o.created_at, p.monthly_price_eur AS revenue_eur,
        (SELECT count(*) FROM memberships m WHERE m.org_id=o.id) AS users, (SELECT count(*) FROM documents d WHERE d.org_id=o.id) AS documents,
        (SELECT coalesce(sum(size_bytes),0) FROM files f WHERE f.org_id=o.id) AS storage_bytes,
        (SELECT round(coalesce(sum(quantity*unit_cost_eur),0),4) FROM usage_records u WHERE u.org_id=o.id AND u.occurred_at >= date_trunc('month', now())) AS cost_eur_this_month,
        (SELECT coalesce(sum(cost_eur),0) FROM ai_requests r WHERE r.org_id=o.id AND r.created_at >= date_trunc('month', now())) AS ai_cost_eur
        FROM organizations o JOIN plans p ON p.id=o.plan_id ORDER BY o.created_at DESC LIMIT 500")).fetch_one(&st.pool).await?))
}

async fn suspend(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    platform(&a)?;
    let v = b.get("suspended").and_then(|x| x.as_bool()).unwrap_or(true);
    let n = sqlx::query("UPDATE organizations SET suspended=$2 WHERE id=$1").bind(id).bind(v).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    audit::record_pool(&st.pool, id, None, &a.actor(), if v { "platform.tenant_suspended" } else { "platform.tenant_reactivated" }, json!({})).await?;
    Ok(Json(json!({"suspended": v})))
}
