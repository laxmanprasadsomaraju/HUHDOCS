//! Wigmore Doc API — modular monolith. Domain modules live in `routes/*`; pure business
//! logic (CPQ engine, lifecycle, rendering, PDF, audit chain) lives in top-level modules
//! so it can be unit tested without a database.
pub mod audit;
pub mod auth;
pub mod connectors;
pub mod cpq;
pub mod error;
pub mod idempotency;
pub mod lifecycle;
pub mod mailer;
pub mod pdf;
pub mod pdffields;
pub mod redline;
pub mod render;
pub mod reportexpr;
pub mod richhtml;
pub mod routes;
pub mod security;
pub mod sms;
pub mod seed;
pub mod storage;
pub mod templates_seed;
pub mod worker;

use axum::{extract::DefaultBodyLimit, http::{header, HeaderValue, Method}, Router};
use sqlx::PgPool;
use std::{sync::Arc, time::Duration};
use tower_http::cors::CorsLayer;

#[derive(Clone)]
pub struct Config {
    pub public_app_url: String,
    pub storage_dir: String,
    pub gotenberg_url: Option<String>,
    pub cookie_secure: bool,
    pub allow_private_webhooks: bool,
    pub payment_webhook_secret: String,
    pub ai_provider: String,
    pub ai_api_key: Option<String>,
    pub ai_external_allowed: bool,
    pub credentials_key: String,
}

impl Config {
    pub fn from_env() -> Self {
        let e = |k: &str, d: &str| std::env::var(k).unwrap_or_else(|_| d.to_string());
        Config {
            public_app_url: e("PUBLIC_APP_URL", "http://localhost:3000"),
            storage_dir: e("STORAGE_DIR", "./storage"),
            gotenberg_url: std::env::var("GOTENBERG_URL").ok().filter(|s| !s.is_empty()),
            cookie_secure: e("COOKIE_SECURE", "false") == "true",
            allow_private_webhooks: e("ALLOW_PRIVATE_WEBHOOKS", "false") == "true",
            payment_webhook_secret: e("PAYMENT_WEBHOOK_SECRET", "whsec_dev_only_change_me"),
            ai_provider: e("AI_PROVIDER", "local"),
            ai_api_key: std::env::var("AI_API_KEY").ok().filter(|s| !s.is_empty()),
            ai_external_allowed: e("AI_EXTERNAL_ALLOWED", "false") == "true",
            credentials_key: e("CREDENTIALS_KEY", "dev-only-credentials-key-change-me"),
        }
    }
}

#[derive(Clone)]
pub struct AppState {
    pub pool: PgPool,
    pub cfg: Config,
    pub login_limiter: Arc<security::RateLimiter>,
    pub api_limiter: Arc<security::RateLimiter>,
    pub public_limiter: Arc<security::RateLimiter>,
    pub storage: storage::Storage,
}

impl AppState {
    pub fn new(pool: PgPool, cfg: Config) -> Self {
        let storage = storage::Storage::from_env(&cfg.storage_dir);
        AppState {
            pool, cfg, storage,
            login_limiter: Arc::new(security::RateLimiter::new(10, Duration::from_secs(60))),
            api_limiter: Arc::new(security::RateLimiter::new(std::env::var("API_RATE_LIMIT_PER_MIN").ok().and_then(|v| v.parse().ok()).unwrap_or(1200), Duration::from_secs(60))),
            public_limiter: Arc::new(security::RateLimiter::new(120, Duration::from_secs(60))),
        }
    }
}

pub fn app(state: AppState) -> Router {
    let origin = state.cfg.public_app_url.parse::<HeaderValue>().unwrap_or(HeaderValue::from_static("http://localhost:3000"));
    let cors = CorsLayer::new()
        .allow_origin(origin)
        .allow_credentials(true)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::PATCH, Method::DELETE])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION, header::HeaderName::from_static("x-csrf-token"), header::HeaderName::from_static("idempotency-key")]);
    routes::router()
        .layer(axum::middleware::from_fn_with_state(state.clone(), idempotency::layer))
        .layer(DefaultBodyLimit::max(25 * 1024 * 1024))
        .layer(axum::middleware::from_fn(security_headers))
        .layer(cors)
        .with_state(state)
}

