//! Background processing: a Postgres-backed job queue (`FOR UPDATE SKIP LOCKED`), so the
//! platform needs no paid queue. Redis can be plugged in behind the same `enqueue` API.
//!
//! Jobs are retried with exponential backoff (max_attempts), deduplicated with
//! `dedupe_key`, and workflow runs are idempotent per (workflow, idempotency_key).
use crate::{error::{AppError, AppResult}, routes, security, AppState};
use serde_json::{json, Value};
use sqlx::PgPool;
use std::time::Duration;
use uuid::Uuid;

pub async fn enqueue(pool: &PgPool, org: Option<Uuid>, kind: &str, payload: Value, delay_secs: i64, dedupe: Option<String>) -> AppResult<()> {
    sqlx::query("INSERT INTO jobs (org_id, kind, payload, run_at, dedupe_key) VALUES ($1,$2,$3, now() + make_interval(secs => $4::double precision), $5) ON CONFLICT (dedupe_key) DO NOTHING")
        .bind(org).bind(kind).bind(payload).bind(delay_secs as f64).bind(dedupe).execute(pool).await?;
    Ok(())
}

/// The customer company an event is about: payload.company_id, the contact's, or the document's.
pub async fn company_of(pool: &PgPool, org: Uuid, p: &Value) -> AppResult<Option<Uuid>> {
    let id = |k: &str| p.get(k).and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok());
    if let Some(c) = id("company_id") { return Ok(Some(c)); }
    if let Some(c) = id("contact_id") { return Ok(sqlx::query_scalar("SELECT company_id FROM contacts WHERE id=$1 AND org_id=$2").bind(c).bind(org).fetch_optional(pool).await?.flatten()); }
    Ok(None)
}

/// Emit a domain event: enqueues one run per active workflow listening for `trigger`.
pub async fn emit(pool: &PgPool, org: Uuid, trigger: &str, payload: Value) -> AppResult<()> {
    // company scope: a workflow limited to some companies runs only for events about them
    let company = company_of(pool, org, &payload).await?;
    let wfs: Vec<(Uuid, i32)> = sqlx::query_as("SELECT id, version FROM workflows WHERE org_id=$1 AND trigger=$2 AND active AND (cardinality(scope_company_ids)=0 OR $3 = ANY(scope_company_ids))").bind(org).bind(trigger).bind(company).fetch_all(pool).await?;
    let event_key = payload.get("event_id").and_then(|e| e.as_str()).map(String::from)
        .unwrap_or_else(|| security::sha256_hex(format!("{trigger}|{}|{}", crate::audit::canonical_json(&payload), chrono::Utc::now().timestamp_millis()).as_bytes()));
    for (wf, _v) in wfs {
        enqueue(pool, Some(org), "run_workflow", json!({"workflow_id": wf, "trigger": trigger, "payload": payload, "idempotency_key": event_key, "test_mode": false}), 0, Some(format!("wf:{wf}:{event_key}"))).await?;
    }
    // outbound webhooks subscribed to this event
    let hooks: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM webhook_endpoints WHERE org_id=$1 AND active AND ($2 = ANY(events) OR '*' = ANY(events))").bind(org).bind(trigger).fetch_all(pool).await?;
    for h in hooks { enqueue(pool, Some(org), "deliver_webhook", json!({"endpoint_id": h, "event": trigger, "data": payload, "event_id": event_key}), 0, Some(format!("wh:{h}:{event_key}"))).await?; }
    Ok(())
}

pub fn spawn(st: AppState) {
    tokio::spawn(async move {
        let mut tick = 0u64;
        loop {
            match run_once(&st).await { Ok(true) => continue, Ok(false) => {}, Err(e) => tracing::error!(error=%e, "worker error") }
            tick += 1;
            if tick % 15 == 1 { let _ = sqlx::query("INSERT INTO service_heartbeats (name, beat_at, info) VALUES ('worker', now(), $1) ON CONFLICT (name) DO UPDATE SET beat_at=now(), info=EXCLUDED.info").bind(json!({"pid": std::process::id(), "version": env!("CARGO_PKG_VERSION")})).execute(&st.pool).await; }
            if tick % 30 == 1 { if let Err(e) = scheduled(&st).await { tracing::error!(error=%e, "scheduler error"); } }
            if tick % 3600 == 1 { if let Err(e) = crate::billing::sweep(&st.pool).await { tracing::error!(error=%e, "billing sweep error"); } }
            tokio::time::sleep(Duration::from_millis(1000)).await;
        }
    });
}

