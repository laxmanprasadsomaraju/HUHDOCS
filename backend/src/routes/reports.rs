//! Reporting engine. Datasets, dimensions and measures are whitelisted SQL expressions
//! (no user SQL is ever interpolated); filter values are always bound parameters.
//! Every KPI carries its definition: calculation, numerator, denominator, date scope.
use super::*;
use crate::auth::Auth;
use axum::{extract::{Path, Query, State}, http::{header, StatusCode}, response::{IntoResponse, Response}, routing::{get, post}};
use std::collections::HashMap;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/reports/kpis", get(kpis))
        .route("/reports/schema", get(schema))
        .route("/reports/run", post(run))
        .route("/reports/drilldown", post(drilldown))
        .route("/reports/export", post(export))
        .route("/reports/validate", get(validate))
        .route("/reports/saved", get(list_saved).post(save))
        .route("/reports/saved/{id}/send", post(send_saved))
        .route("/dashboards", get(list_dashboards).post(create_dashboard))
        .route("/dashboards/{id}", get(get_dashboard).put(update_dashboard).delete(delete_dashboard))
        .route("/dashboards/{id}/data", get(dashboard_data))
}

pub struct Dataset { pub name: &'static str, pub from: &'static str, pub date: &'static str, pub dims: &'static [(&'static str, &'static str)], pub measures: &'static [(&'static str, &'static str)], pub rows: &'static str }

pub const DATASETS: &[Dataset] = &[
    Dataset { name: "documents", from: "documents d LEFT JOIN users u ON u.id=d.owner_id", date: "d.created_at",
        dims: &[("status", "d.status"), ("kind", "d.kind"), ("owner", "coalesce(u.name,'—')"), ("month", "to_char(d.created_at,'YYYY-MM')"), ("week", "to_char(date_trunc('week', d.created_at),'YYYY-MM-DD')"), ("day", "to_char(d.created_at,'YYYY-MM-DD')")],
        measures: &[("count", "count(*)"), ("completed", "count(*) FILTER (WHERE d.status='completed')"), ("sent", "count(*) FILTER (WHERE d.sent_at IS NOT NULL)"), ("avg_hours_to_sign", "round(avg(extract(epoch FROM d.completed_at - d.sent_at)/3600)::numeric, 2)")],
        rows: "d.id, d.title, d.status, d.kind, d.created_at, d.sent_at, d.completed_at, u.name AS owner" },
    Dataset { name: "quotes", from: "quotes q LEFT JOIN companies c ON c.id=q.company_id LEFT JOIN users u ON u.id=q.owner_id", date: "q.created_at",
        dims: &[("status", "q.status"), ("customer", "coalesce(c.name,'—')"), ("rep", "coalesce(u.name,'—')"), ("currency", "q.currency"), ("month", "to_char(q.created_at,'YYYY-MM')")],
        measures: &[("count", "count(*)"), ("tcv", "coalesce(sum((q.totals->>'tcv')::numeric),0)"), ("mrr", "coalesce(sum((q.totals->>'mrr')::numeric),0)"), ("acv", "coalesce(sum((q.totals->>'acv')::numeric),0)"),
            ("discount", "coalesce(sum((q.totals->>'discount_total')::numeric),0)"), ("avg_discount_pct", "round(avg((q.totals->>'effective_discount_pct')::numeric),2)"), ("avg_margin_pct", "round(avg((q.totals->>'gross_margin_pct')::numeric),2)")],
        rows: "q.id, q.number, q.version, q.status, c.name AS customer, u.name AS rep, q.totals->>'tcv' AS tcv, q.totals->>'effective_discount_pct' AS discount_pct, q.created_at" },
    Dataset { name: "quote_lines", from: "quotes q CROSS JOIN LATERAL jsonb_array_elements(q.totals->'lines') l LEFT JOIN companies c ON c.id=q.company_id LEFT JOIN users u ON u.id=q.owner_id", date: "q.created_at",
        dims: &[("product", "l->>'name'"), ("sku", "l->>'sku'"), ("charge_type", "l->>'charge_type'"), ("customer", "coalesce(c.name,'—')"), ("rep", "coalesce(u.name,'—')"), ("status", "q.status"), ("month", "to_char(q.created_at,'YYYY-MM')")],
        measures: &[("revenue", "coalesce(sum((l->>'net_ex_tax')::numeric),0)"), ("quantity", "coalesce(sum((l->>'quantity')::numeric),0)"), ("discount", "coalesce(sum((l->>'line_discount')::numeric + (l->>'quote_discount')::numeric),0)"), ("lines", "count(*)")],
        rows: "q.number, l->>'sku' AS sku, l->>'name' AS product, l->>'quantity' AS quantity, l->>'net_ex_tax' AS revenue, q.status, c.name AS customer" },
    Dataset { name: "contracts", from: "contracts k LEFT JOIN companies c ON c.id=k.counterparty_company_id", date: "k.created_at",
        dims: &[("status", "k.status"), ("category", "k.category"), ("counterparty", "coalesce(c.name,'—')"), ("expiry_month", "to_char(k.expiration_date,'YYYY-MM')"), ("auto_renew", "k.auto_renew::text")],
        measures: &[("count", "count(*)"), ("value", "coalesce(sum(k.value),0)"), ("expiring_90d", "count(*) FILTER (WHERE k.expiration_date BETWEEN current_date AND current_date + 90)")],
        rows: "k.id, k.title, k.status, k.category, c.name AS counterparty, k.value, k.expiration_date, k.auto_renew" },
    Dataset { name: "payments", from: "payments p LEFT JOIN quotes q ON q.id=p.quote_id LEFT JOIN companies c ON c.id=q.company_id", date: "p.created_at",
        dims: &[("status", "p.status"), ("provider", "p.provider"), ("currency", "p.currency"), ("customer", "coalesce(c.name,'—')"), ("month", "to_char(p.created_at,'YYYY-MM')")],
        measures: &[("count", "count(*)"), ("amount", "coalesce(sum(p.amount),0)"), ("succeeded_amount", "coalesce(sum(p.amount) FILTER (WHERE p.status='succeeded'),0)"), ("outstanding_amount", "coalesce(sum(p.amount) FILTER (WHERE p.status='pending'),0)")],
        rows: "p.id, p.provider, p.provider_ref, p.amount, p.currency, p.status, p.created_at" },
    Dataset { name: "workflow_runs", from: "workflow_runs r JOIN workflows w ON w.id=r.workflow_id", date: "r.created_at",
        dims: &[("workflow", "w.name"), ("status", "r.status"), ("test_mode", "r.test_mode::text"), ("day", "to_char(r.created_at,'YYYY-MM-DD')")],
        measures: &[("runs", "count(*)"), ("succeeded", "count(*) FILTER (WHERE r.status='succeeded')"), ("failed", "count(*) FILTER (WHERE r.status='failed')")],
        rows: "r.id, w.name AS workflow, r.status, r.error, r.attempts, r.created_at" },
    Dataset { name: "users", from: "memberships m JOIN users u ON u.id=m.user_id LEFT JOIN LATERAL (SELECT count(*) AS docs, count(*) FILTER (WHERE x.status='completed') AS done FROM documents x WHERE x.org_id=m.org_id AND x.owner_id=m.user_id AND x.deleted_at IS NULL) dd ON true", date: "m.created_at",
        dims: &[("user", "u.name"), ("role", "m.role"), ("mfa", "u.mfa_enabled::text"), ("month_joined", "to_char(m.created_at,'YYYY-MM')")],
        measures: &[("users", "count(*)"), ("documents_owned", "coalesce(sum(dd.docs),0)"), ("documents_completed", "coalesce(sum(dd.done),0)")],
        rows: "u.name, u.email, m.role, u.mfa_enabled, m.created_at, dd.docs AS documents_owned" },
    Dataset { name: "integrations", from: "connector_sync_logs l JOIN connectors c ON c.id=l.connector_id", date: "l.created_at",
        dims: &[("provider", "c.provider"), ("direction", "l.direction"), ("status", "l.status"), ("day", "to_char(l.created_at,'YYYY-MM-DD')")],
        measures: &[("syncs", "count(*)"), ("failed", "count(*) FILTER (WHERE l.status='failed')"), ("attempts", "coalesce(sum(l.attempts),0)")],
        rows: "c.provider, l.direction, l.status, l.attempts, l.message, l.created_at" },
    Dataset { name: "activity", from: "activity_events e LEFT JOIN documents d ON d.id=e.document_id", date: "e.occurred_at",
        dims: &[("kind", "e.kind"), ("document", "coalesce(d.title,'—')"), ("page", "e.page::text"), ("day", "to_char(e.occurred_at,'YYYY-MM-DD')")],
        measures: &[("events", "count(*)"), ("unique_documents", "count(DISTINCT e.document_id)"), ("unique_recipients", "count(DISTINCT e.recipient_id)"), ("total_view_seconds", "coalesce(sum(e.duration_ms),0)/1000")],
        rows: "e.id, e.kind, d.title, e.page, e.duration_ms, e.occurred_at" },
];