async fn security_headers(req: axum::extract::Request, next: axum::middleware::Next) -> axum::response::Response {
    let mut res = next.run(req).await;
    let h = res.headers_mut();
    h.insert("x-content-type-options", HeaderValue::from_static("nosniff"));
    h.insert("x-frame-options", HeaderValue::from_static("DENY"));
    h.insert("referrer-policy", HeaderValue::from_static("strict-origin-when-cross-origin"));
    if !h.contains_key("content-security-policy") {
        h.insert("content-security-policy", HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'"));
    }
    h.insert("strict-transport-security", HeaderValue::from_static("max-age=63072000; includeSubDomains"));
    res
}

pub async fn connect(url: &str) -> anyhow::Result<PgPool> {
    let pool = sqlx::postgres::PgPoolOptions::new().max_connections(20).acquire_timeout(Duration::from_secs(10)).connect(url).await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    Ok(pool)
}

pub fn is_production() -> bool { std::env::var("APP_ENV").map(|v| v == "production").unwrap_or(false) }

/// In production, refuse to boot with development defaults (secrets, cookies, SSRF bypass).
pub fn production_preflight(cfg: &Config) -> Result<(), String> {
    if !is_production() { return Ok(()); }
    let mut bad = vec![];
    if cfg.credentials_key.len() < 32 || cfg.credentials_key.contains("change") || cfg.credentials_key.contains("dev-only") { bad.push("CREDENTIALS_KEY must be a random value of 32+ characters"); }
    if cfg.payment_webhook_secret.contains("change") || cfg.payment_webhook_secret.contains("dev_only") { bad.push("PAYMENT_WEBHOOK_SECRET is a development default"); }
    if !cfg.cookie_secure { bad.push("COOKIE_SECURE must be true"); }
    if std::env::var("MAIL_TRANSPORT").map(|t| t == "capture" || t.is_empty()).unwrap_or(true) { bad.push("MAIL_TRANSPORT must be smtp, postmark or sendgrid (capture keeps emails on the server)"); }
    if cfg.allow_private_webhooks { bad.push("ALLOW_PRIVATE_WEBHOOKS must be false"); }
    if !cfg.public_app_url.starts_with("https://") { bad.push("PUBLIC_APP_URL must be https"); }
    if crate::connectors::mock_base().is_some() { bad.push("INTEGRATIONS_MOCK_BASE must not be set (test-only provider mock)"); }
    if bad.is_empty() { Ok(()) } else { Err(bad.join("; ")) }
}

#[cfg(test)]
mod preflight_tests {
    use super::*;
    #[test] fn dev_defaults_rejected_in_production() {
        std::env::set_var("APP_ENV", "production");
        let mut c = Config::from_env();
        c.credentials_key = "dev-only-credentials-key-change-me".into(); c.cookie_secure = false; c.public_app_url = "http://x".into();
        std::env::remove_var("MAIL_TRANSPORT");
        let e = production_preflight(&c).unwrap_err();
        assert!(e.contains("CREDENTIALS_KEY") && e.contains("COOKIE_SECURE") && e.contains("https") && e.contains("MAIL_TRANSPORT"));
        std::env::set_var("MAIL_TRANSPORT", "smtp");
        c.credentials_key = "k9F2mQ7xR4vT1zW8bN3cH6jL0pS5dY2aE7u".into(); c.cookie_secure = true; c.public_app_url = "https://app.example.com".into(); c.payment_webhook_secret = "whsec_live_random_value_1234567890".into(); c.allow_private_webhooks = false;
        assert!(production_preflight(&c).is_ok());
        std::env::remove_var("APP_ENV"); std::env::remove_var("MAIL_TRANSPORT");
    }
}
