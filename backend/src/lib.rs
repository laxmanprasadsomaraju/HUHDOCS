//! Wigmore Doc API — modular monolith. Domain modules live in `routes/*`; pure business
//! logic (CPQ engine, lifecycle, rendering, PDF, audit chain) lives in top-level modules
//! so it can be unit tested without a database.
pub mod audit;
pub mod auth;
pub mod billing;
pub mod connectors;
pub mod cpq;
pub mod emailrender;
pub mod error;
pub mod idempotency;
pub mod lifecycle;
pub mod mailer;
pub mod metrics;
pub mod net;
pub mod pdf;
pub mod pdffields;
pub mod redline;
pub mod render;
pub mod reportexpr;
pub mod richhtml;
pub mod routes;
pub mod sample;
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
    // The app origin plus the marketing site (PUBLIC_SITE_URL, comma-separated) for the public
    // contact/status/pricing endpoints. No wildcard: credentials are allowed for the app.
    let mut origins = vec![state.cfg.public_app_url.parse::<HeaderValue>().unwrap_or(HeaderValue::from_static("http://localhost:3000"))];
    for o in std::env::var("PUBLIC_SITE_URL").unwrap_or_default().split(',').map(|s| s.trim().trim_end_matches('/')).filter(|s| s.starts_with("http")) { if let Ok(h) = o.parse() { origins.push(h); } }
    let cors = CorsLayer::new()
        .allow_origin(origins)
        .allow_credentials(true)
        .allow_methods([Method::GET, Method::POST, Method::PUT, Method::PATCH, Method::DELETE])
        .allow_headers([header::CONTENT_TYPE, header::AUTHORIZATION, header::HeaderName::from_static("x-csrf-token"), header::HeaderName::from_static("idempotency-key")]);
    routes::router()
        .route("/metrics", axum::routing::get(metrics::handler))
        .layer(axum::middleware::from_fn_with_state(state.clone(), idempotency::layer))
        .layer(axum::middleware::from_fn(metrics::layer))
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
    h.insert("content-security-policy", HeaderValue::from_static("default-src 'none'; frame-ancestors 'none'"));
    h.insert("strict-transport-security", HeaderValue::from_static("max-age=63072000; includeSubDomains"));
    res
}

pub async fn connect(url: &str) -> anyhow::Result<PgPool> {
    let pool = sqlx::postgres::PgPoolOptions::new().max_connections(20).acquire_timeout(Duration::from_secs(10)).connect(url).await?;
    sqlx::migrate!("./migrations").run(&pool).await?;
    billing::sync_plans(&pool).await?;
    routes::billing::ensure_founding_code(&pool).await?;
    Ok(pool)
}

/// Secrets may be supplied as files (Docker/Kubernetes secrets): for every `NAME_FILE` env var
/// in the allow-list, read the file and expose it as `NAME`. Must run before any threads start.
pub const FILE_SECRETS: &[&str] = &["DATABASE_URL", "CREDENTIALS_KEY", "CREDENTIALS_KEY_PREVIOUS", "COLLAB_SECRET", "PAYMENT_WEBHOOK_SECRET", "STRIPE_SECRET_KEY", "STRIPE_WEBHOOK_SECRET",
    "BILLING_STRIPE_SECRET_KEY", "BILLING_STRIPE_WEBHOOK_SECRET", "SMTP_PASSWORD", "MAIL_API_KEY", "AI_API_KEY", "TWILIO_AUTH_TOKEN", "STRIPE_IDENTITY_KEY", "BACKUP_PASSPHRASE", "S3_SECRET_KEY"];
pub fn load_file_secrets() -> Result<Vec<&'static str>, String> {
    let mut loaded = vec![];
    for k in FILE_SECRETS {
        if let Ok(path) = std::env::var(format!("{k}_FILE")) {
            if path.is_empty() { continue; }
            if std::env::var(k).map(|v| !v.is_empty()).unwrap_or(false) { return Err(format!("both {k} and {k}_FILE are set; use one")); }
            let v = std::fs::read_to_string(&path).map_err(|e| format!("cannot read {k}_FILE ({path}): {e}"))?;
            std::env::set_var(k, v.trim_end_matches(['\n', '\r']));
            loaded.push(*k);
        }
    }
    Ok(loaded)
}

