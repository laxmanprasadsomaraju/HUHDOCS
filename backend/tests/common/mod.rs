#![allow(dead_code)]
use axum::{body::Body, http::{Request, StatusCode}, Router};
use http_body_util::BodyExt;
use serde_json::{json, Value};
use tower::ServiceExt;
use wigmore_api::{app, AppState, Config};

pub struct T { pub app: Router, pub st: AppState }

pub async fn setup() -> T {
    unsafe { std::env::set_var("NO_PROXY", "127.0.0.1,localhost"); std::env::set_var("no_proxy", "127.0.0.1,localhost"); }
    let url = std::env::var("TEST_DATABASE_URL").unwrap_or_else(|_| "postgres://wigmore:wigmore@localhost:5432/wigmore_test".into());
    let pool = wigmore_api::connect(&url).await.expect("db");
    wigmore_api::seed::seed_templates(&pool).await.unwrap();
    let mut cfg = Config::from_env();
    cfg.storage_dir = "/tmp/wigmore-test-storage".into();
    cfg.allow_private_webhooks = true;
    cfg.payment_webhook_secret = "whsec_test".into();
    cfg.credentials_key = "test-credentials-key".into();
    let mut st = AppState::new(pool, cfg);
    // generous limits for tests (rate limiting itself is unit-tested and has a dedicated test below)
    st.login_limiter = std::sync::Arc::new(wigmore_api::security::RateLimiter::new(100_000, std::time::Duration::from_secs(60)));
    st.public_limiter = std::sync::Arc::new(wigmore_api::security::RateLimiter::new(100_000, std::time::Duration::from_secs(60)));
    T { app: app(st.clone()), st }
}

pub fn uniq() -> String { wigmore_api::security::random_token(10).to_lowercase() }

impl T {
    pub async fn raw(&self, req: Request<Body>) -> (StatusCode, Vec<u8>, axum::http::HeaderMap) {
        let res = self.app.clone().oneshot(req).await.unwrap();
        let status = res.status(); let headers = res.headers().clone();
        let bytes = res.into_body().collect().await.unwrap().to_bytes().to_vec();
        (status, bytes, headers)
    }
    pub async fn req(&self, method: &str, path: &str, token: Option<&str>, body: Option<Value>) -> (StatusCode, Value) {
        let mut b = Request::builder().method(method).uri(path).header("content-type", "application/json");
        if let Some(t) = token { b = b.header("authorization", format!("Bearer {t}")); }
        let (s, bytes, _) = self.raw(b.body(Body::from(body.map(|v| v.to_string()).unwrap_or_default())).unwrap()).await;
        (s, serde_json::from_slice(&bytes).unwrap_or(Value::Null))
    }
    pub async fn get(&self, path: &str, t: &str) -> (StatusCode, Value) { self.req("GET", path, Some(t), None).await }
    pub async fn post(&self, path: &str, t: &str, b: Value) -> (StatusCode, Value) { self.req("POST", path, Some(t), Some(b)).await }
    pub async fn put(&self, path: &str, t: &str, b: Value) -> (StatusCode, Value) { self.req("PUT", path, Some(t), Some(b)).await }
    pub async fn delete(&self, path: &str, t: &str) -> (StatusCode, Value) { self.req("DELETE", path, Some(t), None).await }

    /// Registers a new organisation; returns (token, org_id, email)
    pub async fn org(&self) -> (String, String, String) {
        let email = format!("owner-{}@test.dev", uniq());
        let (s, v) = self.req("POST", "/api/v1/auth/register", None, Some(json!({"email": email, "name": "Owner", "organization": format!("Org {}", uniq()), "sample_data": false, "password": "correct-horse-battery", "accept_terms": true}))).await;
        assert_eq!(s, StatusCode::CREATED, "{v}");
        (v["token"].as_str().unwrap().to_string(), v["org_id"].as_str().unwrap().to_string(), email)
    }
    /// Puts an organisation on the Business plan (internal, not billed) for Business-only features.
    pub async fn business(&self, org_id: &str) {
        sqlx::query("UPDATE organizations SET plan_id='business' WHERE id=$1::uuid").bind(org_id).execute(&self.st.pool).await.unwrap();
        sqlx::query("UPDATE subscriptions SET plan_id='business', status='internal' WHERE org_id=$1::uuid").bind(org_id).execute(&self.st.pool).await.unwrap();
    }
    /// Invites and accepts a user with `role` into the org of `owner`; returns token
    pub async fn member(&self, owner: &str, role: &str) -> String {
        let email = format!("{role}-{}@test.dev", uniq());
        let (s, v) = self.post("/api/v1/invitations", owner, json!({"email": email, "role": role})).await;
        assert_eq!(s, StatusCode::CREATED, "{v}");
        let token = v["invite_url"].as_str().unwrap().split("token=").nth(1).unwrap().to_string();
        let (s, v) = self.req("POST", "/api/v1/invitations/accept", None, Some(json!({"token": token, "name": role, "password": "another-strong-pass"}))).await;
        assert_eq!(s, StatusCode::OK, "{v}");
        v["token"].as_str().unwrap().to_string()
    }
    pub async fn doc(&self, t: &str) -> String {
        let (s, v) = self.post("/api/v1/documents", t, json!({"title": "Test doc", "content": {"type":"doc","content":[{"type":"heading","attrs":{"level":1},"content":[{"type":"text","text":"Hello {{client.company}}"}]},{"type":"paragraph","content":[{"type":"text","text":"Body text"}]}]}, "variables": {"client.company": "Acme"}})).await;
        assert_eq!(s, StatusCode::CREATED, "{v}");
        v["id"].as_str().unwrap().to_string()
    }
    pub async fn product(&self, t: &str, sku: &str, ct: &str, price: &str, cost: &str) {
        let (s, v) = self.post("/api/v1/products", t, json!({"sku": sku, "name": format!("Product {sku}"), "charge_type": ct, "unit_price": price, "unit_cost": cost, "tax_rate": "0.23"})).await;
        assert_eq!(s, StatusCode::CREATED, "{v}");
    }
    pub async fn drain(&self) { wigmore_api::worker::drain(&self.st).await.unwrap(); }
    pub fn token_from(url: &str) -> String { url.rsplit('/').next().unwrap().to_string() }
}
