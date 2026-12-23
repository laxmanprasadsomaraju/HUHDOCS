use super::*;
use crate::{auth::{client_ip, Auth}, security, worker};
use axum::{extract::{Path, State}, http::{HeaderMap, StatusCode}, routing::{get, post}};

pub const TRIGGERS: &[&str] = &["document.created", "document.viewed", "document.sent", "approval.requested", "document.signed", "document.completed", "contract.expiring", "payment.received", "form.submitted", "crm.record_updated", "schedule", "webhook.incoming",
    "campaign.sent", "email.opened", "email.clicked", "contact.unsubscribed", "contact.tagged", "journey.completed", "journey.step"];
pub const ACTIONS: &[&str] = &["condition", "delay", "generate_document", "send_document", "request_approval", "send_reminder", "update_crm", "send_email", "send_webhook", "create_task", "generate_invoice", "create_renewal", "ai_action",
    "send_branded_email", "add_tag", "remove_tag", "enroll_in_journey", "notify_user"];

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/forms", get(list_forms).post(create_form))
        .route("/forms/{id}", get(get_form).put(update_form))
        .route("/forms/{id}/submissions", get(submissions))
        .route("/public/forms/{slug}", get(public_form).post(submit))
        .route("/workflows", get(list_wf).post(create_wf))
        .route("/workflows/catalog", get(catalog))
        .route("/workflows/{id}", get(get_wf).put(update_wf))
        .route("/workflows/{id}/test", post(test_wf))
        .route("/workflows/{id}/runs", get(runs))
        .route("/workflow-runs/{id}/retry", post(retry_run))
        .route("/workflow-runs/{id}/cancel", post(cancel_run))
        .route("/workflows/{id}/versions", get(versions))
        .route("/hooks/{org}/{secret}", post(incoming_webhook))
        .route("/tasks", get(list_tasks))
}

pub fn validate_form_schema(schema: &Value) -> Result<(), String> {
    let fields = schema.get("fields").and_then(|f| f.as_array()).ok_or("schema.fields must be an array")?;
    if fields.len() > 100 { return Err("too many fields".into()); }
    let mut keys = std::collections::HashSet::new();
    for f in fields {
        let k = f.get("key").and_then(|k| k.as_str()).ok_or("each field needs a key")?;
        if !regex::Regex::new(r"^[a-z][a-z0-9_]{0,40}$").unwrap().is_match(k) { return Err(format!("invalid field key '{k}'")); }
        if !keys.insert(k.to_string()) { return Err(format!("duplicate field key '{k}'")); }
        let t = f.get("type").and_then(|t| t.as_str()).unwrap_or("text");
        if !["text", "email", "number", "textarea", "select", "checkbox", "date", "phone"].contains(&t) { return Err(format!("unsupported field type '{t}'")); }
    }
    Ok(())
}

