//! Journey orchestrator: multi-step email programs, modelled on Gainsight Journey Orchestrator's
//! program elements (audience, email, conditional wait with action outcomes, evaluate branches,
//! action execution schedule, recurring participant sync) and done our way.
//!
//! A journey is a tree of steps:
//! - `email`: a branded email built with the campaign builder, with optional CC and BCC.
//! - `wait`: a fixed delay.
//! - `condition_wait`: wait up to N for an outcome of an earlier email (opened, clicked, or a
//!   specific link clicked). It follows the *yes* branch when the outcome happens and the *no*
//!   branch when time runs out.
//! - `evaluate`: branch at once on the contact (tag, company, title, email domain, consent).
//! - `update_contact` (add or remove tags), `notify` (the journey owner), `task`,
//!   `run_workflow` (hands the participant to a workflow), and `end`.
//!
//! After a branch finishes, the participant continues with the step after the branching step.
//!
//! Settings:
//! - Send window: days and hours in one IANA time zone. Emails outside it wait for the next
//!   opening; the arithmetic runs in Postgres's tz database, see `wd_next_window`.
//! - Hourly throttle.
//! - Participant sync: once, daily or weekly at a local time, so new matches join.
//! - Exit rules: unsubscribed (always), any of these tags, signed a document.
//! - Re-entry is not allowed.
//!
//! Per-company overrides ("set once, vary per company"): skip a company, use its own send window,
//! add CC addresses (the account manager), or change the sender name.
//!
//! Emails reuse the campaign machinery. Each email step owns a hidden campaign row
//! (`kind='journey'`), so tracking, unsubscribe and suppression behave exactly as for campaigns.
use super::*;
use super::campaigns as cmp;
use crate::{auth::Auth, emailrender::{self as er, Brand}, security::*};
use axum::{extract::{Path, Query, State}, http::StatusCode, routing::{get, post}};
use std::collections::HashMap;

pub const STEP_TYPES: [&str; 10] = ["email", "wait", "condition_wait", "evaluate", "update_contact", "notify", "task", "run_workflow", "end", "sms_placeholder"];
const BRANCHING: [&str; 2] = ["condition_wait", "evaluate"];
const MAX_STEPS: usize = 60;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/journeys", get(list).post(create))
        .route("/journeys/library", get(library_route))
        .route("/journeys/{id}", get(get_one).put(update).delete(archive))
        .route("/journeys/{id}/publish", post(publish))
        .route("/journeys/{id}/pause", post(pause))
        .route("/journeys/{id}/resume", post(resume))
        .route("/journeys/{id}/sync", post(sync_now))
        .route("/journeys/{id}/enroll", post(enroll_api))
        .route("/journeys/{id}/participants", get(participants))
        .route("/journeys/{id}/participants/{pid}", get(participant_activity))
        .route("/journeys/{id}/participants/{pid}/exit", post(exit_participant))
        .route("/journeys/{id}/report", get(report))
}

// ───────────────────────── model ─────────────────────────

fn dur_secs(p: &Value) -> i64 {
    let n = p["amount"].as_i64().unwrap_or(1).max(0);
    n * match p["unit"].as_str().unwrap_or("days") { "minutes" => 60, "hours" => 3600, "weeks" => 604_800, _ => 86_400 }
}

