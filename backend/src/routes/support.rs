//! Customer support: public contact / demo requests, in-app support requests, an admin
//! issue tracker for the platform team, and the live service status used by the status page.
use crate::{audit, auth::{client_ip, Auth}, error::{AppError, AppResult}, AppState};
use axum::{extract::{Path, Query, State}, http::{HeaderMap, StatusCode}, routing::{get, patch, post}, Json, Router};
use serde::Deserialize;
use serde_json::{json, Value};
use std::time::{Duration, Instant};
use uuid::Uuid;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/public/contact", post(public_contact))
        .route("/public/status", get(public_status))
        .route("/support/requests", get(my_requests).post(create_request))
        .route("/support/requests/{id}", get(get_request))
        .route("/support/requests/{id}/comments", post(customer_comment))
        .route("/platform/support", get(admin_list))
        .route("/platform/support/{id}", patch(admin_update))
        .route("/platform/support/{id}/comments", post(admin_comment))
}

fn s(b: &Value, k: &str, max: usize) -> AppResult<Option<String>> {
    match b.get(k).and_then(|v| v.as_str()).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()) {
        Some(v) if v.chars().count() > max => Err(AppError::BadRequest(format!("{k} is too long (max {max} characters)"))),
        v => Ok(v),
    }
}
fn platform(a: &Auth) -> AppResult<()> { if a.is_platform_admin { Ok(()) } else { Err(AppError::Forbidden("platform administrators only".into())) } }

async fn notify_team(st: &AppState, number: i64, kind: &str, subject: &str, email: &str) {
    if let Ok(inbox) = std::env::var("SUPPORT_INBOX") {
        if inbox.contains('@') {
            let body = format!("New {kind} request #{number} from {email}\n\nSubject: {subject}\n\nOpen the support queue in the platform admin to reply.");
            let _ = crate::mailer::queue(&st.pool, None, &inbox, &format!("[Support #{number}] {subject}"), &body).await;
        }
    }
}

/// Marketing-site contact and demo form. Rate-limited per IP, honeypot field, no auth.
async fn public_contact(State(st): State<AppState>, headers: HeaderMap, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    let ip = client_ip(&headers);
    if !st.public_limiter.check(&format!("contact:{ip}")) || !st.login_limiter.check(&format!("contact-burst:{ip}")) { return Err(AppError::RateLimited); }
    // honeypot: bots fill every field; humans never see this one
    if b.get("website").and_then(|v| v.as_str()).is_some_and(|v| !v.is_empty()) { return Ok((StatusCode::ACCEPTED, Json(json!({"ok": true})))); }
    let kind = s(&b, "kind", 20)?.unwrap_or("contact".into());
    if !["contact", "demo"].contains(&kind.as_str()) { return Err(AppError::BadRequest("kind must be contact or demo".into())); }
    let email = s(&b, "email", 254)?.ok_or(AppError::BadRequest("email is required".into()))?.to_lowercase();
    if !crate::routes::valid_email(&email) { return Err(AppError::BadRequest("please enter a valid email address".into())); }
    let name = s(&b, "name", 120)?.ok_or(AppError::BadRequest("name is required".into()))?;
    let company = s(&b, "company", 160)?;
    let message = s(&b, "message", 5000)?.unwrap_or_else(|| if kind == "demo" { "Demo requested".into() } else { String::new() });
    if message.is_empty() { return Err(AppError::BadRequest("message is required".into())); }
    let subject = if kind == "demo" { format!("Demo request — {}", company.clone().unwrap_or(name.clone())) } else { s(&b, "subject", 200)?.unwrap_or("Website enquiry".into()) };
    let ctx = json!({"source": "website", "page": s(&b, "page", 300)?, "team_size": s(&b, "team_size", 40)?, "user_agent": headers.get("user-agent").and_then(|v| v.to_str().ok()).map(|u| u.chars().take(200).collect::<String>())});
    let (id, number): (Uuid, i64) = sqlx::query_as("INSERT INTO support_requests (kind, name, email, company, subject, message, context, source_ip) VALUES ($1,$2,$3,$4,$5,$6,$7,$8) RETURNING id, number")
        .bind(&kind).bind(&name).bind(&email).bind(&company).bind(&subject).bind(&message).bind(&ctx).bind(&ip).fetch_one(&st.pool).await?;
    notify_team(&st, number, &kind, &subject, &email).await;
    Ok((StatusCode::CREATED, Json(json!({"ok": true, "reference": format!("WD-{number}"), "id": id}))))
}