/// Validates a submission against the schema, honouring conditional visibility (`show_if`).
pub fn validate_submission(schema: &Value, data: &Value) -> Result<Value, Vec<String>> {
    let mut errs = vec![]; let mut clean = serde_json::Map::new();
    let fields = schema["fields"].as_array().cloned().unwrap_or_default();
    for f in &fields {
        let key = f["key"].as_str().unwrap_or("");
        if let Some(cond) = f.get("show_if") {
            let other = data.get(cond["field"].as_str().unwrap_or("")).cloned().unwrap_or(Value::Null);
            let visible = other == cond["equals"] || other.as_str().is_some() && other.as_str() == cond["equals"].as_str();
            if !visible { continue; }
        }
        let v = data.get(key).cloned().unwrap_or(Value::Null);
        let label = f["label"].as_str().unwrap_or(key);
        let empty = v.is_null() || v == json!("") || v == json!(false) && f["type"] == "checkbox";
        if f["required"].as_bool().unwrap_or(false) && empty { errs.push(format!("{label} is required")); continue; }
        if empty { continue; }
        let sv = v.as_str().map(String::from).unwrap_or_else(|| v.to_string());
        if sv.len() > 5000 { errs.push(format!("{label} is too long")); continue; }
        match f["type"].as_str().unwrap_or("text") {
            "email" if !valid_email(&sv) => errs.push(format!("{label} must be a valid email")),
            "number" if sv.parse::<f64>().is_err() => errs.push(format!("{label} must be a number")),
            "date" if chrono::NaiveDate::parse_from_str(&sv, "%Y-%m-%d").is_err() => errs.push(format!("{label} must be a date (YYYY-MM-DD)")),
            "select" => { let opts: Vec<&str> = f["options"].as_array().map(|o| o.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default(); if !opts.contains(&sv.as_str()) { errs.push(format!("{label}: invalid option")); } }
            _ => {}
        }
        if let Some(p) = f["pattern"].as_str() { if let Ok(re) = regex::Regex::new(p) { if !re.is_match(&sv) { errs.push(format!("{label} has an invalid format")); } } }
        clean.insert(key.to_string(), v);
    }
    if errs.is_empty() { Ok(Value::Object(clean)) } else { Err(errs) }
}

async fn list_forms(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT f.id, f.name, f.public_slug, f.is_public, f.created_at, (SELECT count(*) FROM form_submissions s WHERE s.form_id=f.id) AS submissions FROM forms f WHERE f.org_id=$1 ORDER BY f.created_at DESC")).bind(a.org_id).fetch_one(&st.pool).await?))
}
async fn create_form(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let schema = b.get("schema").cloned().unwrap_or(json!({"fields": []}));
    validate_form_schema(&schema).map_err(AppError::BadRequest)?;
    let slug = security::random_token(10).to_lowercase();
    let id: Uuid = sqlx::query_scalar("INSERT INTO forms (org_id, name, schema, public_slug) VALUES ($1,$2,$3,$4) RETURNING id").bind(a.org_id).bind(req_s(&b, "name")?).bind(&schema).bind(&slug).fetch_one(&st.pool).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id, "public_slug": slug, "public_url": format!("{}/f/{slug}", st.cfg.public_app_url), "embed": format!("<iframe src=\"{}/f/{slug}?embed=1\" width=\"100%\" height=\"640\" style=\"border:0\"></iframe>", st.cfg.public_app_url)}))))
}
async fn get_form(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let v: Option<Value> = sqlx::query_scalar(&one_sql("SELECT * FROM forms WHERE id=$1 AND org_id=$2")).bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    v.map(Json).ok_or(AppError::NotFound)
}
async fn update_form(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    if let Some(sc) = b.get("schema") { validate_form_schema(sc).map_err(AppError::BadRequest)?; }
    let n = sqlx::query("UPDATE forms SET name=coalesce($3,name), schema=coalesce($4,schema), is_public=coalesce($5,is_public) WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(s(&b, "name")).bind(b.get("schema").cloned()).bind(b.get("is_public").and_then(|x| x.as_bool())).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    Ok(Json(json!({"ok": true})))
}
async fn submissions(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let ok: Option<Uuid> = sqlx::query_scalar(if "async fn submissions" == "async fn runs" { "SELECT id FROM workflows WHERE id=$1 AND org_id=$2" } else { "SELECT id FROM forms WHERE id=$1 AND org_id=$2" }).bind(id).bind(a.org_id).fetch_optional(&st.pool).await?; ok.ok_or(AppError::NotFound)?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT s.id, s.data, s.created_at FROM form_submissions s WHERE s.form_id=$1 AND s.org_id=$2 ORDER BY s.created_at DESC LIMIT 500")).bind(id).bind(a.org_id).fetch_one(&st.pool).await?))
}
async fn public_form(State(st): State<AppState>, Path(slug): Path<String>) -> AppResult<Json<Value>> {
    let v: Option<Value> = sqlx::query_scalar(&one_sql("SELECT f.name, f.schema, o.name AS organization, o.brand_color FROM forms f JOIN organizations o ON o.id=f.org_id WHERE f.public_slug=$1 AND f.is_public AND NOT o.suspended")).bind(&slug).fetch_optional(&st.pool).await?;
    v.map(Json).ok_or(AppError::NotFound)
}
async fn submit(State(st): State<AppState>, headers: HeaderMap, Path(slug): Path<String>, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    if !st.public_limiter.check(&format!("form:{}", client_ip(&headers))) { return Err(AppError::RateLimited); }
    if b.get("_hp").and_then(|h| h.as_str()).map(|h| !h.is_empty()).unwrap_or(false) { return Ok((StatusCode::CREATED, Json(json!({"ok": true})))); } // honeypot
    let row: Option<(Uuid, Uuid, Value)> = sqlx::query_as("SELECT f.id, f.org_id, f.schema FROM forms f WHERE f.public_slug=$1 AND f.is_public").bind(&slug).fetch_optional(&st.pool).await?;
    let (fid, org, schema) = row.ok_or(AppError::NotFound)?;
    let data = validate_submission(&schema, b.get("data").unwrap_or(&json!({}))).map_err(|e| AppError::BadRequest(e.join("; ")))?;
    let sid: Uuid = sqlx::query_scalar("INSERT INTO form_submissions (org_id, form_id, data, ip) VALUES ($1,$2,$3,$4) RETURNING id").bind(org).bind(fid).bind(&data).bind(client_ip(&headers)).fetch_one(&st.pool).await?;
    worker::emit(&st.pool, org, "form.submitted", json!({"form_id": fid, "submission_id": sid, "data": data, "event_id": format!("form:{sid}")})).await?;
    Ok((StatusCode::CREATED, Json(json!({"ok": true, "submission_id": sid}))))
}

/// "Set once, vary per company": which companies a workflow runs for (empty = all), default
/// parameters, and per-company parameter overrides. Steps read them as {{params.key}}.
async fn set_company_scope(st: &AppState, org: Uuid, id: Uuid, b: &Value) -> AppResult<()> {
    let scope: Option<Vec<Uuid>> = match b.get("scope_company_ids") { Some(Value::Array(a)) => Some(a.iter().filter_map(|x| x.as_str().and_then(|s| Uuid::parse_str(s).ok())).collect()), Some(Value::Null) | None => None, _ => return Err(AppError::BadRequest("scope_company_ids must be a list".into())) };
    if let Some(sc) = &scope { let n: i64 = sqlx::query_scalar("SELECT count(*) FROM companies WHERE org_id=$1 AND id = ANY($2)").bind(org).bind(sc).fetch_one(&st.pool).await?; if n as usize != sc.len() { return Err(AppError::BadRequest("unknown company in scope_company_ids".into())); } }
    let flat = |v: &Value| -> AppResult<Option<Value>> { match v { Value::Null => Ok(None), Value::Object(m) => { if m.len() > 50 || m.values().any(|x| x.is_object() || x.is_array()) { return Err(AppError::BadRequest("params are up to 50 simple key/value pairs".into())); } Ok(Some(v.clone())) } _ => Err(AppError::BadRequest("params must be an object".into())) } };
    let params = flat(b.get("params").unwrap_or(&Value::Null))?;
    let cp = match b.get("company_params") { Some(Value::Object(m)) => { for (k, v) in m { Uuid::parse_str(k).map_err(|_| AppError::BadRequest("company_params are keyed by company id".into()))?; flat(v)?; } Some(Value::Object(m.clone())) } Some(Value::Null) | None => None, _ => return Err(AppError::BadRequest("company_params must be an object".into())) };
    sqlx::query("UPDATE workflows SET scope_company_ids=coalesce($3,scope_company_ids), params=coalesce($4,params), company_params=coalesce($5,company_params) WHERE id=$1 AND org_id=$2").bind(id).bind(org).bind(scope).bind(params).bind(cp).execute(&st.pool).await?;
    Ok(())
}

pub fn validate_workflow(def: &Value) -> Result<(), String> {
    let steps = def.get("steps").and_then(|s| s.as_array()).ok_or("definition.steps must be an array")?;
    if steps.is_empty() { return Err("a workflow needs at least one step".into()); }
    if steps.len() > 50 { return Err("too many steps".into()); }
    let ids: std::collections::HashSet<&str> = steps.iter().filter_map(|s| s["id"].as_str()).collect();
    if ids.len() != steps.len() { return Err("every step needs a unique id".into()); }
    for s in steps {
        let ty = s["type"].as_str().unwrap_or("");
        if !ACTIONS.contains(&ty) { return Err(format!("unknown step type '{ty}'")); }
        for k in ["next", "on_true", "on_false"] { if let Some(n) = s[k].as_str() { if !ids.contains(n) { return Err(format!("step '{}' points to missing step '{n}'", s["id"].as_str().unwrap_or(""))); } } }
        if ty == "ai_action" && s["config"]["authorised"] != true { return Err("ai_action steps require config.authorised = true (admin authorisation)".into()); }
        if ty == "delay" { let secs = s["config"]["seconds"].as_i64().unwrap_or(60); if !(1..=31_536_000).contains(&secs) { return Err("delay must be between 1 second and 365 days".into()); } }
    }
    if let Some(st) = def.get("start").and_then(|x| x.as_str()) { if !ids.contains(st) { return Err(format!("start step '{st}' does not exist")); } }
    // Every cycle must contain a delay, otherwise a run could spin forever.
    let by_id: std::collections::HashMap<&str, &Value> = steps.iter().filter_map(|s| s["id"].as_str().map(|i| (i, s))).collect();
    fn dfs<'a>(id: &'a str, m: &std::collections::HashMap<&'a str, &'a Value>, path: &mut Vec<&'a str>, done: &mut std::collections::HashSet<&'a str>) -> Result<(), String> {
        if let Some(i) = path.iter().position(|p| *p == id) {
            if !path[i..].iter().any(|p| m[p]["type"] == "delay") { return Err(format!("loop without a delay: {}", path[i..].join(" → "))); }
            return Ok(());
        }
        if done.contains(id) { return Ok(()); }
        path.push(id);
        for k in ["next", "on_true", "on_false"] { if let Some(n) = m[id][k].as_str() { dfs(n, m, path, done)?; } }
        path.pop(); done.insert(id); Ok(())
    }
    let mut done = std::collections::HashSet::new();
    for id in by_id.keys() { dfs(id, &by_id, &mut vec![], &mut done)?; }
    Ok(())
}