/// Refuse to serve in production while the published demo accounts exist.
pub async fn production_db_preflight(pool: &PgPool) -> Result<(), String> {
    if !is_production() { return Ok(()); }
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE email LIKE '%@wigmore.dev'").fetch_one(pool).await.map_err(|e| e.to_string())?;
    if n > 0 && std::env::var("ALLOW_DEMO_SEED").as_deref() != Ok("true") { return Err(format!("{n} demo account(s) (@wigmore.dev, published password) exist in a production database; remove them first")); }
    Ok(())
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
    let env = |k: &str| std::env::var(k).unwrap_or_default();
    let collab = env("COLLAB_SECRET");
    if collab.len() < 32 || collab.contains("change") || collab.contains("dev-") { bad.push("COLLAB_SECRET must be a random value of 32+ characters"); }
    let db = env("DATABASE_URL");
    if db.is_empty() || db.contains("wigmore:wigmore@") || db.contains(":postgres@") || db.contains(":password@") { bad.push("DATABASE_URL must be set with a non-default password"); }
    if env("ALLOW_DEMO_SEED") == "true" { bad.push("ALLOW_DEMO_SEED must not be true in production"); }
    if env("CLAMAV_ADDR").is_empty() || env("CLAMAV_REQUIRED") != "true" { bad.push("malware scanning must be fail-closed: set CLAMAV_ADDR and CLAMAV_REQUIRED=true"); }
    let live_ok = env("LIVE_PAYMENTS_AUTHORISED") == "true";
    for k in ["STRIPE_SECRET_KEY", "BILLING_STRIPE_SECRET_KEY"] {
        let v = env(k);
        if (v.starts_with("sk_live_") || v.starts_with("rk_live_")) && !live_ok { bad.push("a live Stripe key is configured but LIVE_PAYMENTS_AUTHORISED is not true (owner authorisation required)"); }
    }
    if !env("BILLING_STRIPE_SECRET_KEY").is_empty() && env("BILLING_STRIPE_WEBHOOK_SECRET").is_empty() { bad.push("BILLING_STRIPE_WEBHOOK_SECRET is required when billing is enabled"); }
    if (env("S3_ENDPOINT").is_empty() || env("S3_BUCKET").is_empty()) && env("STORAGE_ALLOW_LOCAL") != "true" { bad.push("object storage must be S3-compatible in production (S3_ENDPOINT, S3_BUCKET), or set STORAGE_ALLOW_LOCAL=true for a single host with volume backups"); }
    if cfg.ai_external_allowed && cfg.ai_api_key.is_none() { bad.push("AI_EXTERNAL_ALLOWED=true needs AI_API_KEY"); }
    bad.sort(); bad.dedup();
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
        std::env::set_var("COLLAB_SECRET", "Zq8xV2mT6rB1nK4pW9sL3hD7fJ0gC5yA");
        std::env::set_var("DATABASE_URL", "postgres://app:Rk2v9Qm4xT7w@db:5432/wigmore");
        std::env::set_var("CLAMAV_ADDR", "clamav:3310"); std::env::set_var("CLAMAV_REQUIRED", "true");
        assert!(production_preflight(&c).unwrap_err().contains("S3"));
        std::env::set_var("S3_ENDPOINT", "https://s3.eu-west-1.amazonaws.com"); std::env::set_var("S3_BUCKET", "b");
        assert_eq!(production_preflight(&c), Ok(()));
        std::env::set_var("BILLING_STRIPE_SECRET_KEY", "sk_live_abc");
        let e = production_preflight(&c).unwrap_err();
        assert!(e.contains("LIVE_PAYMENTS_AUTHORISED") && e.contains("BILLING_STRIPE_WEBHOOK_SECRET"), "{e}");
        std::env::set_var("BILLING_STRIPE_SECRET_KEY", "sk_test_abc"); std::env::set_var("BILLING_STRIPE_WEBHOOK_SECRET", "whsec_x");
        assert_eq!(production_preflight(&c), Ok(()));
        std::env::set_var("CLAMAV_REQUIRED", "false");
        assert!(production_preflight(&c).unwrap_err().contains("fail-closed"));
        for k in ["APP_ENV", "MAIL_TRANSPORT", "COLLAB_SECRET", "DATABASE_URL", "CLAMAV_ADDR", "CLAMAV_REQUIRED", "BILLING_STRIPE_SECRET_KEY", "BILLING_STRIPE_WEBHOOK_SECRET", "S3_ENDPOINT", "S3_BUCKET"] { std::env::remove_var(k); }
    }
    #[test] fn file_secrets() {
        let p = std::env::temp_dir().join(format!("wsec-{}", std::process::id()));
        std::fs::write(&p, "s3cr3t-from-file\n").unwrap();
        std::env::remove_var("SMTP_PASSWORD");
        std::env::set_var("SMTP_PASSWORD_FILE", &p);
        let l = load_file_secrets().unwrap();
        assert!(l.contains(&"SMTP_PASSWORD"));
        assert_eq!(std::env::var("SMTP_PASSWORD").unwrap(), "s3cr3t-from-file");
        assert!(load_file_secrets().unwrap_err().contains("both"));
        std::env::remove_var("SMTP_PASSWORD_FILE"); std::env::remove_var("SMTP_PASSWORD"); let _ = std::fs::remove_file(p);
    }
}