/// Validates the step tree. Returns the ids of email steps in document order.
pub fn validate(steps: &Value) -> Result<Vec<String>, String> {
    let mut ids = std::collections::HashSet::new(); let mut emails = vec![]; let mut count = 0usize;
    fn walk(list: &Value, depth: usize, ids: &mut std::collections::HashSet<String>, emails: &mut Vec<String>, count: &mut usize) -> Result<(), String> {
        let arr = list.as_array().ok_or("steps must be a list")?;
        if depth > 4 { return Err("branches can be nested at most 4 levels".into()); }
        for n in arr {
            *count += 1; if *count > MAX_STEPS { return Err(format!("a journey can have at most {MAX_STEPS} steps")); }
            let id = n["id"].as_str().filter(|i| !i.is_empty() && i.len() <= 40 && i.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')).ok_or("every step needs an id (letters, digits, - or _)")?;
            if !ids.insert(id.to_string()) { return Err(format!("duplicate step id '{id}'")); }
            let ty = n["type"].as_str().unwrap_or("");
            if !STEP_TYPES.contains(&ty) || ty == "sms_placeholder" { return Err(format!("unknown step type '{ty}'")); }
            let p = &n["props"];
            match ty {
                "email" => {
                    if p["subject"].as_str().unwrap_or("").trim().is_empty() { return Err(format!("email step '{id}' needs a subject")); }
                    cmp::clean_design(&p["design"]).map_err(|e| format!("email step '{id}': {e}"))?;
                    for k in ["cc", "bcc"] { if let Some(l) = cmp::clean_emails(&p[k], k).map_err(|e| e.to_string())? { if l.len() > 5 { return Err(format!("email step '{id}': at most 5 {k} addresses")); } } }
                    emails.push(id.to_string());
                }
                "wait" => { let s = dur_secs(p); if !(60..=31_536_000).contains(&s) { return Err(format!("wait step '{id}' must be between 1 minute and 1 year")); } }
                "condition_wait" => {
                    let s = dur_secs(&p["within"]); if !(60..=31_536_000).contains(&s) { return Err(format!("step '{id}': the time limit must be between 1 minute and 1 year")); }
                    if !["opened", "clicked", "link_clicked"].contains(&p["outcome"].as_str().unwrap_or("")) { return Err(format!("step '{id}': outcome must be opened, clicked or link_clicked")); }
                    if p["outcome"] == "link_clicked" && !p["url"].as_str().unwrap_or("").starts_with("http") { return Err(format!("step '{id}': give the link to watch")); }
                    let target = p["email_step"].as_str().unwrap_or("");
                    if target.is_empty() || !emails.contains(&target.to_string()) { return Err(format!("step '{id}' must watch an email step that comes before it")); }
                }
                "evaluate" => {
                    if !["tag", "company", "title", "domain", "consent"].contains(&p["field"].as_str().unwrap_or("")) { return Err(format!("step '{id}': field must be tag, company, title, domain or consent")); }
                    if p["field"] != "consent" && p["value"].as_str().unwrap_or("").trim().is_empty() { return Err(format!("step '{id}': give a value to compare")); }
                }
                "update_contact" => { if super::crm::clean_tags(&p["add_tags"]).unwrap_or_default().is_empty() && super::crm::clean_tags(&p["remove_tags"]).unwrap_or_default().is_empty() { return Err(format!("step '{id}': add or remove at least one tag")); } }
                "notify" | "task" => { if p[if ty == "notify" { "message" } else { "title" }].as_str().unwrap_or("").trim().is_empty() { return Err(format!("step '{id}' needs text")); } }
                "run_workflow" => { if Uuid::parse_str(p["workflow_id"].as_str().unwrap_or("")).is_err() { return Err(format!("step '{id}': choose a workflow")); } }
                _ => {}
            }
            if BRANCHING.contains(&ty) {
                for b in ["yes", "no"] { walk(n.get(b).unwrap_or(&json!([])), depth + 1, ids, emails, count)?; }
            } else if n.get("yes").is_some() || n.get("no").is_some() { return Err(format!("step '{id}' cannot have branches")); }
        }
        Ok(())
    }
    walk(steps, 0, &mut ids, &mut emails, &mut count)?;
    if count == 0 { return Err("add at least one step".into()); }
    Ok(emails)
}

/// Flattens the tree into id → (step, next, yes-start, no-start). Returns the first step id.
pub fn compile(steps: &Value) -> (Option<String>, HashMap<String, (Value, Option<String>, Option<String>, Option<String>)>) {
    let mut map = HashMap::new();
    fn flat(list: &Value, after: Option<String>, map: &mut HashMap<String, (Value, Option<String>, Option<String>, Option<String>)>) -> Option<String> {
        let arr = list.as_array().cloned().unwrap_or_default();
        for (i, n) in arr.iter().enumerate() {
            let next = arr.get(i + 1).and_then(|x| x["id"].as_str().map(String::from)).or_else(|| after.clone());
            let (yes, no) = if BRANCHING.contains(&n["type"].as_str().unwrap_or("")) {
                (flat(n.get("yes").unwrap_or(&json!([])), next.clone(), map).or_else(|| next.clone()), flat(n.get("no").unwrap_or(&json!([])), next.clone(), map).or_else(|| next.clone()))
            } else { (None, None) };
            let next = if n["type"] == "end" { None } else { next };
            map.insert(n["id"].as_str().unwrap_or("").to_string(), (n.clone(), next, yes, no));
        }
        arr.first().and_then(|x| x["id"].as_str().map(String::from)).or(after)
    }
    let first = flat(steps, None, &mut map);
    (first, map)
}

fn clean_settings(v: &Value) -> AppResult<Value> {
    let w = &v["send_window"]; let sy = &v["sync"]; let ex = &v["exit"];
    let hm = |s: &str| regex::Regex::new(r"^([01]\d|2[0-3]):[0-5]\d$").unwrap().is_match(s);
    let days: Vec<i64> = w["days"].as_array().map(|a| a.iter().filter_map(|d| d.as_i64()).filter(|d| (1..=7).contains(d)).collect()).unwrap_or_else(|| vec![1, 2, 3, 4, 5]);
    let (start, end) = (w["start"].as_str().unwrap_or("09:00"), w["end"].as_str().unwrap_or("17:00"));
    if !hm(start) || !hm(end) || start >= end { return Err(AppError::BadRequest("send window: start and end must be HH:MM with start before end".into())); }
    let mode = sy["mode"].as_str().unwrap_or("once"); if !["once", "daily", "weekly"].contains(&mode) { return Err(AppError::BadRequest("sync mode must be once, daily or weekly".into())); }
    let at = sy["time"].as_str().unwrap_or("08:00"); if !hm(at) { return Err(AppError::BadRequest("sync time must be HH:MM".into())); }
    Ok(json!({
        "send_window": {"enabled": w["enabled"].as_bool().unwrap_or(false), "days": days, "start": start, "end": end, "tz": w["tz"].as_str().unwrap_or("Europe/Dublin")},
        "throttle_per_hour": v["throttle_per_hour"].as_i64().unwrap_or(0).clamp(0, 100_000),
        "sync": {"mode": mode, "time": at, "weekday": sy["weekday"].as_i64().unwrap_or(1).clamp(1, 7), "tz": sy["tz"].as_str().unwrap_or("Europe/Dublin")},
        "exit": {"on_tags_any": super::crm::clean_tags(&ex["on_tags_any"]).unwrap_or_default(), "on_document_completed": ex["on_document_completed"].as_bool().unwrap_or(false)},
        "track_opens": v["track_opens"].as_bool().unwrap_or(true), "track_clicks": v["track_clicks"].as_bool().unwrap_or(true),
    }))
}
async fn tz_ok(pool: &PgPool, tz: &str) -> AppResult<bool> { Ok(sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM pg_timezone_names WHERE name=$1)").bind(tz).fetch_one(pool).await?) }

fn clean_overrides(v: &Value) -> AppResult<Value> {
    let mut out = serde_json::Map::new();
    for (k, o) in v.as_object().cloned().unwrap_or_default() {
        Uuid::parse_str(&k).map_err(|_| AppError::BadRequest("company overrides are keyed by company id".into()))?;
        let mut m = serde_json::Map::new();
        m.insert("skip".into(), json!(o["skip"].as_bool().unwrap_or(false)));
        if let Some(cc) = cmp::clean_emails(&o["cc"], "company CC")? { if cc.len() > 5 { return Err(AppError::BadRequest("at most 5 CC addresses per company".into())); } m.insert("cc".into(), json!(cc)); }
        if let Some(f) = o["from_name"].as_str().filter(|f| !f.trim().is_empty()) { m.insert("from_name".into(), json!(f.chars().take(80).collect::<String>())); }
        if o["send_window"].is_object() { m.insert("send_window".into(), clean_settings(&json!({"send_window": o["send_window"]}))?["send_window"].clone()); }
        out.insert(k, Value::Object(m));
    }
    Ok(Value::Object(out))
}

// ───────────────────────── CRUD ─────────────────────────

const COLS: &str = "j.id, j.name, j.description, j.status, j.audience, j.steps, j.settings, j.company_overrides, j.brand_kit_id, j.theme, j.from_name, j.reply_to, j.tags, j.starts_at, j.last_synced_at, j.next_sync_at, j.published_at, j.created_at, j.updated_at, j.created_by,
    (SELECT json_build_object('total', count(*), 'active', count(*) FILTER (WHERE p.state IN ('active','waiting')), 'completed', count(*) FILTER (WHERE p.state='completed'), 'exited', count(*) FILTER (WHERE p.state='exited'), 'failed', count(*) FILTER (WHERE p.state='failed')) FROM journey_participants p WHERE p.journey_id=j.id) AS stats";

async fn load(pool: &PgPool, org: Uuid, id: Uuid) -> AppResult<Value> {
    sqlx::query_scalar::<_, Value>(&one_sql(&format!("SELECT {COLS} FROM journeys j WHERE j.id=$1 AND j.org_id=$2 AND j.status <> 'archived'"))).bind(id).bind(org).fetch_optional(pool).await?.ok_or(AppError::NotFound)
}
async fn get_one(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> { a.require("read")?; Ok(Json(load(&st.pool, a.org_id, id).await?)) }
async fn list(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(json!({"items": sqlx::query_scalar::<_, Value>(&list_sql(&format!("SELECT {COLS} FROM journeys j WHERE j.org_id=$1 AND j.status <> 'archived' ORDER BY j.updated_at DESC LIMIT 200"))).bind(a.org_id).fetch_one(&st.pool).await?})))
}

fn email_step(id: &str, subject: &str, heading: &str, body: &str, button: Option<(&str, &str)>) -> Value {
    let mut blocks = vec![json!({"id": format!("{id}-h"), "type": "heading", "props": {"text": heading, "level": 1}}),
        json!({"id": format!("{id}-t"), "type": "text", "props": {"content": {"type": "doc", "content": body.split("\n\n").map(|p| json!({"type": "paragraph", "content": [{"type": "text", "text": p}]})).collect::<Vec<_>>()}}})];
    if let Some((l, u)) = button { blocks.push(json!({"id": format!("{id}-b"), "type": "button", "props": {"label": l, "url": u}})); }
    json!({"id": id, "type": "email", "props": {"subject": subject, "preheader": "", "design": {"blocks": blocks}, "cc": [], "bcc": []}})
}
/// Ready-made journeys (original copy).
pub fn library() -> Vec<(&'static str, &'static str, &'static str, Value, Value)> {
    vec![
        ("onboarding", "New customer onboarding", "Welcome, a getting-started nudge if they have not clicked, and a check-in task for the account owner.", json!([
            email_step("welcome", "Welcome to {{org_name}}, {{first_name|there}}", "Welcome aboard", "Hi {{first_name|there}}, we're glad you're here. Here's the one thing to do first.", Some(("Get started", "https://example.com/start"))),
            {"id": "w-click", "type": "condition_wait", "props": {"email_step": "welcome", "outcome": "clicked", "within": {"amount": 3, "unit": "days"}},
             "yes": [{"id": "tag-active", "type": "update_contact", "props": {"add_tags": ["onboarding-engaged"]}}],
             "no": [email_step("nudge", "A 2-minute start, {{first_name|there}}", "Still finding your feet?", "Most teams start with one template. Reply and we'll set it up with you.", Some(("Pick a template", "https://example.com/templates")))]},
            {"id": "wait-week", "type": "wait", "props": {"amount": 7, "unit": "days"}},
            {"id": "checkin", "type": "task", "props": {"title": "Onboarding check-in call with {{full_name}} ({{company}})"}}]), json!({"send_window": {"enabled": true, "days": [1,2,3,4,5], "start": "09:00", "end": "17:00", "tz": "Europe/Dublin"}, "sync": {"mode": "daily", "time": "08:00"}})),
        ("renewal", "Renewal 60-day sequence", "Reminder, then an escalation to the account owner if the customer has not opened it.", json!([
            email_step("r1", "Your renewal with {{org_name}} is coming up", "Renewal in 60 days", "Hi {{first_name|there}}, your agreement renews in about 60 days. Anything to change? Just reply.", None),
            {"id": "w-open", "type": "condition_wait", "props": {"email_step": "r1", "outcome": "opened", "within": {"amount": 5, "unit": "days"}},
             "yes": [], "no": [{"id": "escalate", "type": "notify", "props": {"message": "{{full_name}} at {{company}} has not opened the renewal email"}}, email_step("r2", "Quick check on your renewal", "Did this get buried?", "Hi {{first_name|there}}, following up on your renewal. Happy to talk options.", None)]},
            {"id": "r-tag", "type": "update_contact", "props": {"add_tags": ["renewal-contacted"]}}]), json!({"send_window": {"enabled": true, "days": [1,2,3,4], "start": "09:00", "end": "16:00", "tz": "Europe/Dublin"}})),
        ("proposal-chase", "Proposal follow-up", "Follow up on a proposal; stop as soon as they sign.", json!([
            email_step("p1", "Your proposal from {{org_name}}", "Your proposal", "Hi {{first_name|there}}, the proposal is ready for you. Questions? Reply any time.", None),
            {"id": "pw", "type": "wait", "props": {"amount": 3, "unit": "days"}},
            email_step("p2", "Any questions on the proposal?", "Anything we can clarify?", "Hi {{first_name|there}}, happy to walk you through pricing or scope on a short call.", None),
            {"id": "pw2", "type": "wait", "props": {"amount": 4, "unit": "days"}},
            {"id": "pt", "type": "task", "props": {"title": "Call {{full_name}} about the proposal"}}]), json!({"exit": {"on_document_completed": true}, "send_window": {"enabled": true, "days": [1,2,3,4,5], "start": "08:30", "end": "17:30", "tz": "Europe/Dublin"}})),
        ("reengage", "Re-engagement", "Win back quiet contacts; tag the ones who click, branch VIPs to the owner.", json!([
            {"id": "vip", "type": "evaluate", "props": {"field": "tag", "value": "vip"}, "yes": [{"id": "vip-note", "type": "notify", "props": {"message": "VIP {{full_name}} entered the re-engagement journey"}}], "no": []},
            email_step("e1", "We've missed you, {{first_name|there}}", "What's new since you last looked", "A lot has changed. Here are three things customers like you use every week.", Some(("See what's new", "https://example.com/new"))),
            {"id": "c1", "type": "condition_wait", "props": {"email_step": "e1", "outcome": "clicked", "within": {"amount": 7, "unit": "days"}},
             "yes": [{"id": "t-back", "type": "update_contact", "props": {"add_tags": ["re-engaged"], "remove_tags": ["dormant"]}}], "no": [{"id": "t-cold", "type": "update_contact", "props": {"add_tags": ["cold"]}}]}]), json!({"throttle_per_hour": 200})),
    ]
}
async fn library_route(a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(json!(library().into_iter().map(|(slug, name, desc, steps, settings)| json!({"slug": slug, "name": name, "description": desc, "steps": steps, "settings": clean_settings(&settings).unwrap_or(settings)})).collect::<Vec<_>>())))
}

async fn create(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let (name, desc, steps, settings) = match s(&b, "library_slug") {
        Some(slug) => { let (_, n, d, s, se) = library().into_iter().find(|x| x.0 == slug).ok_or(AppError::BadRequest("unknown journey template".into()))?; (n.to_string(), d.to_string(), s, se) }
        None => (s(&b, "name").unwrap_or_else(|| "Untitled journey".into()), String::new(), b.get("steps").cloned().unwrap_or(json!([])), b.get("settings").cloned().unwrap_or(json!({}))),
    };
    let settings = clean_settings(&settings)?;
    let k = cmp::default_kit(&st.pool, a.org_id).await?;
    let id: Uuid = sqlx::query_scalar("INSERT INTO journeys (org_id, name, description, steps, settings, brand_kit_id, theme, from_name, created_by) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9) RETURNING id")
        .bind(a.org_id).bind(s(&b, "name").unwrap_or(name).chars().take(160).collect::<String>()).bind(desc).bind(steps).bind(settings).bind(k["id"].as_str().and_then(|x| Uuid::parse_str(x).ok()))
        .bind(k["email_theme"].as_str().unwrap_or("classic")).bind(k["name"].as_str().unwrap_or("")).bind(a.user_id).fetch_one(&st.pool).await?;
    crate::audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "journey.created", json!({"id": id})).await?;
    Ok((StatusCode::CREATED, Json(load(&st.pool, a.org_id, id).await?)))
}