async fn catalog() -> Json<Value> { Json(json!({"triggers": TRIGGERS, "actions": ACTIONS})) }

async fn list_wf(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT w.id, w.name, w.trigger, w.version, w.active, w.updated_at,
        (SELECT count(*) FROM workflow_runs r WHERE r.workflow_id=w.id AND r.status='succeeded') AS succeeded,
        (SELECT count(*) FROM workflow_runs r WHERE r.workflow_id=w.id AND r.status='failed') AS failed,
        (SELECT max(created_at) FROM workflow_runs r WHERE r.workflow_id=w.id) AS last_run FROM workflows w WHERE w.org_id=$1 ORDER BY w.created_at DESC")).bind(a.org_id).fetch_one(&st.pool).await?))
}
async fn create_wf(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    check_feature(&st.pool, a.org_id, "workflows").await?;
    let trigger = req_s(&b, "trigger")?;
    if !TRIGGERS.contains(&trigger.as_str()) { return Err(AppError::BadRequest(format!("unknown trigger '{trigger}'"))); }
    let def = b.get("definition").cloned().unwrap_or(json!({"steps": []}));
    validate_workflow(&def).map_err(AppError::BadRequest)?;
    if def.to_string().contains("\"ai_action\"") { a.require("settings")?; }
    let id: Uuid = sqlx::query_scalar("INSERT INTO workflows (org_id, name, trigger, definition, active) VALUES ($1,$2,$3,$4,$5) RETURNING id").bind(a.org_id).bind(req_s(&b, "name")?).bind(&trigger).bind(&def).bind(b.get("active").and_then(|x| x.as_bool()).unwrap_or(true)).fetch_one(&st.pool).await?;
    sqlx::query("INSERT INTO workflow_versions (workflow_id, version, definition, created_by) VALUES ($1,1,$2,$3) ON CONFLICT DO NOTHING").bind(id).bind(&def).bind(a.user_id).execute(&st.pool).await?;
    set_company_scope(&st, a.org_id, id, &b).await?;
    let mut out = json!({"id": id});
    if trigger == "webhook.incoming" {
        let secret = security::random_token(32);
        sqlx::query("UPDATE workflows SET definition = definition || jsonb_build_object('webhook_secret_hash', $2::text) WHERE id=$1").bind(id).bind(security::sha256_hex(secret.as_bytes())).execute(&st.pool).await?;
        out["webhook_url"] = json!(format!("/api/v1/hooks/{}/{}", a.org_id, secret));
    }
    Ok((StatusCode::CREATED, Json(out)))
}
async fn get_wf(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let v: Option<Value> = sqlx::query_scalar(&one_sql("SELECT id, name, trigger, definition - 'webhook_secret_hash' AS definition, version, active, scope_company_ids, params, company_params, created_at, updated_at FROM workflows WHERE id=$1 AND org_id=$2")).bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    v.map(Json).ok_or(AppError::NotFound)
}
/// Saving a definition bumps the version; runs record the version they executed.
async fn update_wf(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    if let Some(d) = b.get("definition") { validate_workflow(d).map_err(AppError::BadRequest)?; if d.to_string().contains("\"ai_action\"") { a.require("settings")?; } }
    let v: Option<i32> = sqlx::query_scalar("UPDATE workflows SET name=coalesce($3,name), definition=CASE WHEN $4::jsonb IS NULL THEN definition ELSE $4::jsonb || jsonb_strip_nulls(jsonb_build_object('webhook_secret_hash', definition->'webhook_secret_hash')) END,
        version=version + CASE WHEN $4::jsonb IS NULL THEN 0 ELSE 1 END, active=coalesce($5,active), updated_at=now() WHERE id=$1 AND org_id=$2 RETURNING version")
        .bind(id).bind(a.org_id).bind(s(&b, "name")).bind(b.get("definition").cloned()).bind(b.get("active").and_then(|x| x.as_bool())).fetch_optional(&st.pool).await?;
    let v = v.ok_or(AppError::NotFound)?;
    set_company_scope(&st, a.org_id, id, &b).await?;
    if let Some(d) = b.get("definition") { sqlx::query("INSERT INTO workflow_versions (workflow_id, version, definition, created_by) VALUES ($1,$2,$3,$4) ON CONFLICT DO NOTHING").bind(id).bind(v).bind(d).bind(a.user_id).execute(&st.pool).await?; }
    Ok(Json(json!({"version": v})))
}

async fn versions(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT v.version, v.definition, v.created_at, u.name AS author FROM workflow_versions v JOIN workflows w ON w.id=v.workflow_id LEFT JOIN users u ON u.id=v.created_by WHERE v.workflow_id=$1 AND w.org_id=$2 ORDER BY v.version DESC")).bind(id).bind(a.org_id).fetch_one(&st.pool).await?))
}

/// Cancels a running or delayed run; the executor checks the status before every step.
async fn cancel_run(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let n = sqlx::query("UPDATE workflow_runs SET status='cancelled', finished_at=now(), error='cancelled by user' WHERE id=$1 AND org_id=$2 AND status IN ('running','waiting')").bind(id).bind(a.org_id).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::Conflict("run is not running".into())); }
    crate::audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "workflow.run_cancelled", json!({"run_id": id})).await?;
    Ok(Json(json!({"id": id, "status": "cancelled"})))
}
/// Test mode: runs synchronously; external side effects (email, webhook, CRM, documents) are simulated.
async fn test_wf(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let ok: Option<Uuid> = sqlx::query_scalar("SELECT id FROM workflows WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    ok.ok_or(AppError::NotFound)?;
    let key = format!("test:{}", security::random_token(12));
    let res = worker::run_workflow(&st, a.org_id, &json!({"workflow_id": id, "trigger": "test", "payload": b.get("payload").cloned().unwrap_or(json!({})), "idempotency_key": key, "test_mode": true})).await;
    let run: Value = sqlx::query_scalar(&one_sql("SELECT id, status, log, error FROM workflow_runs WHERE workflow_id=$1 AND idempotency_key=$2")).bind(id).bind(&key).fetch_one(&st.pool).await?;
    Ok(Json(json!({"ok": res.is_ok(), "run": run})))
}
async fn runs(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let ok: Option<Uuid> = sqlx::query_scalar(if "async fn runs" == "async fn runs" { "SELECT id FROM workflows WHERE id=$1 AND org_id=$2" } else { "SELECT id FROM forms WHERE id=$1 AND org_id=$2" }).bind(id).bind(a.org_id).fetch_optional(&st.pool).await?; ok.ok_or(AppError::NotFound)?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT id, workflow_version, status, test_mode, attempts, error, log, input, created_at, finished_at FROM workflow_runs WHERE workflow_id=$1 AND org_id=$2 ORDER BY created_at DESC LIMIT 100")).bind(id).bind(a.org_id).fetch_one(&st.pool).await?))
}
async fn retry_run(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let r: Option<(Uuid, String, Value, String, bool)> = sqlx::query_as("SELECT workflow_id, idempotency_key, input, status, test_mode FROM workflow_runs WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let (wf, key, input, status, test) = r.ok_or(AppError::NotFound)?;
    if status != "failed" { return Err(AppError::Conflict("only failed runs can be retried".into())); }
    worker::enqueue(&st.pool, Some(a.org_id), "run_workflow", json!({"workflow_id": wf, "trigger": "retry", "payload": input, "idempotency_key": key, "test_mode": test}), 0, None).await?;
    Ok(Json(json!({"queued": true})))
}

/// Incoming webhook trigger. The secret in the URL is compared by hash; payload size is capped by the global body limit.
async fn incoming_webhook(State(st): State<AppState>, headers: HeaderMap, Path((org, secret)): Path<(Uuid, String)>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    if !st.public_limiter.check(&format!("hook:{}", client_ip(&headers))) { return Err(AppError::RateLimited); }
    let wfs: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM workflows WHERE org_id=$1 AND trigger='webhook.incoming' AND active AND definition->>'webhook_secret_hash'=$2").bind(org).bind(security::sha256_hex(secret.as_bytes())).fetch_all(&st.pool).await?;
    if wfs.is_empty() { return Err(AppError::NotFound); }
    let event_id = headers.get("idempotency-key").and_then(|v| v.to_str().ok()).map(String::from).unwrap_or_else(|| security::sha256_hex(b.to_string().as_bytes()));
    for w in &wfs { worker::enqueue(&st.pool, Some(org), "run_workflow", json!({"workflow_id": w, "trigger": "webhook.incoming", "payload": b, "idempotency_key": event_id, "test_mode": false}), 0, Some(format!("wf:{w}:{event_id}"))).await?; }
    Ok(Json(json!({"accepted": wfs.len()})))
}

async fn list_tasks(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT * FROM tasks WHERE org_id=$1 ORDER BY done, created_at DESC LIMIT 200")).bind(a.org_id).fetch_one(&st.pool).await?))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn loop_without_delay_rejected() {
        let d = json!({"steps":[{"id":"a","type":"create_task","next":"b"},{"id":"b","type":"condition","config":{"field":"x"},"on_true":"a","on_false":"c"},{"id":"c","type":"send_email"}]});
        assert!(validate_workflow(&d).unwrap_err().contains("loop without a delay"));
        let ok = json!({"steps":[{"id":"a","type":"create_task","next":"w"},{"id":"w","type":"delay","config":{"seconds":3600},"next":"b"},{"id":"b","type":"condition","on_true":"a"}]});
        assert!(validate_workflow(&ok).is_ok());
    }
    #[test] fn start_must_exist() { assert!(validate_workflow(&json!({"start":"zz","steps":[{"id":"a","type":"create_task"}]})).unwrap_err().contains("start step")); }
    #[test] fn delay_bounds() { assert!(validate_workflow(&json!({"steps":[{"id":"a","type":"delay","config":{"seconds":0}}]})).is_err()); }
    #[test] fn branches_converge_ok() { assert!(validate_workflow(&json!({"start":"c","steps":[{"id":"c","type":"condition","on_true":"x","on_false":"y"},{"id":"x","type":"send_email","next":"z"},{"id":"y","type":"create_task","next":"z"},{"id":"z","type":"send_webhook"}]})).is_ok()); }
    fn schema() -> Value { json!({"fields":[{"key":"name","label":"Name","type":"text","required":true},{"key":"email","label":"Email","type":"email","required":true},{"key":"plan","label":"Plan","type":"select","options":["basic","pro"]},{"key":"seats","label":"Seats","type":"number","required":true,"show_if":{"field":"plan","equals":"pro"}}]}) }
    #[test] fn valid_schema() { assert!(validate_form_schema(&schema()).is_ok()); assert!(validate_form_schema(&json!({"fields":[{"key":"A"}]})).is_err()); assert!(validate_form_schema(&json!({"fields":[{"key":"a"},{"key":"a"}]})).is_err()); assert!(validate_form_schema(&json!({"fields":[{"key":"a","type":"html"}]})).is_err()); }
    #[test] fn required() { assert!(validate_submission(&schema(), &json!({"email":"a@b.co"})).is_err()); }
    #[test] fn email_check() { let e = validate_submission(&schema(), &json!({"name":"A","email":"nope"})).unwrap_err(); assert!(e[0].contains("valid email")); }
    #[test] fn conditional_hidden_not_required() { assert!(validate_submission(&schema(), &json!({"name":"A","email":"a@b.co","plan":"basic"})).is_ok()); }
    #[test] fn conditional_visible_required() { assert!(validate_submission(&schema(), &json!({"name":"A","email":"a@b.co","plan":"pro"})).is_err()); assert!(validate_submission(&schema(), &json!({"name":"A","email":"a@b.co","plan":"pro","seats":"5"})).is_ok()); }
    #[test] fn select_option() { assert!(validate_submission(&schema(), &json!({"name":"A","email":"a@b.co","plan":"gold"})).is_err()); }
    #[test] fn strips_unknown_fields() { let v = validate_submission(&schema(), &json!({"name":"A","email":"a@b.co","evil":"<script>"})).unwrap(); assert!(v.get("evil").is_none()); }
    #[test] fn wf_valid() { assert!(validate_workflow(&json!({"steps":[{"id":"a","type":"send_email","next":"b"},{"id":"b","type":"create_task"}]})).is_ok()); }
    #[test] fn wf_dangling() { assert!(validate_workflow(&json!({"steps":[{"id":"a","type":"send_email","next":"zz"}]})).is_err()); }
    #[test] fn wf_unknown_type() { assert!(validate_workflow(&json!({"steps":[{"id":"a","type":"rm_rf"}]})).is_err()); }
    #[test] fn wf_ai_requires_auth() { assert!(validate_workflow(&json!({"steps":[{"id":"a","type":"ai_action","config":{}}]})).is_err()); assert!(validate_workflow(&json!({"steps":[{"id":"a","type":"ai_action","config":{"authorised":true}}]})).is_ok()); }
    #[test] fn wf_empty() { assert!(validate_workflow(&json!({"steps":[]})).is_err()); }
    #[test] fn wf_duplicate_ids() { assert!(validate_workflow(&json!({"steps":[{"id":"a","type":"delay"},{"id":"a","type":"delay"}]})).is_err()); }
}