async fn create_request(State(st): State<AppState>, a: Auth, headers: HeaderMap, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    let kind = s(&b, "kind", 20)?.unwrap_or("support".into());
    if !["support", "bug", "billing", "security"].contains(&kind.as_str()) { return Err(AppError::BadRequest("kind must be support, bug, billing or security".into())); }
    let subject = s(&b, "subject", 200)?.ok_or(AppError::BadRequest("subject is required".into()))?;
    let message = s(&b, "message", 10000)?.ok_or(AppError::BadRequest("message is required".into()))?;
    let priority = if kind == "security" { "high".to_string() } else { s(&b, "priority", 10)?.filter(|p| ["low", "normal", "high"].contains(&p.as_str())).unwrap_or("normal".into()) };
    // context helps triage; never includes document content
    let ctx = json!({"source": "app", "page": s(&b, "page", 300)?, "user_agent": headers.get("user-agent").and_then(|v| v.to_str().ok()).map(|u| u.chars().take(200).collect::<String>()), "plan": crate::billing::load(&st.pool, a.org_id).await?.map(|x| x.plan_id)});
    let (id, number): (Uuid, i64) = sqlx::query_as("INSERT INTO support_requests (org_id, user_id, kind, name, email, subject, message, priority, context, source_ip) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) RETURNING id, number")
        .bind(a.org_id).bind(a.user_id).bind(&kind).bind(&a.name).bind(&a.email).bind(&subject).bind(&message).bind(&priority).bind(&ctx).bind(client_ip(&headers)).fetch_one(&st.pool).await?;
    audit::record_pool(&st.pool, a.org_id, Some(a.user_id), &a.actor(), "support.request_created", json!({"number": number, "kind": kind})).await?;
    notify_team(&st, number, &kind, &subject, &a.email).await;
    Ok((StatusCode::CREATED, Json(json!({"id": id, "reference": format!("WD-{number}"), "status": "open"}))))
}

async fn my_requests(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    // admins see the organisation's requests; others see their own
    let all = a.can("settings");
    Ok(Json(sqlx::query_scalar("SELECT coalesce(json_agg(r ORDER BY created_at DESC), '[]') FROM (SELECT id, 'WD-' || number AS reference, kind, subject, status, priority, created_at, updated_at FROM support_requests WHERE org_id=$1 AND ($2 OR user_id=$3) ORDER BY created_at DESC LIMIT 100) r")
        .bind(a.org_id).bind(all).bind(a.user_id).fetch_one(&st.pool).await?))
}

async fn get_request(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    let all = a.can("settings");
    let r: Option<Value> = sqlx::query_scalar("SELECT row_to_json(r) FROM (SELECT id, 'WD-' || number AS reference, kind, subject, message, status, priority, created_at, updated_at,
        (SELECT coalesce(json_agg(c ORDER BY created_at), '[]') FROM (SELECT author, body, created_at FROM support_comments WHERE request_id=s.id AND NOT internal) c) AS comments
        FROM support_requests s WHERE id=$1 AND org_id=$2 AND ($3 OR user_id=$4)) r").bind(id).bind(a.org_id).bind(all).bind(a.user_id).fetch_optional(&st.pool).await?.flatten();
    r.map(Json).ok_or(AppError::NotFound)
}