async fn update(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let j = load(&st.pool, a.org_id, id).await?;
    if !["draft", "paused"].contains(&j["status"].as_str().unwrap_or("")) { return Err(AppError::Conflict("pause the journey before editing it".into())); }
    if let Some(steps) = b.get("steps") { if steps.to_string().len() > 600_000 { return Err(AppError::BadRequest("journey is too large".into())); } if !steps.is_array() { return Err(AppError::BadRequest("steps must be a list".into())); } }
    let settings = match b.get("settings") { Some(v) => { let c = clean_settings(v)?; for t in [c["send_window"]["tz"].as_str().unwrap_or(""), c["sync"]["tz"].as_str().unwrap_or("")] { if !tz_ok(&st.pool, t).await? { return Err(AppError::BadRequest(format!("unknown time zone {t}"))); } } Some(c) } None => None };
    let audience = match b.get("audience") { Some(v) => Some(cmp::clean_audience(v)?), None => None };
    let overrides = match b.get("company_overrides") { Some(v) => Some(clean_overrides(v)?), None => None };
    if let Some(t) = s(&b, "theme") { if !er::theme_ok(&t) { return Err(AppError::BadRequest("unknown theme".into())); } }
    if let Some(r) = s(&b, "reply_to").filter(|r| !r.is_empty()) { if !valid_email(&r) { return Err(AppError::BadRequest("reply-to must be an email".into())); } }
    let kit_id = match s(&b, "brand_kit_id") { Some(k) => { let k = parse_uuid(&k)?; cmp::kit(&st, a.org_id, Some(k)).await?; Some(k) } None => None };
    let starts = match s(&b, "starts_at") { Some(x) if !x.is_empty() => Some(chrono::DateTime::parse_from_rfc3339(&x).map_err(|_| AppError::BadRequest("starts_at must be RFC 3339".into()))?.with_timezone(&chrono::Utc)), _ => None };
    sqlx::query("UPDATE journeys SET name=coalesce($3,name), description=coalesce($4,description), steps=coalesce($5,steps), settings=coalesce($6,settings), audience=coalesce($7,audience), company_overrides=coalesce($8,company_overrides),
        theme=coalesce($9,theme), from_name=coalesce($10,from_name), reply_to=CASE WHEN $11::text IS NULL THEN reply_to ELSE nullif($11,'') END, brand_kit_id=coalesce($12,brand_kit_id), tags=coalesce($13,tags), starts_at=coalesce($14,starts_at), updated_at=now() WHERE id=$1 AND org_id=$2")
        .bind(id).bind(a.org_id).bind(s(&b, "name").map(|n| n.chars().take(160).collect::<String>())).bind(s(&b, "description")).bind(b.get("steps")).bind(settings).bind(audience).bind(overrides)
        .bind(s(&b, "theme")).bind(s(&b, "from_name")).bind(s(&b, "reply_to")).bind(kit_id).bind(super::crm::clean_tags(&b["tags"])).bind(starts).execute(&st.pool).await?;
    Ok(Json(load(&st.pool, a.org_id, id).await?))
}
async fn archive(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    a.require("write")?; load(&st.pool, a.org_id, id).await?;
    sqlx::query("UPDATE journeys SET status='archived', updated_at=now() WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).execute(&st.pool).await?;
    sqlx::query("UPDATE journey_participants SET state='exited', exit_reason='journey archived', finished_at=now() WHERE journey_id=$1 AND state IN ('active','waiting')").bind(id).execute(&st.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

/// Creates or refreshes the hidden campaign row behind every email step (tracking, unsubscribe).
async fn sync_email_rows(pool: &PgPool, org: Uuid, j: &Value) -> AppResult<()> {
    let jid = j["id"].as_str().and_then(|x| Uuid::parse_str(x).ok()).ok_or(AppError::NotFound)?;
    let (_, map) = compile(&j["steps"]);
    for (sid, (n, _, _, _)) in map.iter().filter(|(_, v)| v.0["type"] == "email") {
        let p = &n["props"];
        sqlx::query("INSERT INTO email_campaigns (org_id, name, subject, preheader, from_name, reply_to, brand_kit_id, theme, design, kind, status, journey_id, journey_step, track_opens, track_clicks, started_at, created_by)
            VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,'journey','sending',$10,$11,$12,$13,now(),$14)
            ON CONFLICT (journey_id, journey_step) WHERE journey_id IS NOT NULL DO UPDATE SET name=EXCLUDED.name, subject=EXCLUDED.subject, preheader=EXCLUDED.preheader, from_name=EXCLUDED.from_name, reply_to=EXCLUDED.reply_to, brand_kit_id=EXCLUDED.brand_kit_id, theme=EXCLUDED.theme, design=EXCLUDED.design, track_opens=EXCLUDED.track_opens, track_clicks=EXCLUDED.track_clicks, updated_at=now()")
            .bind(org).bind(format!("{} · {}", j["name"].as_str().unwrap_or(""), sid)).bind(p["subject"].as_str().unwrap_or("")).bind(p["preheader"].as_str().unwrap_or("")).bind(j["from_name"].as_str().unwrap_or(""))
            .bind(j["reply_to"].as_str()).bind(j["brand_kit_id"].as_str().and_then(|x| Uuid::parse_str(x).ok())).bind(p["theme"].as_str().filter(|t| er::theme_ok(t)).unwrap_or(j["theme"].as_str().unwrap_or("classic")))
            .bind(cmp::clean_design(&p["design"])?).bind(jid).bind(sid).bind(j["settings"]["track_opens"] != false).bind(j["settings"]["track_clicks"] != false)
            .bind(j["created_by"].as_str().and_then(|x| Uuid::parse_str(x).ok())).execute(pool).await?;
    }
    Ok(())
}

async fn publish(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("send")?;
    let j = load(&st.pool, a.org_id, id).await?;
    if !["draft", "paused"].contains(&j["status"].as_str().unwrap_or("")) { return Err(AppError::Conflict(format!("journey is {}", j["status"].as_str().unwrap_or("")))); }
    let emails = validate(&j["steps"]).map_err(AppError::BadRequest)?;
    if !emails.is_empty() {
        let k = cmp::kit(&st, a.org_id, j["brand_kit_id"].as_str().and_then(|x| Uuid::parse_str(x).ok())).await?;
        if k["company_address"].as_str().unwrap_or("").trim().len() < 8 { return Err(AppError::BadRequest("add your postal address to the brand kit; journey emails must include it".into())); }
    }
    let (_, map) = compile(&j["steps"]);
    for (n, _, _, _) in map.values() {
        if n["type"] == "run_workflow" { let w = parse_uuid(n["props"]["workflow_id"].as_str().unwrap_or(""))?; let ok: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM workflows WHERE id=$1 AND org_id=$2)").bind(w).bind(a.org_id).fetch_one(&st.pool).await?; if !ok { return Err(AppError::BadRequest("a run-workflow step points to a workflow that does not exist".into())); } }
        for d in er::document_ids(&n["props"]["design"]) { cmp::owned_doc(&st, a.org_id, parse_uuid(&d)?).await?; }
    }
    if j["audience"]["consent"] == "all" && j["audience"]["lawful_basis_confirmed"] != true { return Err(AppError::BadRequest("confirm you have a lawful basis to email contacts who have not opted in".into())); }
    sync_email_rows(&st.pool, a.org_id, &j).await?;
    let future = j["starts_at"].as_str().and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok()).map(|t| t.with_timezone(&chrono::Utc) > chrono::Utc::now()).unwrap_or(false);
    let was_paused = j["status"] == "paused";
    sqlx::query("UPDATE journeys SET status=$3, published_at=coalesce(published_at, now()), next_sync_at=CASE WHEN $4 THEN next_sync_at ELSE coalesce(starts_at, now()) END, updated_at=now() WHERE id=$1 AND org_id=$2")
        .bind(id).bind(a.org_id).bind(if future { "scheduled" } else { "active" }).bind(was_paused).execute(&st.pool).await?;
    crate::audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "journey.published", json!({"id": id, "email_steps": emails.len()})).await?;
    Ok(Json(load(&st.pool, a.org_id, id).await?))
}
async fn pause(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("send")?;
    let n = sqlx::query("UPDATE journeys SET status='paused', updated_at=now() WHERE id=$1 AND org_id=$2 AND status IN ('active','scheduled')").bind(id).bind(a.org_id).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::Conflict("only an active or scheduled journey can be paused".into())); }
    Ok(Json(load(&st.pool, a.org_id, id).await?))
}
async fn resume(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> { publish(State(st), a, Path(id)).await }
async fn sync_now(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("send")?;
    let j = load(&st.pool, a.org_id, id).await?;
    if j["status"] != "active" { return Err(AppError::Conflict("publish the journey first".into())); }
    let added = sync_participants(&st, &j).await?;
    Ok(Json(json!({"added": added})))
}

// ───────────────────────── participants ─────────────────────────

/// Adds contacts to a journey (no re-entry). Returns how many joined.
pub async fn enroll(st: &AppState, org: Uuid, journey: Uuid, contacts: &[Value]) -> AppResult<i64> {
    let j: Value = load(&st.pool, org, journey).await?;
    let (first, _) = compile(&j["steps"]);
    let skip: Vec<String> = j["company_overrides"].as_object().map(|m| m.iter().filter(|(_, v)| v["skip"] == true).map(|(k, _)| k.clone()).collect()).unwrap_or_default();
    let mut n = 0;
    for c in contacts {
        let company = c["company_id"].as_str().map(String::from);
        if company.as_ref().map(|x| skip.contains(x)).unwrap_or(false) { continue; }
        let email = c["email"].as_str().unwrap_or("").to_lowercase(); if !valid_email(&email) { continue; }
        let pid: Option<Uuid> = sqlx::query_scalar("INSERT INTO journey_participants (journey_id, org_id, contact_id, company_id, email, name, current_step) VALUES ($1,$2,$3,$4,$5,$6,$7) ON CONFLICT (journey_id, email) DO NOTHING RETURNING id")
            .bind(journey).bind(org).bind(c["id"].as_str().and_then(|x| Uuid::parse_str(x).ok())).bind(company.and_then(|x| Uuid::parse_str(&x).ok())).bind(&email)
            .bind(format!("{} {}", c["first_name"].as_str().unwrap_or(""), c["last_name"].as_str().unwrap_or("")).trim()).bind(&first).fetch_optional(&st.pool).await?;
        if let Some(p) = pid { n += 1; event(&st.pool, journey, Some(p), None, "entered", json!({})).await?; }
    }
    Ok(n)
}
async fn sync_participants(st: &AppState, j: &Value) -> AppResult<i64> {
    let org = j["org_id"].as_str().or(None).and_then(|x| Uuid::parse_str(x).ok());
    let jid = parse_uuid(j["id"].as_str().unwrap_or(""))?;
    let org = match org { Some(o) => o, None => sqlx::query_scalar("SELECT org_id FROM journeys WHERE id=$1").bind(jid).fetch_one(&st.pool).await? };
    let au = cmp::resolve_audience(&st.pool, org, &j["audience"]).await?;
    let mut with_company = vec![];
    for r in au.eligible { let co: Option<Uuid> = sqlx::query_scalar("SELECT company_id FROM contacts WHERE id=$1::uuid").bind(r["id"].as_str().unwrap_or("")).fetch_optional(&st.pool).await?.flatten();
        let mut r = r; r["company_id"] = json!(co); with_company.push(r); }
    let added = enroll(st, org, jid, &with_company).await?;
    let sy = &j["settings"]["sync"];
    let next: Option<chrono::DateTime<chrono::Utc>> = match sy["mode"].as_str().unwrap_or("once") {
        "once" => None,
        mode => Some(sqlx::query_scalar("SELECT wd_next_schedule(now(), $1, $2::time, $3)").bind(sy["tz"].as_str().unwrap_or("Europe/Dublin")).bind(sy["time"].as_str().unwrap_or("08:00")).bind(if mode == "weekly" { sy["weekday"].as_i64().map(|d| d as i32) } else { None }).fetch_one(&st.pool).await?),
    };
    sqlx::query("UPDATE journeys SET last_synced_at=now(), next_sync_at=$2 WHERE id=$1").bind(jid).bind(next).execute(&st.pool).await?;
    event(&st.pool, jid, None, None, "synced", json!({"added": added})).await?;
    Ok(added)
}
async fn event(pool: &PgPool, j: Uuid, p: Option<Uuid>, step: Option<&str>, kind: &str, detail: Value) -> AppResult<()> {
    sqlx::query("INSERT INTO journey_events (journey_id, participant_id, step_id, kind, detail) VALUES ($1,$2,$3,$4,$5)").bind(j).bind(p).bind(step).bind(kind).bind(detail).execute(pool).await?; Ok(())
}

async fn enroll_api(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("send")?;
    let j = load(&st.pool, a.org_id, id).await?;
    if !["active", "paused", "scheduled"].contains(&j["status"].as_str().unwrap_or("")) { return Err(AppError::Conflict("publish the journey first".into())); }
    let ids: Vec<Uuid> = cmp::str_arr(&b["contact_ids"]).iter().filter_map(|x| Uuid::parse_str(x).ok()).collect();
    if ids.is_empty() || ids.len() > 1000 { return Err(AppError::BadRequest("give 1 to 1000 contact_ids".into())); }
    let rows: Vec<Value> = sqlx::query_scalar("SELECT row_to_json(t) FROM (SELECT c.id, c.first_name, c.last_name, lower(c.email) AS email, c.company_id FROM contacts c WHERE c.org_id=$1 AND c.id = ANY($2) AND c.erased_at IS NULL
        AND NOT EXISTS (SELECT 1 FROM email_suppressions s WHERE s.org_id=c.org_id AND s.email=lower(c.email))) t").bind(a.org_id).bind(&ids).fetch_all(&st.pool).await?;
    Ok(Json(json!({"added": enroll(&st, a.org_id, id, &rows).await?})))
}

async fn participants(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("read")?; load(&st.pool, a.org_id, id).await?;
    Ok(Json(json!({"items": sqlx::query_scalar::<_, Value>(&list_sql("SELECT p.id, p.email, p.name, p.state, p.current_step, p.next_run_at, p.wait_until, p.exit_reason, p.entered_at, p.finished_at, co.name AS company FROM journey_participants p LEFT JOIN companies co ON co.id=p.company_id
        WHERE p.journey_id=$1 AND ($2::text IS NULL OR p.state=$2) ORDER BY p.entered_at DESC LIMIT 500")).bind(id).bind(q.get("state").filter(|s| !s.is_empty())).fetch_one(&st.pool).await?})))
}
async fn participant_activity(State(st): State<AppState>, a: Auth, Path((id, pid)): Path<(Uuid, Uuid)>) -> AppResult<Json<Value>> {
    a.require("read")?; load(&st.pool, a.org_id, id).await?;
    let p: Value = sqlx::query_scalar::<_, Value>(&one_sql("SELECT id, email, name, state, current_step, next_run_at, exit_reason, entered_at, finished_at FROM journey_participants WHERE id=$1 AND journey_id=$2")).bind(pid).bind(id).fetch_optional(&st.pool).await?.ok_or(AppError::NotFound)?;
    let ev: Value = sqlx::query_scalar(&list_sql("SELECT step_id, kind, detail, created_at FROM journey_events WHERE participant_id=$1 ORDER BY id")).bind(pid).fetch_one(&st.pool).await?;
    Ok(Json(json!({"participant": p, "activity": ev})))
}
async fn exit_participant(State(st): State<AppState>, a: Auth, Path((id, pid)): Path<(Uuid, Uuid)>) -> AppResult<Json<Value>> {
    a.require("send")?; load(&st.pool, a.org_id, id).await?;
    let n = sqlx::query("UPDATE journey_participants SET state='exited', exit_reason='removed by a user', finished_at=now() WHERE id=$1 AND journey_id=$2 AND state IN ('active','waiting')").bind(pid).bind(id).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::Conflict("participant is not in the journey".into())); }
    event(&st.pool, id, Some(pid), None, "exited", json!({"reason": "removed by a user", "by": a.name})).await?;
    Ok(Json(json!({"ok": true})))
}
async fn report(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?; let j = load(&st.pool, a.org_id, id).await?;
    let steps: Value = sqlx::query_scalar(&list_sql("SELECT step_id, kind, count(*) AS n FROM journey_events WHERE journey_id=$1 AND step_id IS NOT NULL GROUP BY step_id, kind ORDER BY step_id, kind")).bind(id).fetch_one(&st.pool).await?;
    let at: Value = sqlx::query_scalar(&list_sql("SELECT current_step AS step_id, count(*) AS n FROM journey_participants WHERE journey_id=$1 AND state IN ('active','waiting') GROUP BY current_step")).bind(id).fetch_one(&st.pool).await?;
    let emails: Value = sqlx::query_scalar(&list_sql("SELECT c.journey_step AS step_id, count(r.id) FILTER (WHERE r.status='sent') AS sent, count(r.id) FILTER (WHERE r.first_opened_at IS NOT NULL) AS opened, count(r.id) FILTER (WHERE r.first_clicked_at IS NOT NULL) AS clicked, count(r.id) FILTER (WHERE r.unsubscribed_at IS NOT NULL) AS unsubscribed
        FROM email_campaigns c LEFT JOIN email_campaign_recipients r ON r.campaign_id=c.id WHERE c.journey_id=$1 GROUP BY c.journey_step")).bind(id).fetch_one(&st.pool).await?;
    Ok(Json(json!({"journey": j, "steps": steps, "waiting_at": at, "emails": emails, "note": "Opens are estimates: some mail apps block tracking images and others load them automatically."})))
}

// ───────────────────────── engine ─────────────────────────

/// Scheduler hook: start scheduled journeys, sync participants, advance participants whose time has come.
pub async fn tick(st: &AppState) -> AppResult<usize> {
    sqlx::query("UPDATE journeys SET status='active' WHERE status='scheduled' AND starts_at <= now()").execute(&st.pool).await?;
    let due: Vec<Value> = sqlx::query_scalar(&format!("SELECT row_to_json(t) FROM (SELECT {COLS}, j.org_id FROM journeys j WHERE j.status='active' AND j.next_sync_at <= now() LIMIT 20) t")).fetch_all(&st.pool).await?;
    for j in &due { if let Err(e) = sync_participants(st, j).await { tracing::error!(error=%e, journey=%j["id"], "journey sync failed"); } }
    // claim due participants (SKIP LOCKED: safe with several workers)
    let claimed: Vec<(Uuid, Uuid)> = sqlx::query_as("UPDATE journey_participants p SET next_run_at = now() + interval '5 minutes' WHERE p.id IN (
        SELECT p2.id FROM journey_participants p2 JOIN journeys j ON j.id=p2.journey_id AND j.status='active' WHERE p2.state IN ('active','waiting') AND p2.next_run_at <= now() ORDER BY p2.next_run_at LIMIT 200 FOR UPDATE OF p2 SKIP LOCKED) RETURNING p.id, p.journey_id").fetch_all(&st.pool).await?;
    let mut cache: HashMap<Uuid, Value> = HashMap::new();
    for (pid, jid) in &claimed {
        if !cache.contains_key(jid) { let j: Value = sqlx::query_scalar(&format!("SELECT row_to_json(t) FROM (SELECT {COLS}, j.org_id FROM journeys j WHERE j.id=$1) t")).bind(jid).fetch_one(&st.pool).await?; cache.insert(*jid, j); }
        if let Err(e) = advance(st, &cache[jid], *pid).await {
            tracing::error!(error=%e, participant=%pid, "journey step failed");
            sqlx::query("UPDATE journey_participants SET next_run_at = now() + interval '10 minutes' WHERE id=$1").bind(pid).execute(&st.pool).await?;
            event(&st.pool, *jid, Some(*pid), None, "error", json!({"error": e.to_string()})).await?;
        }
    }
    Ok(claimed.len())
}

async fn finish(st: &AppState, j: &Value, pid: Uuid, state: &str, reason: Option<&str>) -> AppResult<()> {
    let jid = parse_uuid(j["id"].as_str().unwrap_or(""))?; let org = parse_uuid(j["org_id"].as_str().unwrap_or(""))?;
    sqlx::query("UPDATE journey_participants SET state=$2, exit_reason=$3, current_step=NULL, wait_until=NULL, finished_at=now() WHERE id=$1").bind(pid).bind(state).bind(reason).execute(&st.pool).await?;
    event(&st.pool, jid, Some(pid), None, if state == "completed" { "completed" } else { "exited" }, json!({"reason": reason})).await?;
    if state == "completed" {
        let (email, contact): (String, Option<Uuid>) = sqlx::query_as("SELECT email, contact_id FROM journey_participants WHERE id=$1").bind(pid).fetch_one(&st.pool).await?;
        crate::worker::emit(&st.pool, org, "journey.completed", json!({"journey_id": jid, "journey": j["name"], "email": email, "contact_id": contact, "event_id": format!("journey.completed:{pid}")})).await?;
    }
    Ok(())
}

/// Runs one participant forward until it must wait, sends, or finishes.
async fn advance(st: &AppState, j: &Value, pid: Uuid) -> AppResult<()> {
    let jid = parse_uuid(j["id"].as_str().unwrap_or(""))?; let org = parse_uuid(j["org_id"].as_str().unwrap_or(""))?;
    let p: Value = sqlx::query_scalar("SELECT row_to_json(t) FROM (SELECT p.*, c.first_name, c.last_name, c.title, c.tags, c.marketing_consent, c.erased_at, co.name AS company_name FROM journey_participants p LEFT JOIN contacts c ON c.id=p.contact_id LEFT JOIN companies co ON co.id=p.company_id WHERE p.id=$1) t").bind(pid).fetch_one(&st.pool).await?;
    let email = p["email"].as_str().unwrap_or("").to_string();
    // exit rules
    let suppressed: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM email_suppressions WHERE org_id=$1 AND email=$2)").bind(org).bind(&email).fetch_one(&st.pool).await?;
    if suppressed { return finish(st, j, pid, "exited", Some("unsubscribed")).await; }
    if !p["erased_at"].is_null() { return finish(st, j, pid, "exited", Some("contact erased")).await; }
    let exit = &j["settings"]["exit"];
    let tags: Vec<String> = cmp::str_arr(&p["tags"]);
    if let Some(t) = cmp::str_arr(&exit["on_tags_any"]).into_iter().find(|t| tags.contains(t)) { return finish(st, j, pid, "exited", Some(&format!("tagged '{t}'"))).await; }
    if exit["on_document_completed"] == true {
        let signed: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM recipients r JOIN documents d ON d.id=r.document_id WHERE d.org_id=$1 AND lower(r.email)=$2 AND r.signed_at > $3::timestamptz)").bind(org).bind(&email).bind(p["entered_at"].as_str().unwrap_or("")).fetch_one(&st.pool).await?;
        if signed { return finish(st, j, pid, "exited", Some("signed a document")).await; }
    }
    let (_, map) = compile(&j["steps"]);
    let overrides = p["company_id"].as_str().map(|c| j["company_overrides"][c].clone()).unwrap_or(Value::Null);
    let mut current = p["current_step"].as_str().map(String::from);
    let mut wait_until = p["wait_until"].as_str().and_then(|t| chrono::DateTime::parse_from_rfc3339(t).ok()).map(|t| t.with_timezone(&chrono::Utc));
    let set = |cur: Option<String>, next_run: chrono::DateTime<chrono::Utc>, wait: Option<chrono::DateTime<chrono::Utc>>, state: &'static str| {
        let pool = st.pool.clone();
        async move { sqlx::query("UPDATE journey_participants SET current_step=$2, next_run_at=$3, wait_until=$4, state=$5 WHERE id=$1").bind(pid).bind(cur).bind(next_run).bind(wait).bind(state).execute(&pool).await.map(|_| ()) }
    };
    let now = chrono::Utc::now();
    for _ in 0..25 {
        let Some(sid) = current.clone() else { return finish(st, j, pid, "completed", None).await };
        let Some((node, next, yes, no)) = map.get(&sid).cloned() else { return finish(st, j, pid, "exited", Some("its step was removed from the journey")).await };
        let props = &node["props"];
        match node["type"].as_str().unwrap_or("") {
            "email" => {
                let win = if overrides["send_window"].is_object() { &overrides["send_window"] } else { &j["settings"]["send_window"] };
                if win["enabled"] == true {
                    let days: Vec<i32> = win["days"].as_array().map(|a| a.iter().filter_map(|d| d.as_i64().map(|x| x as i32)).collect()).unwrap_or_default();
                    let open: Option<chrono::DateTime<chrono::Utc>> = sqlx::query_scalar("SELECT wd_next_window(now(), $1, $2, $3::time, $4::time)").bind(win["tz"].as_str().unwrap_or("Europe/Dublin")).bind(&days).bind(win["start"].as_str().unwrap_or("09:00")).bind(win["end"].as_str().unwrap_or("17:00")).fetch_one(&st.pool).await?;
                    if let Some(o) = open { if o > now + chrono::Duration::seconds(5) {
                        set(current.clone(), o, None, "waiting").await?; return event(&st.pool, jid, Some(pid), Some(&sid), "deferred", json!({"until": o, "why": "outside the send window"})).await;
                    } }
                }
                let per_hour = j["settings"]["throttle_per_hour"].as_i64().unwrap_or(0);
                if per_hour > 0 {
                    let sent: i64 = sqlx::query_scalar("SELECT count(*) FROM journey_events WHERE journey_id=$1 AND kind='email_sent' AND created_at > now() - interval '1 hour'").bind(jid).fetch_one(&st.pool).await?;
                    if sent >= per_hour { set(current.clone(), now + chrono::Duration::minutes(10), None, "waiting").await?; return event(&st.pool, jid, Some(pid), Some(&sid), "deferred", json!({"why": "hourly limit reached"})).await; }
                }
                send_email(st, j, &p, &sid, props, &overrides).await?;
                current = next;
            }
            "wait" => {
                match wait_until {
                    None => { let until = now + chrono::Duration::seconds(dur_secs(props)); set(current.clone(), until, Some(until), "waiting").await?; return event(&st.pool, jid, Some(pid), Some(&sid), "waiting", json!({"until": until})).await; }
                    Some(u) if u > now => { return set(current.clone(), u, Some(u), "waiting").await.map_err(Into::into); }
                    Some(_) => { wait_until = None; current = next; }
                }
            }
            "condition_wait" => {
                let deadline = match wait_until { Some(u) => u, None => { let u = now + chrono::Duration::seconds(dur_secs(&props["within"])); event(&st.pool, jid, Some(pid), Some(&sid), "watching", json!({"outcome": props["outcome"], "until": u})).await?; u } };
                let cid: Option<Uuid> = sqlx::query_scalar("SELECT id FROM email_campaigns WHERE journey_id=$1 AND journey_step=$2").bind(jid).bind(props["email_step"].as_str().unwrap_or("")).fetch_optional(&st.pool).await?;
                let met: bool = match (cid, props["outcome"].as_str().unwrap_or("")) {
                    (None, _) => false,
                    (Some(c), "opened") => sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM email_campaign_recipients WHERE campaign_id=$1 AND email=$2 AND first_opened_at IS NOT NULL)").bind(c).bind(&email).fetch_one(&st.pool).await?,
                    (Some(c), "clicked") => sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM email_campaign_recipients WHERE campaign_id=$1 AND email=$2 AND first_clicked_at IS NOT NULL)").bind(c).bind(&email).fetch_one(&st.pool).await?,
                    (Some(c), _) => sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM email_campaign_events e JOIN email_campaign_recipients r ON r.id=e.recipient_id WHERE e.campaign_id=$1 AND r.email=$2 AND e.kind='click' AND e.url=$3)").bind(c).bind(&email).bind(props["url"].as_str().unwrap_or("")).fetch_one(&st.pool).await?,
                };
                if met { wait_until = None; event(&st.pool, jid, Some(pid), Some(&sid), "branch_yes", json!({"outcome": props["outcome"]})).await?; current = yes; }
                else if now >= deadline { wait_until = None; event(&st.pool, jid, Some(pid), Some(&sid), "branch_no", json!({"outcome": props["outcome"], "timed_out": true})).await?; current = no; }
                else { let recheck = (now + chrono::Duration::minutes(1)).min(deadline); return set(current.clone(), recheck, Some(deadline), "waiting").await.map_err(Into::into); }
            }
            "evaluate" => {
                let v = props["value"].as_str().unwrap_or("").trim().to_lowercase();
                let r = match props["field"].as_str().unwrap_or("") {
                    "tag" => tags.contains(&v),
                    "company" => p["company_name"].as_str().unwrap_or("").to_lowercase().contains(&v) || p["company_id"].as_str() == Some(v.as_str()),
                    "title" => p["title"].as_str().unwrap_or("").to_lowercase().contains(&v),
                    "domain" => email.split('@').nth(1).map(|d| d == v.trim_start_matches('@')).unwrap_or(false),
                    "consent" => p["marketing_consent"] == true,
                    _ => false,
                };
                let r = if props["negate"] == true { !r } else { r };
                event(&st.pool, jid, Some(pid), Some(&sid), if r { "branch_yes" } else { "branch_no" }, json!({"field": props["field"], "value": v})).await?;
                current = if r { yes } else { no };
            }
            "update_contact" => {
                if let Some(c) = p["contact_id"].as_str().and_then(|x| Uuid::parse_str(x).ok()) {
                    let add = super::crm::clean_tags(&props["add_tags"]).unwrap_or_default(); let rem = super::crm::clean_tags(&props["remove_tags"]).unwrap_or_default();
                    sqlx::query("UPDATE contacts SET tags = ARRAY(SELECT DISTINCT t FROM unnest(tags || $3::text[]) t WHERE NOT (t = ANY($4::text[])) ORDER BY t), updated_at=now() WHERE id=$1 AND org_id=$2").bind(c).bind(org).bind(&add).bind(&rem).execute(&st.pool).await?;
                    for t in &add { crate::worker::emit(&st.pool, org, "contact.tagged", json!({"contact_id": c, "email": email, "tag": t, "company_id": p["company_id"], "event_id": format!("tag:{c}:{t}:{pid}")})).await?; }
                    event(&st.pool, jid, Some(pid), Some(&sid), "contact_updated", json!({"added": add, "removed": rem})).await?;
                }
                current = next;
            }
            "notify" | "task" => {
                let vars = participant_vars(st, org, j, &p).await?;
                let text = er::merge(props[if node["type"] == "notify" { "message" } else { "title" }].as_str().unwrap_or(""), &vars);
                if node["type"] == "notify" {
                    let owner = j["created_by"].as_str().and_then(|x| Uuid::parse_str(x).ok());
                    notify(&st.pool, org, owner, &format!("Journey: {}", j["name"].as_str().unwrap_or("")), &text, Some(&format!("/journeys/{jid}"))).await?;
                } else {
                    sqlx::query("INSERT INTO tasks (org_id, title, related_type, related_id) VALUES ($1,$2,'contact',$3)").bind(org).bind(text.chars().take(300).collect::<String>()).bind(p["contact_id"].as_str().and_then(|x| Uuid::parse_str(x).ok())).execute(&st.pool).await?;
                }
                event(&st.pool, jid, Some(pid), Some(&sid), node["type"].as_str().unwrap_or(""), json!({"text": text})).await?;
                current = next;
            }
            "run_workflow" => {
                let w = parse_uuid(props["workflow_id"].as_str().unwrap_or(""))?;
                let key = format!("journey:{pid}:{sid}");
                crate::worker::enqueue(&st.pool, Some(org), "run_workflow", json!({"workflow_id": w, "trigger": "journey.step", "payload": {"journey_id": jid, "contact_id": p["contact_id"], "company_id": p["company_id"], "email": email, "name": p["name"]}, "idempotency_key": key, "test_mode": false}), 0, Some(format!("wf:{w}:{key}"))).await?;
                event(&st.pool, jid, Some(pid), Some(&sid), "workflow_started", json!({"workflow_id": w})).await?;
                current = next;
            }
            _ => { current = None; } // end
        }
        set(current.clone(), now, None, "active").await?;
    }
    Ok(())
}

async fn participant_vars(st: &AppState, org: Uuid, j: &Value, p: &Value) -> AppResult<serde_json::Map<String, Value>> {
    let on = cmp::org_name(&st.pool, org).await?;
    let sender = j["from_name"].as_str().filter(|s| !s.is_empty()).unwrap_or(&on).to_string();
    Ok(cmp::contact_vars(&on, &sender, &json!({"first_name": p["first_name"], "last_name": p["last_name"], "email": p["email"], "title": p["title"], "company_name": p["company_name"]})))
}

async fn send_email(st: &AppState, j: &Value, p: &Value, sid: &str, props: &Value, overrides: &Value) -> AppResult<()> {
    let jid = parse_uuid(j["id"].as_str().unwrap_or(""))?; let org = parse_uuid(j["org_id"].as_str().unwrap_or(""))?; let pid = parse_uuid(p["id"].as_str().unwrap_or(""))?;
    let email = p["email"].as_str().unwrap_or("").to_string();
    let cid: Uuid = sqlx::query_scalar("SELECT id FROM email_campaigns WHERE journey_id=$1 AND journey_step=$2").bind(jid).bind(sid).fetch_optional(&st.pool).await?.ok_or(AppError::BadRequest("journey email not published".into()))?;
    let token = random_token(32);
    let rid: Option<Uuid> = sqlx::query_scalar("INSERT INTO email_campaign_recipients (campaign_id, org_id, contact_id, email, name, vars, token_hash, status) VALUES ($1,$2,$3,$4,$5,'{}',$6,'pending') ON CONFLICT (campaign_id, email) DO NOTHING RETURNING id")
        .bind(cid).bind(org).bind(p["contact_id"].as_str().and_then(|x| Uuid::parse_str(x).ok())).bind(&email).bind(p["name"].as_str().unwrap_or("")).bind(cmp::tok_hash(&token)).fetch_optional(&st.pool).await?;
    let Some(rid) = rid else { return event(&st.pool, jid, Some(pid), Some(sid), "email_skipped", json!({"why": "already sent"})).await };
    let k = cmp::kit(st, org, j["brand_kit_id"].as_str().and_then(|x| Uuid::parse_str(x).ok())).await?;
    let on = cmp::org_name(&st.pool, org).await?; let brand = Brand::from_row(&on, &k);
    let mut vars = participant_vars(st, org, j, p).await?;
    let from_name = overrides["from_name"].as_str().map(String::from).unwrap_or_else(|| vars["sender_name"].as_str().unwrap_or("").to_string());
    vars.insert("sender_name".into(), json!(from_name));
    let design = &props["design"];
    let titles = cmp::doc_titles(st, org, design).await?;
    let b = cmp::base(st);
    let (track_clicks, track_opens) = (j["settings"]["track_clicks"] != false, j["settings"]["track_opens"] != false);
    let unsub = format!("{b}/api/v1/public/unsubscribe/{token}");
    let theme = props["theme"].as_str().filter(|t| er::theme_ok(t)).unwrap_or(j["theme"].as_str().unwrap_or("classic")).to_string();
    let (html, text) = {
        let link = |u: &str| if track_clicks { format!("{b}/api/v1/public/t/c/{token}?u={}&s={}", urlencoding::encode(u), cmp::click_sig(st, &token, u)) } else { u.to_string() };
        let docf = |d: &str| titles.get(d).map(|t| (format!("{b}/api/v1/public/campaign-doc/{token}/{d}"), t.clone()));
        let ctx = er::Ctx { vars: &vars, link: &link, document: &docf, unsubscribe_url: Some(unsub.clone()), open_pixel: track_opens.then(|| format!("{b}/api/v1/public/t/o/{token}.gif")) };
        er::render(&theme, &brand, design, props["subject"].as_str().unwrap_or(""), props["preheader"].as_str().unwrap_or(""), &ctx)
    };
    let subject = er::merge(props["subject"].as_str().unwrap_or(""), &vars);
    let mut cc = cmp::clean_emails(&props["cc"], "Cc")?.unwrap_or_default(); for e in cmp::str_arr(&overrides["cc"]) { if !cc.contains(&e) { cc.push(e); } }
    let bcc = cmp::clean_emails(&props["bcc"], "Bcc")?.unwrap_or_default();
    let headers = json!([{"name": "List-Unsubscribe", "value": format!("<{unsub}>")}, {"name": "List-Unsubscribe-Post", "value": "List-Unsubscribe=One-Click"}, {"name": "X-Wigmore-Journey", "value": jid.to_string()}]);
    let oid = crate::mailer::queue_campaign(&st.pool, org, &crate::mailer::CampaignEmail { to: &email, subject: &subject, text: &text, html: &html, from_name: &from_name, reply_to: j["reply_to"].as_str(), headers: &headers, attachments: &json!([]), recipient_id: rid, to_extra: &[], cc: &cc, bcc: &bcc }).await?;
    sqlx::query("UPDATE email_campaign_recipients SET status='queued', outbox_id=$2, queued_at=now() WHERE id=$1").bind(rid).bind(oid).execute(&st.pool).await?;
    event(&st.pool, jid, Some(pid), Some(sid), "email_sent", json!({"subject": subject, "cc": cc})).await
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn library_journeys_validate_and_compile() {
        for (slug, _, _, steps, settings) in library() {
            validate(&steps).unwrap_or_else(|e| panic!("{slug}: {e}"));
            clean_settings(&settings).unwrap();
            let (first, map) = compile(&steps);
            assert!(first.is_some(), "{slug}");
            for (id, (_, next, yes, no)) in &map { for t in [next, yes, no].into_iter().flatten() { assert!(map.contains_key(t), "{slug}: {id} → {t}"); } }
        }
    }
    #[test] fn branches_rejoin_after_the_branching_step() {
        let steps = json!([{"id": "a", "type": "evaluate", "props": {"field": "tag", "value": "vip"}, "yes": [{"id": "y", "type": "notify", "props": {"message": "x"}}], "no": []}, {"id": "b", "type": "end"}]);
        validate(&steps).unwrap(); let (first, m) = compile(&steps);
        assert_eq!(first.as_deref(), Some("a")); assert_eq!(m["a"].2.as_deref(), Some("y")); assert_eq!(m["a"].3.as_deref(), Some("b")); assert_eq!(m["y"].1.as_deref(), Some("b")); assert_eq!(m["b"].1, None);
    }
    #[test] fn rejects_bad_trees() {
        for (bad, why) in [(json!([]), "at least one"), (json!([{"id": "a", "type": "boom"}]), "unknown step"), (json!([{"id": "a", "type": "wait", "props": {"amount": 0}}]), "between"),
            (json!([{"id": "c", "type": "condition_wait", "props": {"email_step": "e", "outcome": "opened", "within": {"amount": 1, "unit": "days"}}}]), "comes before"),
            (json!([{"id": "a", "type": "wait", "props": {"amount": 1}}, {"id": "a", "type": "end"}]), "duplicate"), (json!([{"id": "a", "type": "wait", "props": {"amount": 1}, "yes": []}]), "cannot have branches")] {
            let e = validate(&bad).unwrap_err(); assert!(e.contains(why), "{e}");
        }
        assert!(clean_settings(&json!({"send_window": {"start": "18:00", "end": "09:00"}})).is_err());
    }
}
