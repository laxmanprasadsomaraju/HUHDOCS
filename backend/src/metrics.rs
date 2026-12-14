//! Request IDs, structured access logs and Prometheus metrics (text exposition format,
//! no extra dependencies).
//!
//! `/metrics` is served on the API port but is meant for the internal network only: the
//! production reverse proxy returns 404 for it, and when `METRICS_TOKEN` is set the endpoint
//! also requires `Authorization: Bearer <token>`.

use crate::AppState;
use axum::{extract::{MatchedPath, Request, State}, http::{HeaderValue, StatusCode}, middleware::Next, response::{IntoResponse, Response}};
use std::{collections::HashMap, fmt::Write, sync::Mutex, time::Instant};

const BUCKETS: [f64; 11] = [0.005, 0.01, 0.025, 0.05, 0.1, 0.25, 0.5, 1.0, 2.5, 5.0, 10.0];

#[derive(Default)]
struct Hist { counts: [u64; 11], sum: f64, count: u64 }

#[derive(Default)]
struct Registry {
    requests: HashMap<(String, String, u16), u64>,
    durations: HashMap<(String, String), Hist>,
    events: HashMap<(&'static str, String), u64>,
}

static REG: Mutex<Option<Registry>> = Mutex::new(None);

fn with<R>(f: impl FnOnce(&mut Registry) -> R) -> R { let mut g = REG.lock().unwrap(); f(g.get_or_insert_with(Registry::default)) }

/// Count a domain event (e.g. `pdf_render{result="ok"}`, `ai_request{provider="local"}`).
pub fn event(name: &'static str, label: &str) { with(|r| *r.events.entry((name, label.to_string())).or_default() += 1); }

/// Middleware: request id (propagated or generated), access log line, metrics.
pub async fn layer(req: Request, next: Next) -> Response {
    let start = Instant::now();
    let method = req.method().to_string();
    let route = req.extensions().get::<MatchedPath>().map(|m| m.as_str().to_string()).unwrap_or_else(|| "unmatched".into());
    let rid = req.headers().get("x-request-id").and_then(|v| v.to_str().ok()).filter(|v| v.len() <= 64 && v.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'))
        .map(String::from).unwrap_or_else(|| uuid::Uuid::new_v4().to_string());
    let span = tracing::info_span!("http", request_id = %rid, method = %method, route = %route);
    let mut res = { let _e = span.enter(); next.run(req).await };
    let status = res.status().as_u16();
    let secs = start.elapsed().as_secs_f64();
    res.headers_mut().insert("x-request-id", HeaderValue::from_str(&rid).unwrap_or(HeaderValue::from_static("invalid")));
    if route != "/metrics" && route != "/health" {
        with(|r| {
            *r.requests.entry((method.clone(), route.clone(), status)).or_default() += 1;
            let h = r.durations.entry((method.clone(), route.clone())).or_default();
            for (i, b) in BUCKETS.iter().enumerate() { if secs <= *b { h.counts[i] += 1; } }
            h.sum += secs; h.count += 1;
        });
        if status >= 500 { tracing::error!(request_id = %rid, %method, %route, status, ms = (secs * 1000.0) as u64, "request failed"); }
        else if secs > 2.0 { tracing::warn!(request_id = %rid, %method, %route, status, ms = (secs * 1000.0) as u64, "slow request"); }
        else { tracing::debug!(request_id = %rid, %method, %route, status, ms = (secs * 1000.0) as u64, "request"); }
    }
    res
}

fn esc(s: &str) -> String { s.replace('\\', "\\\\").replace('"', "\\\"").replace('\n', " ") }

pub async fn handler(State(st): State<AppState>, headers: axum::http::HeaderMap) -> Response {
    if let Ok(tok) = std::env::var("METRICS_TOKEN") {
        if !tok.is_empty() && headers.get("authorization").and_then(|v| v.to_str().ok()) != Some(&format!("Bearer {tok}")) { return StatusCode::NOT_FOUND.into_response(); }
    }
    let mut out = String::new();
    with(|r| {
        out.push_str("# HELP wigmore_http_requests_total HTTP requests by method, route template and status.\n# TYPE wigmore_http_requests_total counter\n");
        for ((m, p, s), n) in &r.requests { let _ = writeln!(out, "wigmore_http_requests_total{{method=\"{m}\",route=\"{}\",status=\"{s}\"}} {n}", esc(p)); }
        out.push_str("# HELP wigmore_http_request_duration_seconds Request latency.\n# TYPE wigmore_http_request_duration_seconds histogram\n");
        for ((m, p), h) in &r.durations {
            for (i, b) in BUCKETS.iter().enumerate() { let _ = writeln!(out, "wigmore_http_request_duration_seconds_bucket{{method=\"{m}\",route=\"{}\",le=\"{b}\"}} {}", esc(p), h.counts[i]); }
            let _ = writeln!(out, "wigmore_http_request_duration_seconds_bucket{{method=\"{m}\",route=\"{}\",le=\"+Inf\"}} {}", esc(p), h.count);
            let _ = writeln!(out, "wigmore_http_request_duration_seconds_sum{{method=\"{m}\",route=\"{}\"}} {}", esc(p), h.sum);
            let _ = writeln!(out, "wigmore_http_request_duration_seconds_count{{method=\"{m}\",route=\"{}\"}} {}", esc(p), h.count);
        }
        out.push_str("# HELP wigmore_events_total Domain events (PDF renders, AI requests, emails, webhooks).\n# TYPE wigmore_events_total counter\n");
        for ((n, l), c) in &r.events { let _ = writeln!(out, "wigmore_events_total{{event=\"{n}\",label=\"{}\"}} {c}", esc(l)); }
    });
    let _ = writeln!(out, "# HELP wigmore_db_pool_connections Database pool connections.\n# TYPE wigmore_db_pool_connections gauge\nwigmore_db_pool_connections{{state=\"open\"}} {}\nwigmore_db_pool_connections{{state=\"idle\"}} {}", st.pool.size(), st.pool.num_idle());
    let jobs: Vec<(String, i64)> = sqlx::query_as("SELECT status, count(*) FROM jobs GROUP BY status").fetch_all(&st.pool).await.unwrap_or_default();
    out.push_str("# HELP wigmore_jobs Background jobs by status.\n# TYPE wigmore_jobs gauge\n");
    for (s, n) in jobs { let _ = writeln!(out, "wigmore_jobs{{status=\"{}\"}} {n}", esc(&s)); }
    let lag: Option<f64> = sqlx::query_scalar("SELECT extract(epoch FROM now() - min(run_at))::float8 FROM jobs WHERE status='queued' AND run_at <= now()").fetch_one(&st.pool).await.ok().flatten();
    let _ = writeln!(out, "# HELP wigmore_job_queue_lag_seconds Age of the oldest runnable job.\n# TYPE wigmore_job_queue_lag_seconds gauge\nwigmore_job_queue_lag_seconds {}", lag.unwrap_or(0.0));
    let beat: Option<f64> = sqlx::query_scalar("SELECT extract(epoch FROM now() - beat_at)::float8 FROM service_heartbeats WHERE name='worker'").fetch_optional(&st.pool).await.ok().flatten();
    let _ = writeln!(out, "# HELP wigmore_worker_heartbeat_age_seconds Seconds since the worker last checked in (-1 = never).\n# TYPE wigmore_worker_heartbeat_age_seconds gauge\nwigmore_worker_heartbeat_age_seconds {}", beat.unwrap_or(-1.0));
    let mail_failed: i64 = sqlx::query_scalar("SELECT count(*) FROM outbox_emails WHERE status='failed' AND created_at > now() - interval '1 hour'").fetch_one(&st.pool).await.unwrap_or(0);
    let _ = writeln!(out, "# HELP wigmore_email_failed_last_hour Emails that failed in the last hour.\n# TYPE wigmore_email_failed_last_hour gauge\nwigmore_email_failed_last_hour {mail_failed}");
    let billing_err: i64 = sqlx::query_scalar("SELECT count(*) FROM billing_events WHERE outcome='error' AND received_at > now() - interval '1 hour'").fetch_one(&st.pool).await.unwrap_or(0);
    let _ = writeln!(out, "# HELP wigmore_billing_webhook_errors_last_hour Billing webhook events that failed to apply.\n# TYPE wigmore_billing_webhook_errors_last_hour gauge\nwigmore_billing_webhook_errors_last_hour {billing_err}");
    let integ_err: i64 = sqlx::query_scalar("SELECT count(*) FROM connector_sync_logs WHERE status='error' AND created_at > now() - interval '1 hour'").fetch_one(&st.pool).await.unwrap_or(0);
    let _ = writeln!(out, "# HELP wigmore_integration_errors_last_hour Integration calls that failed in the last hour.\n# TYPE wigmore_integration_errors_last_hour gauge\nwigmore_integration_errors_last_hour {integ_err}");
    ([("content-type", "text/plain; version=0.0.4")], out).into_response()
}

#[cfg(test)]
mod tests {
    #[test] fn escape() { assert_eq!(super::esc("a\"b\\c\nd"), "a\\\"b\\\\c d"); }
    #[test] fn events_count() { super::event("pdf_render", "ok"); super::event("pdf_render", "ok"); super::with(|r| assert!(r.events[&("pdf_render", "ok".to_string())] >= 2)); }
}