async fn customer_comment(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    let body = s(&b, "body", 10000)?.ok_or(AppError::BadRequest("body is required".into()))?;
    let ok: Option<Uuid> = sqlx::query_scalar("SELECT id FROM support_requests WHERE id=$1 AND org_id=$2 AND (user_id=$3 OR $4)").bind(id).bind(a.org_id).bind(a.user_id).bind(a.can("settings")).fetch_optional(&st.pool).await?;
    ok.ok_or(AppError::NotFound)?;
    sqlx::query("INSERT INTO support_comments (request_id, author, body) VALUES ($1,$2,$3)").bind(id).bind(format!("customer:{}", a.email)).bind(&body).execute(&st.pool).await?;
    sqlx::query("UPDATE support_requests SET status=CASE WHEN status IN ('waiting_on_customer','resolved') THEN 'open' ELSE status END, updated_at=now() WHERE id=$1").bind(id).execute(&st.pool).await?;
    Ok((StatusCode::CREATED, Json(json!({"ok": true}))))
}

#[derive(Deserialize)]
struct ListQ { status: Option<String>, kind: Option<String> }
async fn admin_list(State(st): State<AppState>, a: Auth, Query(q): Query<ListQ>) -> AppResult<Json<Value>> {
    platform(&a)?;
    Ok(Json(sqlx::query_scalar("SELECT coalesce(json_agg(r ORDER BY created_at DESC), '[]') FROM (SELECT s.id, 'WD-' || s.number AS reference, s.kind, s.name, s.email, s.company, s.subject, s.status, s.priority, s.assignee, s.created_at, s.updated_at, o.name AS organization,
        (SELECT count(*) FROM support_comments c WHERE c.request_id=s.id) AS comments
        FROM support_requests s LEFT JOIN organizations o ON o.id=s.org_id WHERE ($1::text IS NULL OR s.status=$1) AND ($2::text IS NULL OR s.kind=$2) ORDER BY s.created_at DESC LIMIT 500) r")
        .bind(q.status).bind(q.kind).fetch_one(&st.pool).await?))
}

async fn admin_update(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    platform(&a)?;
    let status = s(&b, "status", 30)?;
    if let Some(x) = &status { if !["open", "in_progress", "waiting_on_customer", "resolved", "closed"].contains(&x.as_str()) { return Err(AppError::BadRequest("invalid status".into())); } }
    let priority = s(&b, "priority", 10)?;
    if let Some(x) = &priority { if !["low", "normal", "high", "urgent"].contains(&x.as_str()) { return Err(AppError::BadRequest("invalid priority".into())); } }
    let n = sqlx::query("UPDATE support_requests SET status=coalesce($2,status), priority=coalesce($3,priority), assignee=coalesce($4,assignee), updated_at=now() WHERE id=$1")
        .bind(id).bind(&status).bind(&priority).bind(s(&b, "assignee", 120)?).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    Ok(Json(json!({"ok": true})))
}

async fn admin_comment(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    platform(&a)?;
    let body = s(&b, "body", 10000)?.ok_or(AppError::BadRequest("body is required".into()))?;
    let internal = b["internal"].as_bool().unwrap_or(false);
    let row: Option<(String, i64, String)> = sqlx::query_as("SELECT email, number, subject FROM support_requests WHERE id=$1").bind(id).fetch_optional(&st.pool).await?;
    let (email, number, subject) = row.ok_or(AppError::NotFound)?;
    sqlx::query("INSERT INTO support_comments (request_id, author, internal, body) VALUES ($1,$2,$3,$4)").bind(id).bind(format!("support:{}", a.name)).bind(internal).bind(&body).execute(&st.pool).await?;
    if !internal {
        sqlx::query("UPDATE support_requests SET status=CASE WHEN status='open' THEN 'waiting_on_customer' ELSE status END, updated_at=now() WHERE id=$1").bind(id).execute(&st.pool).await?;
        crate::mailer::queue(&st.pool, None, &email, &format!("Re: [WD-{number}] {subject}"), &body).await?;
    }
    Ok((StatusCode::CREATED, Json(json!({"ok": true, "emailed": !internal}))))
}