/// Processes one job. Returns Ok(true) if a job was processed.
pub async fn run_once(st: &AppState) -> anyhow::Result<bool> {
    let job: Option<(i64, Option<Uuid>, String, Value, i32, i32)> = sqlx::query_as(
        "UPDATE jobs SET status='running', attempts=attempts+1 WHERE id = (SELECT id FROM jobs WHERE status='queued' AND run_at <= now() ORDER BY run_at, id FOR UPDATE SKIP LOCKED LIMIT 1)
         RETURNING id, org_id, kind, payload, attempts, max_attempts").fetch_optional(&st.pool).await?;
    let Some((id, org, kind, payload, attempts, max)) = job else { return Ok(false) };
    let res = match kind.as_str() {
        "run_workflow" => run_workflow(st, org.unwrap(), &payload).await,
        "deliver_webhook" => deliver_webhook(st, org.unwrap(), &payload).await,
        "send_email" => { let e = payload["email_id"].as_str().and_then(|x| Uuid::parse_str(x).ok()).ok_or(AppError::BadRequest("email_id".into()))?; crate::mailer::deliver(st, e).await }
        "finalize_document" => { let d = payload["document_id"].as_str().and_then(|x| Uuid::parse_str(x).ok()).ok_or(AppError::BadRequest("document_id".into()))?; routes::signing::finalize(st, org.unwrap(), d).await }
        "campaign_send" => routes::campaigns::run_send_job(st, org.unwrap(), &payload).await,
        "connector_sync" => routes::integrations::run_sync_job(st, org.unwrap(), &payload).await,
        other => Err(AppError::BadRequest(format!("unknown job kind {other}"))),
    };
    match res {
        Ok(()) => { sqlx::query("UPDATE jobs SET status='done' WHERE id=$1").bind(id).execute(&st.pool).await?; }
        Err(e) => {
            let msg = e.to_string();
            if attempts >= max { sqlx::query("UPDATE jobs SET status='failed', last_error=$2 WHERE id=$1").bind(id).bind(&msg).execute(&st.pool).await?; }
            else { let backoff = 2f64.powi(attempts) * 5.0; sqlx::query("UPDATE jobs SET status='queued', last_error=$2, run_at=now() + make_interval(secs => $3) WHERE id=$1").bind(id).bind(&msg).bind(backoff).execute(&st.pool).await?; }
        }
    }
    Ok(true)
}

/// Drains all due jobs (used by tests and the CLI).
pub async fn drain(st: &AppState) -> anyhow::Result<usize> { let mut n = 0; while run_once(st).await? { n += 1; if n > 10_000 { break; } } Ok(n) }

/// Periodic housekeeping: reminders, expiry, contract status, scheduled workflow triggers.
pub async fn scheduled(st: &AppState) -> anyhow::Result<()> {
    // Scheduled email campaigns whose time has come
    routes::campaigns::start_due(&st.pool).await?;
    // Journeys: start scheduled ones, sync participants, advance participants whose time has come
    routes::journeys::tick(st).await?;
    // Expire documents past their expiry date
    let expired: Vec<(Uuid, Uuid)> = sqlx::query_as("SELECT id, org_id FROM documents WHERE status IN ('sent','viewed','partially_signed') AND expires_at < now()").fetch_all(&st.pool).await?;
    for (d, o) in expired { let _ = routes::documents::set_status(st, o, d, "expired", "system", json!({"reason":"expiry date reached"})).await; sqlx::query("UPDATE recipients SET token_hash=NULL WHERE document_id=$1").bind(d).execute(&st.pool).await?; }
    // Contract statuses + expiring triggers
    let expiring: Vec<(Uuid, Uuid, String)> = sqlx::query_as("UPDATE contracts SET status='expiring' WHERE status='active' AND expiration_date <= current_date + 60 AND expiration_date >= current_date RETURNING id, org_id, title").fetch_all(&st.pool).await?;
    for (c, o, t) in expiring { let _ = emit(&st.pool, o, "contract.expiring", json!({"contract_id": c, "title": t, "event_id": format!("expiring:{c}")})).await; }
    let lapsed: Vec<(Uuid, Uuid, bool)> = sqlx::query_as("SELECT id, org_id, auto_renew FROM contracts WHERE status IN ('active','expiring') AND expiration_date < current_date").fetch_all(&st.pool).await?;
    for (c, o, auto) in lapsed {
        if auto { let _ = routes::contracts::create_renewal(st, o, c, "system:auto-renew").await; }
        else { sqlx::query("UPDATE contracts SET status='expired' WHERE id=$1").bind(c).execute(&st.pool).await?; }
    }
    // Due reminders → notifications + email to owner
    let due: Vec<(Uuid, Uuid, String, Uuid)> = sqlx::query_as("UPDATE reminders SET sent_at=now() WHERE sent_at IS NULL AND remind_at <= now() RETURNING id, org_id, message, subject_id").fetch_all(&st.pool).await?;
    for (_r, o, msg, subj) in due {
        let owner: Option<(Uuid, String)> = sqlx::query_as("SELECT u.id, u.email FROM contracts c JOIN users u ON u.id=c.owner_id WHERE c.id=$1 UNION ALL SELECT u.id, u.email FROM obligations ob JOIN users u ON u.id=ob.owner_id WHERE ob.id=$1 LIMIT 1").bind(subj).fetch_optional(&st.pool).await?;
        let _ = routes::notify(&st.pool, o, owner.as_ref().map(|x| x.0), "Reminder", &msg, Some(&format!("/contracts/{subj}"))).await;
        if let Some((_, e)) = owner { let _ = routes::email(&st.pool, Some(o), &e, "Wigmore Doc reminder", &msg).await; }
    }
    sqlx::query("UPDATE obligations SET status='overdue' WHERE status='open' AND due_date < current_date").execute(&st.pool).await?;
    // Automatic signature reminders
    let orgs: Vec<Uuid> = sqlx::query_scalar("SELECT DISTINCT org_id FROM recipients WHERE status IN ('sent','viewed') AND token_hash IS NOT NULL").fetch_all(&st.pool).await?;
    for o in orgs { let _ = routes::signing::send_reminders(st, o, None, false).await; }
    let _ = routes::signing_ext::payment_reminders(st, None, None, false).await;
    // Scheduled workflows: definition.schedule_minutes
    let wfs: Vec<(Uuid, Uuid, i64)> = sqlx::query_as("SELECT id, org_id, (definition->>'schedule_minutes')::bigint FROM workflows WHERE active AND trigger='schedule' AND definition ? 'schedule_minutes'").fetch_all(&st.pool).await?;
    for (w, o, mins) in wfs {
        let slot = chrono::Utc::now().timestamp() / (mins.max(5) * 60);
        enqueue(&st.pool, Some(o), "run_workflow", json!({"workflow_id": w, "trigger": "schedule", "payload": {"slot": slot}, "idempotency_key": format!("sched:{slot}"), "test_mode": false}), 0, Some(format!("wf:{w}:sched:{slot}"))).await?;
    }
    Ok(())
}

fn template_str(s: &str, ctx: &Value) -> String {
    let re = regex::Regex::new(r"\{\{\s*([a-zA-Z0-9_.]+)\s*\}\}").unwrap();
    re.replace_all(s, |c: &regex::Captures| {
        let path = c[1].replace('.', "/");
        match ctx.pointer(&format!("/{path}")) { Some(Value::String(s)) => s.clone(), Some(Value::Null) | None => String::new(), Some(v) => v.to_string() }
    }).to_string()
}

pub fn eval_condition(cfg: &Value, ctx: &Value) -> bool {
    let field = cfg.get("field").and_then(|f| f.as_str()).unwrap_or("");
    let actual = ctx.pointer(&format!("/{}", field.replace('.', "/"))).cloned().unwrap_or(Value::Null);
    let expected = cfg.get("value").cloned().unwrap_or(Value::Null);
    let as_num = |v: &Value| v.as_f64().or_else(|| v.as_str().and_then(|s| s.parse::<f64>().ok()));
    match cfg.get("op").and_then(|o| o.as_str()).unwrap_or("equals") {
        "equals" => actual == expected || (actual.as_str().is_some() && actual.as_str() == expected.as_str()) || (as_num(&actual).is_some() && as_num(&actual) == as_num(&expected)),
        "not_equals" => actual != expected,
        "contains" => actual.as_str().zip(expected.as_str()).map(|(a, e)| a.to_lowercase().contains(&e.to_lowercase())).unwrap_or(false),
        "gt" => as_num(&actual).zip(as_num(&expected)).map(|(a, e)| a > e).unwrap_or(false),
        "lt" => as_num(&actual).zip(as_num(&expected)).map(|(a, e)| a < e).unwrap_or(false),
        "exists" => !actual.is_null() && actual != json!(""),
        _ => false,
    }
}

/// Executes (or resumes) a workflow run. Steps form a graph: {id, type, config, next, on_true, on_false}.
pub async fn run_workflow(st: &AppState, org: Uuid, p: &Value) -> AppResult<()> {
    let wf_id: Uuid = p["workflow_id"].as_str().and_then(|s| Uuid::parse_str(s).ok()).ok_or(AppError::BadRequest("workflow_id".into()))?;
    let key = p["idempotency_key"].as_str().unwrap_or("").to_string();
    let test_mode = p["test_mode"].as_bool().unwrap_or(false);
    let wf: Option<(Value, i32, String, Value, Value)> = sqlx::query_as("SELECT definition, version, name, params, company_params FROM workflows WHERE id=$1 AND org_id=$2").bind(wf_id).bind(org).fetch_optional(&st.pool).await?;
    let Some((def, version, _name, params, company_params)) = wf else { return Ok(()) };
    let company = company_of(&st.pool, org, &p["payload"]).await.ok().flatten();
    let mut params = params; if let (Some(c), Some(m)) = (company, params.as_object_mut()) { if let Some(o) = company_params[c.to_string()].as_object() { for (k, v) in o { m.insert(k.clone(), v.clone()); } } }
    // Idempotency: one run per (workflow, key). Resumption after a delay carries run_id.
    let run_id: Uuid = match p.get("run_id").and_then(|r| r.as_str()).and_then(|r| Uuid::parse_str(r).ok()) {
        Some(r) => r,
        None => {
            let inserted: Option<Uuid> = sqlx::query_scalar("INSERT INTO workflow_runs (org_id, workflow_id, workflow_version, idempotency_key, test_mode, input) VALUES ($1,$2,$3,$4,$5,$6) ON CONFLICT (workflow_id, idempotency_key) DO NOTHING RETURNING id")
                .bind(org).bind(wf_id).bind(version).bind(&key).bind(test_mode).bind(&p["payload"]).fetch_optional(&st.pool).await?;
            match inserted { Some(r) => r, None => {
                // Existing run: resume only if it previously failed (retry), never re-run a success.
                let (rid, status): (Uuid, String) = sqlx::query_as("SELECT id, status FROM workflow_runs WHERE workflow_id=$1 AND idempotency_key=$2").bind(wf_id).bind(&key).fetch_one(&st.pool).await?;
                if status != "running" && status != "failed" { return Ok(()); }
                rid
            } }
        }
    };
    let n = sqlx::query("UPDATE workflow_runs SET attempts=attempts+1, status='running' WHERE id=$1 AND status<>'cancelled'").bind(run_id).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Ok(()); } // cancelled while waiting for a delay
    let steps = def.get("steps").and_then(|s| s.as_array()).cloned().unwrap_or_default();
    let find = |id: &str| steps.iter().find(|s| s["id"].as_str() == Some(id)).cloned();
    let mut ctx = json!({"trigger": p["trigger"], "payload": p["payload"], "steps": {}, "params": params, "company_id": company});
    // restore completed step outputs (for resume after delay / retry)
    let prior: Value = sqlx::query_scalar("SELECT log FROM workflow_runs WHERE id=$1").bind(run_id).fetch_one(&st.pool).await?;
    let done: std::collections::HashSet<String> = prior.as_array().map(|a| a.iter().filter(|l| l["status"] == "ok" || l["status"] == "simulated").filter_map(|l| l["step"].as_str().map(String::from)).collect()).unwrap_or_default();
    for l in prior.as_array().cloned().unwrap_or_default() { if let Some(sid) = l["step"].as_str() { ctx["steps"][sid] = l["output"].clone(); } }
    let mut current = p.get("resume_step").and_then(|r| r.as_str()).map(String::from).or_else(|| def.get("start").and_then(|s| s.as_str()).map(String::from)).or_else(|| steps.first().and_then(|s| s["id"].as_str().map(String::from)));
    let mut guard = 0;
    while let Some(sid) = current.clone() {
        guard += 1; if guard > 100 { return fail_run(st, run_id, "step limit exceeded (possible loop)").await; }
        let Some(step) = find(&sid) else { return fail_run(st, run_id, &format!("step '{sid}' not found")).await };
        let status_now: String = sqlx::query_scalar("SELECT status FROM workflow_runs WHERE id=$1").bind(run_id).fetch_one(&st.pool).await?;
        if status_now == "cancelled" { return Ok(()); }
        let ty = step["type"].as_str().unwrap_or("");
        if done.contains(&sid) && ty != "condition" { current = step["next"].as_str().map(String::from); continue; }
        let cfg = step.get("config").cloned().unwrap_or(json!({}));
        if ty == "delay" {
            let secs = cfg["seconds"].as_i64().unwrap_or(60);
            log_step(st, run_id, &sid, ty, "ok", json!({"delayed_seconds": secs}), None).await?;
            sqlx::query("UPDATE workflow_runs SET status='waiting' WHERE id=$1").bind(run_id).execute(&st.pool).await?;
            if let Some(n) = step["next"].as_str() { enqueue(&st.pool, Some(org), "run_workflow", json!({"workflow_id": wf_id, "run_id": run_id, "resume_step": n, "trigger": p["trigger"], "payload": p["payload"], "idempotency_key": key, "test_mode": test_mode}), if test_mode { 0 } else { secs }, None).await?; }
            return Ok(());
        }
        if ty == "condition" {
            let r = eval_condition(&cfg, &ctx);
            log_step(st, run_id, &sid, ty, "ok", json!({"result": r}), None).await?;
            current = if r { step["on_true"].as_str() } else { step["on_false"].as_str() }.map(String::from);
            continue;
        }
        match execute_action(st, org, ty, &cfg, &ctx, test_mode).await {
            Ok((status, out)) => { ctx["steps"][&sid] = out.clone(); log_step(st, run_id, &sid, ty, status, out, None).await?; }
            Err(e) => {
                let msg = format!("step '{sid}' ({ty}) failed: {e}");
                log_step(st, run_id, &sid, ty, "error", json!({}), Some(&msg)).await?;
                sqlx::query("UPDATE workflow_runs SET status='failed', error=$2 WHERE id=$1").bind(run_id).bind(&msg).execute(&st.pool).await?;
                return Err(AppError::BadRequest(msg)); // job layer retries with backoff
            }
        }
        current = step["next"].as_str().map(String::from);
    }
    sqlx::query("UPDATE workflow_runs SET status='succeeded', error=NULL, finished_at=now() WHERE id=$1 AND status<>'cancelled'").bind(run_id).execute(&st.pool).await?;
    Ok(())
}