fn org_col(ds: &Dataset) -> &'static str { match ds.name { "documents" => "d.org_id", "quotes" | "quote_lines" => "q.org_id", "contracts" => "k.org_id", "payments" => "p.org_id", "workflow_runs" => "r.org_id", "users" => "m.org_id", "integrations" => "l.org_id", _ => "e.org_id" } }

pub fn resolve_range(body: &Value) -> Result<(chrono::DateTime<chrono::Utc>, chrono::DateTime<chrono::Utc>), String> {
    let now = chrono::Utc::now();
    if let Some(rel) = body.get("relative").and_then(|r| r.as_str()) {
        let days = match rel { "today" => 0, "last_7_days" => 7, "last_30_days" => 30, "last_90_days" => 90, "last_365_days" => 365, "all_time" => 36500,
            "this_month" => return Ok((now.date_naive().with_day(1).unwrap().and_hms_opt(0, 0, 0).unwrap().and_utc(), now)), _ => return Err(format!("unknown relative range '{rel}'")) };
        let start = (now - chrono::Duration::days(days)).date_naive().and_hms_opt(0, 0, 0).unwrap().and_utc();
        return Ok((start, now));
    }
    let p = |k: &str, d: chrono::DateTime<chrono::Utc>| -> Result<chrono::DateTime<chrono::Utc>, String> { match body.get(k).and_then(|x| x.as_str()) { None => Ok(d), Some(s) => chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").map(|n| n.and_hms_opt(0, 0, 0).unwrap().and_utc()).or_else(|_| s.parse()).map_err(|_| format!("invalid {k}")) } };
    let from = p("date_from", now - chrono::Duration::days(36500))?;
    let mut to = p("date_to", now)?;
    if body.get("date_to").and_then(|x| x.as_str()).map(|s| s.len() == 10).unwrap_or(false) { to += chrono::Duration::days(1); } // inclusive end date
    if from > to { return Err("date_from must be before date_to".into()); }
    Ok((from, to))
}
use chrono::Datelike;

/// Builds the SQL for a report request. Returns (sql, text binds after $1=org,$2=from,$3=to).
pub fn build(ds: &Dataset, body: &Value, mode: &str) -> Result<(String, Vec<String>, Vec<String>, Vec<String>), String> {
    let group_by: Vec<String> = body.get("group_by").and_then(|g| g.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    let metrics: Vec<String> = body.get("metrics").and_then(|g| g.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_else(|| vec![ds.measures[0].0.to_string()]);
    if group_by.len() > 3 { return Err("at most 3 group_by dimensions".into()); }
    let dim = |k: &str| ds.dims.iter().find(|(n, _)| *n == k).map(|(_, e)| *e).ok_or(format!("unknown dimension '{k}' for {}", ds.name));
    let mea = |k: &str| ds.measures.iter().find(|(n, _)| *n == k).map(|(_, e)| *e).ok_or(format!("unknown measure '{k}' for {}", ds.name));
    let mut where_ = format!("{} = $1 AND {} >= $2 AND {} < $3", org_col(ds), ds.date, ds.date);
    if ds.name == "documents" { where_.push_str(" AND d.deleted_at IS NULL"); }
    let mut binds = vec![];
    let mut filters: Vec<Value> = body.get("filters").and_then(|f| f.as_array()).cloned().unwrap_or_default();
    if let Some(dd) = body.get("drill").and_then(|d| d.as_object()) { for (k, v) in dd { filters.push(json!({"field": k, "op": "eq", "value": v.as_str().map(String::from).unwrap_or(v.to_string())})); } }
    for f in &filters {
        let e = dim(f["field"].as_str().unwrap_or(""))?;
        let v = f["value"].as_str().map(String::from).unwrap_or_else(|| f["value"].to_string());
        binds.push(v);
        let n = binds.len() + 3;
        where_.push_str(&match f["op"].as_str().unwrap_or("eq") {
            "eq" => format!(" AND ({e})::text = ${n}"), "neq" => format!(" AND ({e})::text <> ${n}"),
            "contains" => format!(" AND ({e})::text ILIKE '%' || ${n} || '%'"), "in" => format!(" AND ({e})::text = ANY(string_to_array(${n}, ','))"),
            o => return Err(format!("unsupported filter op '{o}'")) });
    }
    if let Some(tree) = body.get("filter").filter(|f| !f.is_null()) {
        let dimf = |k: &str| dim(k).map(String::from);
        let off = binds.len() + 3;
        let mut extra = vec![];
        let sql = crate::reportexpr::compile_filter(tree, &dimf, &mut extra, off)?;
        binds.extend(extra);
        where_.push_str(&format!(" AND {sql}"));
    }
    if mode == "rows" { return Ok((format!("SELECT {} FROM {} WHERE {where_} ORDER BY {} DESC LIMIT 500", ds.rows, ds.from, ds.date), binds, group_by, metrics)); }
    let mut sel = vec![]; let mut grp = vec![];
    for g in &group_by { let e = dim(g)?; sel.push(format!("{e} AS \"{g}\"")); grp.push(e.to_string()); }
    for m in &metrics { sel.push(format!("{} AS \"{m}\"", mea(m)?)); }
    let mut metrics = metrics;
    for c in body.get("calculated").and_then(|c| c.as_array()).cloned().unwrap_or_default().iter().take(10) {
        let name = c.get("name").and_then(|n| n.as_str()).ok_or("calculated field needs a name")?;
        if !regex::Regex::new(r"^[a-z][a-z0-9_]{0,40}$").unwrap().is_match(name) || mea(name).is_ok() { return Err(format!("invalid calculated field name '{name}'")); }
        let e = crate::reportexpr::parse_formula(c.get("formula").and_then(|f| f.as_str()).unwrap_or("")).map_err(|e| format!("{name}: {e}"))?;
        let meaf = |k: &str| mea(k).map(String::from);
        sel.push(format!("round({}, 4) AS \"{name}\"", crate::reportexpr::formula_sql(&e, &meaf).map_err(|e| format!("{name}: {e}"))?));
        metrics.push(name.to_string());
    }
    let gsql = if grp.is_empty() { String::new() } else { format!(" GROUP BY {}", grp.join(", ")) };
    let order = if grp.is_empty() { String::new() } else if group_by.iter().any(|g| g.contains("month") || g == "day" || g == "week") { format!(" ORDER BY {}", grp.join(", ")) } else { match metrics.first().and_then(|m| mea(m).ok()) { Some(e) => format!(" ORDER BY {e} DESC"), None => format!(" ORDER BY {}", grp.join(", ")) } };
    Ok((format!("SELECT {} FROM {} WHERE {where_}{gsql}{order} LIMIT 1000", sel.join(", "), ds.from), binds, group_by, metrics))
}

async fn exec(st: &AppState, org: Uuid, body: &Value, mode: &str) -> AppResult<(Value, Vec<String>, Vec<String>)> {
    let name = req_s(body, "dataset")?;
    let ds = DATASETS.iter().find(|d| d.name == name).ok_or(AppError::BadRequest(format!("unknown dataset '{name}'")))?;
    let (from, to) = resolve_range(body).map_err(AppError::BadRequest)?;
    let (sql, binds, g, m) = build(ds, body, mode).map_err(AppError::BadRequest)?;
    let wrapped = list_sql(&sql);
    let mut q = sqlx::query_scalar::<_, Value>(&wrapped).bind(org).bind(from).bind(to);
    for b in &binds { q = q.bind(b); }
    Ok((q.fetch_one(&st.pool).await?, g, m))
}

async fn schema() -> Json<Value> {
    Json(json!(DATASETS.iter().map(|d| json!({"dataset": d.name, "dimensions": d.dims.iter().map(|x| x.0).collect::<Vec<_>>(), "measures": d.measures.iter().map(|x| x.0).collect::<Vec<_>>()})).collect::<Vec<_>>()))
}

async fn run(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("reports")?;
    let (rows, g, m) = exec(&st, a.org_id, &b, "agg").await?;
    // Pivot: when 2 dimensions are grouped, also return a matrix (rows=dim1, cols=dim2, first metric).
    let pivot = if g.len() == 2 {
        let mut cols: Vec<String> = vec![]; let mut map: std::collections::BTreeMap<String, serde_json::Map<String, Value>> = Default::default();
        for r in rows.as_array().cloned().unwrap_or_default() {
            let rk = r[&g[0]].as_str().map(String::from).unwrap_or(r[&g[0]].to_string()); let ck = r[&g[1]].as_str().map(String::from).unwrap_or(r[&g[1]].to_string());
            if !cols.contains(&ck) { cols.push(ck.clone()); }
            map.entry(rk).or_default().insert(ck, r[&m[0]].clone());
        }
        json!({"rows_dimension": g[0], "columns_dimension": g[1], "metric": m[0], "columns": cols, "data": map})
    } else { Value::Null };
    let calc: Vec<String> = b.get("calculated").and_then(|c| c.as_array()).map(|a| a.iter().filter_map(|x| x["name"].as_str().map(String::from)).collect()).unwrap_or_default();
    let totals: serde_json::Map<String, Value> = m.iter().filter(|k| !k.starts_with("avg") && !calc.contains(k)).map(|k| { let s: f64 = rows.as_array().map(|a| a.iter().filter_map(|r| r[k].as_f64().or_else(|| r[k].as_str().and_then(|x| x.parse().ok()))).sum()).unwrap_or(0.0); (k.clone(), json!((s * 100.0).round() / 100.0)) }).collect();
    Ok(Json(json!({"rows": rows, "group_by": g, "metrics": m, "pivot": pivot, "totals": totals, "note": "Totals of grouped rows are display sums; averages are not summed."})))
}

async fn drilldown(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("reports")?;
    let (rows, _, _) = exec(&st, a.org_id, &b, "rows").await?;
    Ok(Json(json!({"rows": rows, "limit": 500})))
}

fn cell(v: &Value) -> String { match v { Value::String(s) => s.clone(), Value::Null => String::new(), o => o.to_string() } }

async fn export(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Response> {
    a.require("reports")?;
    let mode = if b.get("drill").is_some() || b.get("rows").and_then(|r| r.as_bool()) == Some(true) { "rows" } else { "agg" };
    let (rows, _, _) = exec(&st, a.org_id, &b, mode).await?;
    let rows = rows.as_array().cloned().unwrap_or_default();
    let headers: Vec<String> = rows.first().and_then(|r| r.as_object()).map(|o| o.keys().cloned().collect()).unwrap_or_default();
    let format = s(&b, "format").unwrap_or_else(|| "csv".into());
    if format == "xlsx" {
        let mut wb = rust_xlsxwriter::Workbook::new();
        let ws = wb.add_worksheet();
        let bold = rust_xlsxwriter::Format::new().set_bold();
        for (c, h) in headers.iter().enumerate() { ws.write_string_with_format(0, c as u16, h, &bold).map_err(|e| anyhow::anyhow!(e.to_string()))?; }
        for (r, row) in rows.iter().enumerate() { for (c, h) in headers.iter().enumerate() {
            let v = &row[h];
            if let Some(n) = v.as_f64() { ws.write_number(r as u32 + 1, c as u16, n).map_err(|e| anyhow::anyhow!(e.to_string()))?; } else { ws.write_string(r as u32 + 1, c as u16, sanitize(&cell(v))).map_err(|e| anyhow::anyhow!(e.to_string()))?; }
        } }
        let buf = wb.save_to_buffer().map_err(|e| anyhow::anyhow!(e.to_string()))?;
        return Ok(([(header::CONTENT_TYPE, "application/vnd.openxmlformats-officedocument.spreadsheetml.sheet"), (header::CONTENT_DISPOSITION, "attachment; filename=\"report.xlsx\"")], buf).into_response());
    }
    let csv = to_csv(&headers, &rows);
    Ok(([(header::CONTENT_TYPE, "text/csv; charset=utf-8"), (header::CONTENT_DISPOSITION, "attachment; filename=\"report.csv\"")], csv).into_response())
}

/// CSV/formula-injection safe: cells starting with = + - @ are prefixed with a quote.
pub fn sanitize(s: &str) -> String { if s.starts_with(['=', '+', '-', '@', '\t', '\r']) && s.parse::<f64>().is_err() { format!("'{s}") } else { s.to_string() } }

pub fn to_csv(headers: &[String], rows: &[Value]) -> String {
    let mut w = csv::Writer::from_writer(vec![]);
    let _ = w.write_record(headers);
    for r in rows { let _ = w.write_record(headers.iter().map(|h| sanitize(&cell(&r[h])))); }
    String::from_utf8(w.into_inner().unwrap_or_default()).unwrap_or_default()
}

async fn kpis(State(st): State<AppState>, a: Auth, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("reports")?;
    let body = json!({"relative": q.get("relative").cloned().unwrap_or_else(|| "last_30_days".into()), "date_from": q.get("date_from"), "date_to": q.get("date_to")});
    let body = if q.contains_key("date_from") { json!({"date_from": q.get("date_from"), "date_to": q.get("date_to")}) } else { body };
    let (from, to) = resolve_range(&body).map_err(AppError::BadRequest)?;
    let v: Value = sqlx::query_scalar(&one_sql("SELECT
        (SELECT count(*) FROM documents WHERE org_id=$1 AND deleted_at IS NULL AND created_at>=$2 AND created_at<$3) AS documents_created,
        (SELECT count(*) FROM documents WHERE org_id=$1 AND sent_at>=$2 AND sent_at<$3) AS documents_sent,
        (SELECT count(DISTINCT document_id) FROM activity_events WHERE org_id=$1 AND kind='viewed' AND occurred_at>=$2 AND occurred_at<$3) AS documents_viewed,
        (SELECT count(*) FROM documents WHERE org_id=$1 AND status='completed' AND completed_at>=$2 AND completed_at<$3) AS documents_completed,
        (SELECT count(*) FROM documents WHERE org_id=$1 AND sent_at>=$2 AND sent_at<$3 AND status='completed') AS sent_and_completed,
        (SELECT round(avg(extract(epoch FROM completed_at - sent_at)/3600)::numeric,2) FROM documents WHERE org_id=$1 AND status='completed' AND completed_at>=$2 AND completed_at<$3) AS avg_hours_to_signature,
        (SELECT round(avg(extract(epoch FROM decided_at - created_at)/3600)::numeric,2) FROM approvals WHERE org_id=$1 AND decided_at>=$2 AND decided_at<$3) AS avg_approval_hours,
        (SELECT count(*) FROM quotes WHERE org_id=$1 AND status='accepted' AND updated_at>=$2 AND updated_at<$3) AS quotes_accepted,
        (SELECT count(*) FROM quotes WHERE org_id=$1 AND status IN ('accepted','declined','sent') AND updated_at>=$2 AND updated_at<$3) AS quotes_decided_or_open,
        (SELECT coalesce(sum((totals->>'tcv')::numeric),0) FROM quotes WHERE org_id=$1 AND status='accepted' AND updated_at>=$2 AND updated_at<$3) AS won_tcv,
        (SELECT coalesce(sum(amount),0) FROM payments WHERE org_id=$1 AND status='succeeded' AND created_at>=$2 AND created_at<$3) AS payments_received,
        (SELECT coalesce(sum(amount),0) FROM payments WHERE org_id=$1 AND status='pending') AS outstanding_payments,
        (SELECT count(*) FROM contracts WHERE org_id=$1 AND status IN ('active','expiring') AND expiration_date BETWEEN current_date AND current_date + 90) AS contracts_expiring_90d,
        (SELECT count(*) FROM workflow_runs WHERE org_id=$1 AND NOT test_mode AND status='succeeded' AND created_at>=$2 AND created_at<$3) AS workflow_succeeded,
        (SELECT count(*) FROM workflow_runs WHERE org_id=$1 AND NOT test_mode AND status='failed' AND created_at>=$2 AND created_at<$3) AS workflow_failed")).bind(a.org_id).bind(from).bind(to).fetch_one(&st.pool).await?;
    let ratio = |n: &str, d: &str| -> Value { let (n, d) = (v[n].as_f64().unwrap_or(0.0), v[d].as_f64().unwrap_or(0.0)); if d == 0.0 { Value::Null } else { json!(((n / d) * 10000.0).round() / 100.0) } };
    let wf_total = v["workflow_succeeded"].as_f64().unwrap_or(0.0) + v["workflow_failed"].as_f64().unwrap_or(0.0);
    // One range scan per series (index on (org_id, created_at) / (org_id, completed_at)) instead of
    // a correlated sub-query per day; previously ~1.3 s at 100k documents.
    let series: Value = sqlx::query_scalar(&list_sql("WITH days AS (SELECT generate_series(date_trunc('day', greatest($2, now() - interval '89 days')), date_trunc('day', $3 - interval '1 second'), interval '1 day') AS day),
        c AS (SELECT date_trunc('day', created_at) AS day, count(*) AS n FROM documents WHERE org_id=$1 AND created_at >= (SELECT min(day) FROM days) AND created_at < $3 GROUP BY 1),
        k AS (SELECT date_trunc('day', completed_at) AS day, count(*) AS n FROM documents WHERE org_id=$1 AND completed_at >= (SELECT min(day) FROM days) AND completed_at < $3 GROUP BY 1)
        SELECT to_char(days.day,'YYYY-MM-DD') AS day, coalesce(c.n,0) AS created, coalesce(k.n,0) AS completed FROM days LEFT JOIN c USING (day) LEFT JOIN k USING (day) ORDER BY days.day")).bind(a.org_id).bind(from).bind(to).fetch_one(&st.pool).await?;
    Ok(Json(json!({
        "range": {"from": from, "to": to}, "values": v,
        "conversion_rate_pct": ratio("sent_and_completed", "documents_sent"),
        "quote_acceptance_rate_pct": ratio("quotes_accepted", "quotes_decided_or_open"),
        "workflow_success_rate_pct": if wf_total == 0.0 { Value::Null } else { json!(((v["workflow_succeeded"].as_f64().unwrap_or(0.0) / wf_total) * 10000.0).round() / 100.0) },
        "series": series,
        "definitions": [
            {"kpi":"documents_created","calculation":"count of documents (not purged/trashed) with created_at in range","date_scope":"created_at"},
            {"kpi":"documents_sent","calculation":"count of documents with sent_at in range","date_scope":"sent_at"},
            {"kpi":"documents_viewed","calculation":"distinct documents with ≥1 observed recipient 'viewed' event in range (observed, not estimated)","date_scope":"activity occurred_at"},
            {"kpi":"documents_completed","calculation":"documents whose status is completed and completed_at is in range","date_scope":"completed_at"},
            {"kpi":"conversion_rate_pct","calculation":"sent_and_completed ÷ documents_sent × 100","numerator":"documents sent in range that are now completed","denominator":"documents sent in range","date_scope":"sent_at"},
            {"kpi":"avg_hours_to_signature","calculation":"mean(completed_at − sent_at) in hours","denominator":"documents completed in range","date_scope":"completed_at"},
            {"kpi":"avg_approval_hours","calculation":"mean(decided_at − created_at) of approvals","denominator":"approvals decided in range","date_scope":"decided_at"},
            {"kpi":"quote_acceptance_rate_pct","calculation":"accepted ÷ (accepted + declined + sent) × 100","denominator":"quotes in those statuses last updated in range","date_scope":"quote updated_at"},
            {"kpi":"won_tcv","calculation":"Σ engine TCV of accepted quotes (ex-tax)","date_scope":"quote updated_at"},
            {"kpi":"payments_received","calculation":"Σ amount of succeeded payments","date_scope":"payment created_at"},
            {"kpi":"outstanding_payments","calculation":"Σ amount of pending payments","date_scope":"all time"},
            {"kpi":"workflow_success_rate_pct","calculation":"succeeded ÷ (succeeded + failed) × 100, excluding test-mode runs","date_scope":"run created_at"}
        ]
    })))
}

/// Cross-checks report engine output against direct table counts.
async fn validate(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("reports")?;
    let mut checks = vec![];
    let (r, _, _) = exec(&st, a.org_id, &json!({"dataset":"documents","metrics":["count"],"group_by":["status"],"relative":"all_time"}), "agg").await?;
    let report_sum: i64 = r.as_array().map(|a| a.iter().map(|x| x["count"].as_i64().unwrap_or(0)).sum()).unwrap_or(0);
    let direct: i64 = sqlx::query_scalar("SELECT count(*) FROM documents WHERE org_id=$1 AND deleted_at IS NULL AND created_at >= now() - interval '36500 days'").bind(a.org_id).fetch_one(&st.pool).await?;
    checks.push(json!({"check":"documents by status sums to document count","report": report_sum, "database": direct, "ok": report_sum == direct}));
    let (r, _, _) = exec(&st, a.org_id, &json!({"dataset":"quote_lines","metrics":["revenue"],"group_by":["product"],"relative":"all_time"}), "agg").await?;
    let rev: rust_decimal::Decimal = r.as_array().map(|a| a.iter().map(|x| x["revenue"].to_string().trim_matches('"').parse::<rust_decimal::Decimal>().unwrap_or_default()).sum()).unwrap_or_default();
    let direct: rust_decimal::Decimal = sqlx::query_scalar("SELECT coalesce(sum((totals->>'net_total')::numeric),0) FROM quotes WHERE org_id=$1").bind(a.org_id).fetch_one(&st.pool).await?;
    checks.push(json!({"check":"revenue by product equals Σ quote net totals","report": rev, "database": direct, "ok": rev == direct}));
    Ok(Json(json!({"valid": checks.iter().all(|c| c["ok"] == true), "checks": checks})))
}

async fn list_saved(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("reports")?;
    Ok(Json(sqlx::query_scalar(&list_sql(&format!("SELECT * FROM saved_reports r WHERE org_id=$1 AND {} ORDER BY created_at DESC", VISIBLE))).bind(a.org_id).bind(a.user_id).bind(&a.role).fetch_one(&st.pool).await?))
}

/// Row-level visibility for shared report objects ($2 = user id, $3 = role). Admins see all.
const VISIBLE: &str = "(r.visibility='org' OR r.created_by=$2 OR (r.visibility='roles' AND $3 = ANY(r.shared_roles)) OR $3 IN ('owner','admin'))";

fn sharing(b: &Value) -> AppResult<(String, Vec<String>)> {
    let v = s(b, "visibility").unwrap_or_else(|| "org".into());
    if !["private", "org", "roles"].contains(&v.as_str()) { return Err(AppError::BadRequest("visibility must be private, org or roles".into())); }
    let roles: Vec<String> = b.get("shared_roles").and_then(|r| r.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    if roles.iter().any(|r| !["owner", "admin", "manager", "member", "viewer"].contains(&r.as_str())) { return Err(AppError::BadRequest("unknown role in shared_roles".into())); }
    Ok((v, roles))
}

fn validate_widgets(w: &Value) -> AppResult<()> {
    let arr = w.as_array().ok_or(AppError::BadRequest("widgets must be an array".into()))?;
    if arr.len() > 24 { return Err(AppError::BadRequest("at most 24 widgets".into())); }
    for (i, x) in arr.iter().enumerate() {
        let chart = x["chart"].as_str().unwrap_or("table");
        if !["table", "bar", "line", "pie", "kpi", "pivot"].contains(&chart) { return Err(AppError::BadRequest(format!("widget {}: unknown chart '{chart}'", i + 1))); }
        let def = &x["definition"];
        let ds = DATASETS.iter().find(|d| Some(d.name) == def["dataset"].as_str()).ok_or(AppError::BadRequest(format!("widget {}: unknown dataset", i + 1)))?;
        build(ds, def, "agg").map_err(|e| AppError::BadRequest(format!("widget {}: {e}", i + 1)))?;
    }
    Ok(())
}

async fn list_dashboards(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("reports")?;
    Ok(Json(sqlx::query_scalar(&list_sql(&format!("SELECT id, name, visibility, shared_roles, jsonb_array_length(widgets) AS widgets, created_by, updated_at FROM dashboards r WHERE org_id=$1 AND {VISIBLE} ORDER BY name"))).bind(a.org_id).bind(a.user_id).bind(&a.role).fetch_one(&st.pool).await?))
}
async fn create_dashboard(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("reports")?;
    let w = b.get("widgets").cloned().unwrap_or(json!([])); validate_widgets(&w)?; let (v, roles) = sharing(&b)?;
    let id: Uuid = sqlx::query_scalar("INSERT INTO dashboards (org_id, name, widgets, visibility, shared_roles, created_by) VALUES ($1,$2,$3,$4,$5,$6) RETURNING id").bind(a.org_id).bind(req_s(&b, "name")?).bind(&w).bind(v).bind(roles).bind(a.user_id).fetch_one(&st.pool).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id}))))
}
async fn load_dashboard(st: &AppState, a: &Auth, id: Uuid) -> AppResult<Value> {
    let d: Option<Value> = sqlx::query_scalar(&one_sql(&format!("SELECT * FROM dashboards r WHERE id=$4 AND org_id=$1 AND {VISIBLE}"))).bind(a.org_id).bind(a.user_id).bind(&a.role).bind(id).fetch_optional(&st.pool).await?;
    d.ok_or(AppError::NotFound)
}
async fn get_dashboard(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> { a.require("reports")?; Ok(Json(load_dashboard(&st, &a, id).await?)) }
async fn update_dashboard(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("reports")?;
    let d = load_dashboard(&st, &a, id).await?;
    if d["created_by"].as_str() != Some(&a.user_id.to_string()) && !["owner", "admin"].contains(&a.role.as_str()) { return Err(AppError::Forbidden("only the creator or an admin can change this dashboard".into())); }
    if let Some(w) = b.get("widgets") { validate_widgets(w)?; }
    let (v, roles) = if b.get("visibility").is_some() { let x = sharing(&b)?; (Some(x.0), Some(x.1)) } else { (None, None) };
    sqlx::query("UPDATE dashboards SET name=coalesce($3,name), widgets=coalesce($4,widgets), visibility=coalesce($5,visibility), shared_roles=coalesce($6,shared_roles), updated_at=now() WHERE id=$1 AND org_id=$2")
        .bind(id).bind(a.org_id).bind(s(&b, "name")).bind(b.get("widgets")).bind(v).bind(roles).execute(&st.pool).await?;
    Ok(Json(json!({"id": id})))
}
async fn delete_dashboard(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    a.require("reports")?;
    let d = load_dashboard(&st, &a, id).await?;
    if d["created_by"].as_str() != Some(&a.user_id.to_string()) && !["owner", "admin"].contains(&a.role.as_str()) { return Err(AppError::Forbidden("only the creator or an admin can delete this dashboard".into())); }
    sqlx::query("DELETE FROM dashboards WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).execute(&st.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}
/// Runs every widget's report (same engine and tenant scope as /reports/run).
async fn dashboard_data(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("reports")?;
    let d = load_dashboard(&st, &a, id).await?;
    let mut out = vec![];
    for w in d["widgets"].as_array().cloned().unwrap_or_default() {
        match exec(&st, a.org_id, &w["definition"], "agg").await {
            Ok((rows, g, m)) => out.push(json!({"title": w["title"], "chart": w["chart"], "rows": rows, "group_by": g, "metrics": m})),
            Err(e) => out.push(json!({"title": w["title"], "chart": w["chart"], "error": e.to_string()})),
        }
    }
    Ok(Json(json!({"id": id, "name": d["name"], "widgets": out, "generated_at": chrono::Utc::now()})))
}
async fn save(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("reports")?;
    let def = b.get("definition").cloned().ok_or(AppError::BadRequest("definition required".into()))?;
    let ds = DATASETS.iter().find(|d| Some(d.name) == def["dataset"].as_str()).ok_or(AppError::BadRequest("unknown dataset".into()))?;
    build(ds, &def, "agg").map_err(AppError::BadRequest)?;
    let recips: Vec<String> = b.get("recipients").and_then(|r| r.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).filter(|e| valid_email(e)).collect()).unwrap_or_default();
    let (vis, roles) = sharing(&b)?;
    let id: Uuid = sqlx::query_scalar("INSERT INTO saved_reports (org_id, name, definition, schedule, recipients, created_by, visibility, shared_roles) VALUES ($1,$2,$3,$4,$5,$6,$7,$8) RETURNING id")
        .bind(a.org_id).bind(req_s(&b, "name")?).bind(&def).bind(s(&b, "schedule")).bind(&recips).bind(a.user_id).bind(vis).bind(roles).fetch_one(&st.pool).await.map_err(|_| AppError::BadRequest("invalid schedule".into()))?;
    Ok((StatusCode::CREATED, Json(json!({"id": id}))))
}
pub async fn send_report(st: &AppState, org: Uuid, id: Uuid) -> AppResult<usize> {
    let r: Option<(String, Value, Vec<String>)> = sqlx::query_as("SELECT name, definition, recipients FROM saved_reports WHERE id=$1 AND org_id=$2").bind(id).bind(org).fetch_optional(&st.pool).await?;
    let (name, def, recips) = r.ok_or(AppError::NotFound)?;
    let (rows, _, _) = exec(st, org, &def, "agg").await?;
    let rows = rows.as_array().cloned().unwrap_or_default();
    let headers: Vec<String> = rows.first().and_then(|r| r.as_object()).map(|o| o.keys().cloned().collect()).unwrap_or_default();
    let csv = to_csv(&headers, &rows);
    for e in &recips { email(&st.pool, Some(org), e, &format!("Scheduled report: {name}"), &format!("{name}\n\n{csv}")).await?; }
    sqlx::query("UPDATE saved_reports SET last_sent_at=now() WHERE id=$1").bind(id).execute(&st.pool).await?;
    Ok(recips.len())
}
async fn send_saved(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("reports")?;
    Ok(Json(json!({"sent_to": send_report(&st, a.org_id, id).await?})))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn ds(n: &str) -> &'static Dataset { DATASETS.iter().find(|d| d.name == n).unwrap() }
    #[test] fn builds_grouped() { let (sql, b, g, m) = build(ds("documents"), &json!({"metrics":["count"],"group_by":["status"]}), "agg").unwrap(); assert!(sql.contains("GROUP BY d.status")); assert!(b.is_empty()); assert_eq!(g, vec!["status"]); assert_eq!(m, vec!["count"]); }
    #[test] fn rejects_unknown_dimension() { assert!(build(ds("documents"), &json!({"group_by":["password_hash"]}), "agg").is_err()); }
    #[test] fn rejects_sql_injection_in_metric() { assert!(build(ds("documents"), &json!({"metrics":["count(*); DROP TABLE users;--"]}), "agg").is_err()); }
    #[test] fn filter_values_are_bound() { let (sql, b, _, _) = build(ds("documents"), &json!({"filters":[{"field":"status","op":"eq","value":"x' OR 1=1 --"}]}), "agg").unwrap(); assert!(!sql.contains("OR 1=1")); assert_eq!(b[0], "x' OR 1=1 --"); assert!(sql.contains("$4")); }
    #[test] fn drill_adds_filters() { let (sql, b, _, _) = build(ds("quotes"), &json!({"drill":{"customer":"Acme"}}), "rows").unwrap(); assert!(sql.contains("LIMIT 500")); assert_eq!(b, vec!["Acme"]); }
    #[test] fn bad_op() { assert!(build(ds("documents"), &json!({"filters":[{"field":"status","op":"regex","value":"x"}]}), "agg").is_err()); }
    #[test] fn max_groups() { assert!(build(ds("documents"), &json!({"group_by":["status","kind","owner","month"]}), "agg").is_err()); }
    #[test] fn relative_ranges() { assert!(resolve_range(&json!({"relative":"last_7_days"})).is_ok()); assert!(resolve_range(&json!({"relative":"yesterday-ish"})).is_err()); assert!(resolve_range(&json!({"relative":"this_month"})).is_ok()); }
    #[test] fn explicit_range_inclusive() { let (f, t) = resolve_range(&json!({"date_from":"2025-01-01","date_to":"2025-01-31"})).unwrap(); assert_eq!((t - f).num_days(), 31); }
    #[test] fn range_order() { assert!(resolve_range(&json!({"date_from":"2025-02-01","date_to":"2025-01-01"})).is_err()); }
    #[test] fn csv_injection() { assert_eq!(sanitize("=HYPERLINK(\"x\")"), "'=HYPERLINK(\"x\")"); assert_eq!(sanitize("-12.5"), "-12.5"); assert_eq!(sanitize("normal"), "normal"); }
    #[test] fn csv_output() { let c = to_csv(&["a".into(), "b".into()], &[json!({"a": "x,y", "b": 2})]); assert_eq!(c, "a,b\n\"x,y\",2\n"); }
    #[test] fn every_dataset_builds() { for d in DATASETS { assert!(build(d, &json!({"metrics":[d.measures[0].0],"group_by":[d.dims[0].0]}), "agg").is_ok(), "{}", d.name); assert!(build(d, &json!({}), "rows").is_ok()); } }
}