// ───────────── live status ─────────────

static STATUS_CACHE: std::sync::Mutex<Option<(Instant, Value)>> = std::sync::Mutex::new(None);

fn comp(name: &str, status: &str, detail: Option<String>) -> Value { json!({"name": name, "status": status, "detail": detail}) }

/// Real health of each customer-facing component, measured now (cached 15 s). Statuses:
/// operational | degraded | down. Internal details (hosts, errors) are not exposed.
async fn public_status(State(st): State<AppState>) -> Json<Value> {
    if let Some((at, v)) = STATUS_CACHE.lock().unwrap().clone() { if at.elapsed() < Duration::from_secs(15) { return Json(v); } }
    let mut comps = vec![];
    let t = Instant::now();
    let db_ok = tokio::time::timeout(Duration::from_secs(3), sqlx::query_scalar::<_, i32>("SELECT 1").fetch_one(&st.pool)).await.map(|r| r.is_ok()).unwrap_or(false);
    let db_ms = t.elapsed().as_millis();
    comps.push(comp("Application & API", if db_ok { if db_ms > 1000 { "degraded" } else { "operational" } } else { "down" }, None));
    let storage_ok = tokio::time::timeout(Duration::from_secs(3), st.storage.ensure_ready()).await.map(|r| r.is_ok()).unwrap_or(false);
    comps.push(comp("Document storage", if storage_ok { "operational" } else { "down" }, None));
    let pdf = match &st.cfg.gotenberg_url {
        None => "operational", // built-in renderer
        Some(u) => if reqwest::Client::builder().no_proxy().timeout(Duration::from_secs(3)).build().unwrap().get(format!("{u}/health")).send().await.map(|r| r.status().is_success()).unwrap_or(false) { "operational" } else { "degraded" },
    };
    comps.push(comp("PDF generation", pdf, if pdf == "degraded" { Some("PDF exports may be delayed".into()) } else { None }));
    if db_ok {
        let beat: Option<chrono::DateTime<chrono::Utc>> = sqlx::query_scalar("SELECT beat_at FROM service_heartbeats WHERE name='worker'").fetch_optional(&st.pool).await.ok().flatten();
        let backlog: i64 = sqlx::query_scalar("SELECT count(*) FROM jobs WHERE status='queued' AND run_at < now() - interval '5 minutes'").fetch_one(&st.pool).await.unwrap_or(0);
        let worker = match beat { Some(b) if chrono::Utc::now() - b < chrono::Duration::minutes(2) => if backlog > 100 { "degraded" } else { "operational" }, Some(_) => "down", None => "degraded" };
        comps.push(comp("Email, webhooks & background jobs", worker, if worker != "operational" { Some("Emails and notifications may be delayed".into()) } else { None }));
        let failing: i64 = sqlx::query_scalar("SELECT count(*) FROM outbox_emails WHERE status='failed' AND created_at > now() - interval '15 minutes'").fetch_one(&st.pool).await.unwrap_or(0);
        if failing > 20 { comps.push(comp("Email delivery", "degraded", Some("Some emails are failing to send".into()))); }
    }
    if let Some(addr) = std::env::var("CLAMAV_ADDR").ok().filter(|x| !x.is_empty()) {
        let ok = crate::security::clamd_scan(&addr, b"status-probe").await.is_ok();
        comps.push(comp("File uploads (malware scanning)", if ok { "operational" } else { "down" }, None));
    }
    let overall = if comps.iter().any(|c| c["status"] == "down") { if db_ok { "degraded" } else { "down" } } else if comps.iter().any(|c| c["status"] == "degraded") { "degraded" } else { "operational" };
    let v = json!({"status": overall, "checked_at": chrono::Utc::now(), "components": comps});
    *STATUS_CACHE.lock().unwrap() = Some((Instant::now(), v.clone()));
    Json(v)
}