async fn fail_run(st: &AppState, run: Uuid, msg: &str) -> AppResult<()> {
    sqlx::query("UPDATE workflow_runs SET status='failed', error=$2, finished_at=now() WHERE id=$1").bind(run).bind(msg).execute(&st.pool).await?;
    Ok(())
}

async fn log_step(st: &AppState, run: Uuid, step: &str, ty: &str, status: &str, output: Value, error: Option<&str>) -> AppResult<()> {
    sqlx::query("UPDATE workflow_runs SET log = log || $2::jsonb WHERE id=$1").bind(run)
        .bind(json!([{"step": step, "type": ty, "status": status, "output": output, "error": error, "at": chrono::Utc::now()}])).execute(&st.pool).await?;
    Ok(())
}

async fn system_auth(st: &AppState, org: Uuid) -> AppResult<crate::auth::Auth> {
    let (uid, email, name): (Uuid, String, String) = sqlx::query_as("SELECT u.id, u.email, u.name FROM memberships m JOIN users u ON u.id=m.user_id WHERE m.org_id=$1 ORDER BY (m.role='owner') DESC, m.created_at LIMIT 1").bind(org).fetch_one(&st.pool).await?;
    Ok(crate::auth::Auth { user_id: uid, org_id: org, role: "owner".into(), permissions: vec![], email, name: format!("{name} (automation)"), via_api_key: false, is_platform_admin: false, scopes: vec![] })
}

async fn execute_action(st: &AppState, org: Uuid, ty: &str, cfg: &Value, ctx: &Value, test: bool) -> AppResult<(&'static str, Value)> {
    let t = |k: &str| cfg.get(k).and_then(|v| v.as_str()).map(|s| template_str(s, ctx)).unwrap_or_default();
    match ty {
        "send_email" => {
            let to = t("to"); if !routes::valid_email(&to) { return Err(AppError::BadRequest(format!("invalid recipient '{to}'"))); }
            if test { return Ok(("simulated", json!({"to": to, "subject": t("subject")}))); }
            routes::email(&st.pool, Some(org), &to, &t("subject"), &t("body")).await?; Ok(("ok", json!({"to": to})))
        }
        "send_branded_email" => {
            // One branded email (brand kit + theme) with To/CC/BCC, sent through the campaign pipeline.
            let list = |k: &str| t(k).split([',', ';', ' ']).map(|e| e.trim().to_lowercase()).filter(|e| !e.is_empty()).collect::<Vec<_>>();
            let (to, cc, bcc) = (list("to"), list("cc"), list("bcc"));
            if to.is_empty() { return Err(AppError::BadRequest("send_branded_email needs a To address".into())); }
            for e in to.iter().chain(&cc).chain(&bcc) { if !routes::valid_email(e) { return Err(AppError::BadRequest(format!("invalid address '{e}'"))); } }
            if to.len() + cc.len() + bcc.len() > 50 { return Err(AppError::BadRequest("at most 50 addresses".into())); }
            let subject = t("subject"); if subject.trim().is_empty() { return Err(AppError::BadRequest("subject required".into())); }
            if test { return Ok(("simulated", json!({"to": to, "cc": cc, "bcc": bcc, "subject": subject}))); }
            let body = t("body");
            let design = json!({"blocks": [{"id": "h", "type": "heading", "props": {"text": t("heading").chars().take(200).collect::<String>()}}, {"id": "t", "type": "text", "props": {"content": {"type": "doc", "content": body.split("\n\n").map(|p| json!({"type": "paragraph", "content": if p.is_empty() { json!([]) } else { json!([{"type": "text", "text": p}]) }})).collect::<Vec<_>>()}}}]});
            let design = if t("heading").trim().is_empty() { json!({"blocks": [design["blocks"][1].clone()]}) } else { design };
            let k = routes::campaigns::default_kit(&st.pool, org).await?;
            let id: Uuid = sqlx::query_scalar("INSERT INTO email_campaigns (org_id, name, subject, kind, to_emails, cc_emails, bcc_emails, design, brand_kit_id, theme, from_name) VALUES ($1,$2,$3,'direct',$4,$5,$6,$7,$8,$9,$10) RETURNING id")
                .bind(org).bind(format!("Workflow: {}", subject.chars().take(140).collect::<String>())).bind(&subject).bind(&to).bind(&cc).bind(&bcc).bind(&design)
                .bind(k["id"].as_str().and_then(|x| Uuid::parse_str(x).ok())).bind(cfg["theme"].as_str().filter(|x| crate::emailrender::theme_ok(x)).unwrap_or(k["email_theme"].as_str().unwrap_or("classic"))).bind(k["name"].as_str().unwrap_or("")).fetch_one(&st.pool).await?;
            routes::campaigns::start(&st.pool, org, id).await?;
            Ok(("ok", json!({"email_id": id, "to": to, "cc": cc, "bcc": bcc})))
        }
        "add_tag" | "remove_tag" => {
            let contact = Uuid::parse_str(&{ let c = t("contact_id"); if c.is_empty() { ctx["payload"]["contact_id"].as_str().unwrap_or("").to_string() } else { c } }).map_err(|_| AppError::BadRequest("no contact for this event (set contact_id)".into()))?;
            let tags = routes::crm::clean_tags(&json!(t("tags"))).unwrap_or_default(); if tags.is_empty() { return Err(AppError::BadRequest("tags required".into())); }
            if test { return Ok(("simulated", json!({"contact_id": contact, ty: tags}))); }
            let sql = if ty == "add_tag" { "UPDATE contacts SET tags = ARRAY(SELECT DISTINCT x FROM unnest(tags || $3::text[]) x ORDER BY x), updated_at=now() WHERE id=$1 AND org_id=$2" } else { "UPDATE contacts SET tags = ARRAY(SELECT x FROM unnest(tags) x WHERE NOT (x = ANY($3::text[]))), updated_at=now() WHERE id=$1 AND org_id=$2" };
            let n = sqlx::query(sql).bind(contact).bind(org).bind(&tags).execute(&st.pool).await?.rows_affected();
            if n == 0 { return Err(AppError::BadRequest("contact not found".into())); }
            Ok(("ok", json!({"contact_id": contact, ty: tags})))
        }
        "enroll_in_journey" => {
            let j = Uuid::parse_str(&t("journey_id")).map_err(|_| AppError::BadRequest("journey_id required".into()))?;
            let contact = Uuid::parse_str(&{ let c = t("contact_id"); if c.is_empty() { ctx["payload"]["contact_id"].as_str().unwrap_or("").to_string() } else { c } }).map_err(|_| AppError::BadRequest("no contact for this event (set contact_id)".into()))?;
            if test { return Ok(("simulated", json!({"journey_id": j, "contact_id": contact}))); }
            let rows: Vec<Value> = sqlx::query_scalar("SELECT row_to_json(t) FROM (SELECT c.id, c.first_name, c.last_name, lower(c.email) AS email, c.company_id FROM contacts c WHERE c.id=$1 AND c.org_id=$2 AND c.erased_at IS NULL) t").bind(contact).bind(org).fetch_all(&st.pool).await?;
            let added = routes::journeys::enroll(st, org, j, &rows).await?;
            Ok(("ok", json!({"journey_id": j, "added": added})))
        }
        "notify_user" => {
            let msg = t("message"); if msg.trim().is_empty() { return Err(AppError::BadRequest("message required".into())); }
            if test { return Ok(("simulated", json!({"message": msg}))); }
            let user = Uuid::parse_str(&t("user_id")).ok();
            routes::notify(&st.pool, org, user, &{ let x = t("title"); if x.is_empty() { "Workflow".to_string() } else { x } }, &msg, cfg["link"].as_str()).await?;
            Ok(("ok", json!({"notified": user})))
        }
        "create_task" => {
            if test { return Ok(("simulated", json!({"title": t("title")}))); }
            let id: Uuid = sqlx::query_scalar("INSERT INTO tasks (org_id, title, related_type, related_id) VALUES ($1,$2,$3,$4) RETURNING id").bind(org).bind(t("title")).bind(cfg.get("related_type").and_then(|v| v.as_str())).bind(Uuid::parse_str(&t("related_id")).ok()).fetch_one(&st.pool).await?;
            Ok(("ok", json!({"task_id": id})))
        }
        "generate_document" => {
            let tpl = Uuid::parse_str(&t("template_id")).map_err(|_| AppError::BadRequest("template_id required".into()))?;
            let tv: Option<(String, Value)> = sqlx::query_as("SELECT name, content FROM templates WHERE id=$1 AND (org_id=$2 OR org_id IS NULL)").bind(tpl).bind(org).fetch_optional(&st.pool).await?;
            let (name, content) = tv.ok_or(AppError::BadRequest("template not found".into()))?;
            let mut vars = json!({});
            if let Some(m) = cfg.get("variables").and_then(|v| v.as_object()) { for (k, v) in m { vars[k] = json!(v.as_str().map(|s| template_str(s, ctx)).unwrap_or_default()); } }
            let title = if t("title").is_empty() { name } else { t("title") };
            if test { return Ok(("simulated", json!({"title": title, "variables": vars}))); }
            let a = system_auth(st, org).await?;
            let id = routes::documents::insert_document(st, &a, &title, "document", content, vars, Some(tpl)).await?;
            Ok(("ok", json!({"document_id": id, "title": title})))
        }
        "send_document" => {
            let doc = Uuid::parse_str(&t("document_id")).map_err(|_| AppError::BadRequest("document_id required (e.g. {{steps.gen.document_id}})".into()))?;
            let email = t("recipient_email"); let name = t("recipient_name");
            if !routes::valid_email(&email) { return Err(AppError::BadRequest(format!("invalid recipient email '{email}'"))); }
            if test { return Ok(("simulated", json!({"document_id": doc, "to": email}))); }
            let exists: Option<Uuid> = sqlx::query_scalar("SELECT id FROM documents WHERE id=$1 AND org_id=$2").bind(doc).bind(org).fetch_optional(&st.pool).await?;
            if exists.is_none() { return Err(AppError::BadRequest("document not found in this organisation".into())); }
            let already: i64 = sqlx::query_scalar("SELECT count(*) FROM recipients WHERE document_id=$1").bind(doc).fetch_one(&st.pool).await?;
            if already == 0 {
                let rid: Uuid = sqlx::query_scalar("INSERT INTO recipients (org_id, document_id, name, email, role) VALUES ($1,$2,$3,$4,'signer') RETURNING id").bind(org).bind(doc).bind(if name.is_empty() { email.clone() } else { name }).bind(&email).fetch_one(&st.pool).await?;
                sqlx::query("INSERT INTO signature_fields (org_id, document_id, recipient_id, kind, label) VALUES ($1,$2,$3,'signature','Signature')").bind(org).bind(doc).bind(rid).execute(&st.pool).await?;
            }
            let status: String = sqlx::query_scalar("SELECT status FROM documents WHERE id=$1").bind(doc).fetch_one(&st.pool).await?;
            if status == "draft" || status == "approved" {
                let d = routes::documents::load_doc(st, org, doc).await?;
                let hash = routes::documents::content_hash(&d["content"], &d["variables"]);
                let rev = d["revision"].as_i64().unwrap_or(1) as i32;
                sqlx::query("UPDATE document_versions SET immutable=true WHERE document_id=$1 AND revision=$2").bind(doc).bind(rev).execute(&st.pool).await?;
                sqlx::query("UPDATE documents SET frozen_revision=$2, frozen_hash=$3, status='sent', sent_at=now(), expires_at=coalesce(expires_at, now() + interval '30 days') WHERE id=$1").bind(doc).bind(rev).bind(&hash).execute(&st.pool).await?;
                crate::audit::record_pool(&st.pool, org, Some(doc), "system:workflow", "document.sent", json!({"revision": rev, "document_hash": hash})).await?;
                let links = routes::signing::dispatch_next(st, org, doc, "Please review and sign.").await?;
                routes::activity(&st.pool, org, Some(doc), None, "sent").await?;
                return Ok(("ok", json!({"document_id": doc, "links": links.iter().map(|(e, l)| json!({"email": e, "url": l})).collect::<Vec<_>>()})));
            }
            Ok(("ok", json!({"document_id": doc, "note": format!("document already {status}")})))
        }
        "request_approval" => {
            if test { return Ok(("simulated", json!({}))); }
            let subject = Uuid::parse_str(&t("subject_id")).ok();
            sqlx::query("INSERT INTO approvals (org_id, subject_type, subject_id) VALUES ($1,$2,$3)").bind(org).bind(cfg.get("subject_type").and_then(|v| v.as_str()).unwrap_or("document")).bind(subject.unwrap_or(Uuid::nil())).execute(&st.pool).await?;
            Ok(("ok", json!({})))
        }
        "send_reminder" => {
            let doc = Uuid::parse_str(&t("document_id")).ok();
            if test { return Ok(("simulated", json!({}))); }
            let n = routes::signing::send_reminders(st, org, doc, true).await?; Ok(("ok", json!({"reminded": n})))
        }
        "send_webhook" => {
            let url = t("url");
            let client = crate::net::guarded_client(&url, &crate::net::Policy::from_env(st.cfg.allow_private_webhooks)).await.map_err(AppError::BadRequest)?;
            let body = json!({"event": ctx["trigger"], "payload": ctx["payload"], "sent_at": chrono::Utc::now()});
            if test { return Ok(("simulated", json!({"url": url}))); }
            let secret: String = sqlx::query_scalar("SELECT coalesce(feature_flags->>'webhook_secret', id::text) FROM organizations WHERE id=$1").bind(org).fetch_one(&st.pool).await?;
            let raw = serde_json::to_vec(&body).unwrap();
            let ts = chrono::Utc::now().timestamp();
            let sig = security::hmac_sha256_hex(secret.as_bytes(), format!("{ts}.{}", String::from_utf8_lossy(&raw)).as_bytes());
            let res = client.post(&url).header("content-type", "application/json").header("x-wigmore-signature", format!("t={ts},v1={sig}")).body(raw).timeout(Duration::from_secs(10)).send().await.map_err(|e| AppError::BadRequest(format!("webhook request failed: {e}")))?;
            if !res.status().is_success() { return Err(AppError::BadRequest(format!("webhook returned HTTP {}", res.status()))); }
            Ok(("ok", json!({"status": res.status().as_u16()})))
        }
        "update_crm" => {
            let provider = cfg.get("provider").and_then(|v| v.as_str()).unwrap_or("internal");
            let email = t("contact_email");
            let fields = cfg.get("fields").cloned().unwrap_or(json!({}));
            let rendered: serde_json::Map<String, Value> = fields.as_object().cloned().unwrap_or_default().into_iter().map(|(k, v)| (k, json!(v.as_str().map(|s| template_str(s, ctx)).unwrap_or_default()))).collect();
            if test { return Ok(("simulated", json!({"provider": provider, "email": email, "fields": rendered}))); }
            routes::integrations::crm_update(st, org, provider, &email, &Value::Object(rendered)).await
        }
        "generate_invoice" => {
            let quote = Uuid::parse_str(&t("quote_id")).map_err(|_| AppError::BadRequest("quote_id required".into()))?;
            if test { return Ok(("simulated", json!({"quote_id": quote}))); }
            let q: Option<(String, Value, String)> = sqlx::query_as("SELECT number, totals, currency FROM quotes WHERE id=$1 AND org_id=$2").bind(quote).bind(org).fetch_optional(&st.pool).await?;
            let (number, totals, cur) = q.ok_or(AppError::BadRequest("quote not found".into()))?;
            let rows: Vec<Value> = totals["lines"].as_array().cloned().unwrap_or_default().iter().map(|l| json!([l["name"], l["quantity"], routes::catalogue::fmt_money(&cur, &l["effective_unit_price"]), routes::catalogue::fmt_money(&cur, &l["total"])])).collect();
            let content = json!({"type":"doc","content":[{"type":"heading","attrs":{"level":1},"content":[{"type":"text","text": format!("Invoice for {number}")}]},{"type":"pricingTable","attrs":{"rows": rows, "total": routes::catalogue::fmt_money(&cur, &totals["total"])}}]});
            let a = system_auth(st, org).await?;
            let id = routes::documents::insert_document(st, &a, &format!("Invoice {number}"), "document", content, json!({}), None).await?;
            Ok(("ok", json!({"document_id": id})))
        }
        "create_renewal" => {
            let c = Uuid::parse_str(&t("contract_id")).map_err(|_| AppError::BadRequest("contract_id required".into()))?;
            if test { return Ok(("simulated", json!({"contract_id": c}))); }
            let id = routes::contracts::create_renewal(st, org, c, "system:workflow").await?; Ok(("ok", json!({"contract_id": id})))
        }
        "ai_action" => {
            if cfg.get("authorised").and_then(|v| v.as_bool()) != Some(true) { return Err(AppError::Forbidden("AI actions in workflows must be explicitly authorised by an admin".into())); }
            let doc = Uuid::parse_str(&t("document_id")).map_err(|_| AppError::BadRequest("document_id required".into()))?;
            let d = routes::documents::load_doc(st, org, doc).await?;
            let text = crate::render::to_plain_text(&d["content"], d["variables"].as_object().unwrap_or(&Default::default()));
            let summary = routes::ai::local_summary(&text, 5);
            Ok(("ok", json!({"summary": summary, "provider": "local"})))
        }
        other => Err(AppError::BadRequest(format!("unknown action type '{other}'"))),
    }
}

async fn deliver_webhook(st: &AppState, org: Uuid, p: &Value) -> AppResult<()> {
    let ep = p["endpoint_id"].as_str().and_then(|s| Uuid::parse_str(s).ok()).ok_or(AppError::BadRequest("endpoint".into()))?;
    let row: Option<(String, String)> = sqlx::query_as("SELECT url, secret FROM webhook_endpoints WHERE id=$1 AND org_id=$2 AND active").bind(ep).bind(org).fetch_optional(&st.pool).await?;
    let Some((url, secret)) = row else { return Ok(()) };
    let client = crate::net::guarded_client(&url, &crate::net::Policy::from_env(st.cfg.allow_private_webhooks)).await.map_err(AppError::BadRequest)?;
    let body = serde_json::to_vec(&json!({"id": p["event_id"], "event": p["event"], "data": p["data"], "created_at": chrono::Utc::now()})).unwrap();
    let ts = chrono::Utc::now().timestamp();
    let sig = security::hmac_sha256_hex(secret.as_bytes(), format!("{ts}.{}", String::from_utf8_lossy(&body)).as_bytes());
    let res = client.post(&url).header("content-type", "application/json").header("x-wigmore-signature", format!("t={ts},v1={sig}")).header("x-wigmore-event-id", p["event_id"].as_str().unwrap_or("")).body(body)
        .timeout(Duration::from_secs(10)).send().await.map_err(|e| AppError::BadRequest(format!("delivery failed: {e}")))?;
    if !res.status().is_success() { return Err(AppError::BadRequest(format!("endpoint returned {}", res.status()))); }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn templating() { let c = json!({"payload": {"name": "Ana", "n": 3}}); assert_eq!(template_str("Hi {{payload.name}} x{{ payload.n }} {{missing}}!", &c), "Hi Ana x3 !"); }
    #[test] fn cond_equals() { let c = json!({"payload": {"plan": "pro", "seats": "12"}}); assert!(eval_condition(&json!({"field":"payload.plan","op":"equals","value":"pro"}), &c)); assert!(!eval_condition(&json!({"field":"payload.plan","op":"equals","value":"free"}), &c)); }
    #[test] fn cond_numeric() { let c = json!({"payload": {"seats": "12", "amount": 5000}}); assert!(eval_condition(&json!({"field":"payload.seats","op":"gt","value":10}), &c)); assert!(eval_condition(&json!({"field":"payload.amount","op":"lt","value":"10000"}), &c)); assert!(eval_condition(&json!({"field":"payload.seats","op":"equals","value":12}), &c)); }
    #[test] fn cond_contains_exists() { let c = json!({"payload": {"email": "a@ACME.com"}}); assert!(eval_condition(&json!({"field":"payload.email","op":"contains","value":"acme"}), &c)); assert!(eval_condition(&json!({"field":"payload.email","op":"exists"}), &c)); assert!(!eval_condition(&json!({"field":"payload.nope","op":"exists"}), &c)); }
    #[test] fn cond_unknown_op() { assert!(!eval_condition(&json!({"field":"x","op":"weird"}), &json!({}))); }
}
