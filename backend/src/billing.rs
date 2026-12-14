//! Platform subscription billing (Wigmore Doc's own SaaS plans).
//!
//! Separate from `routes/payments.rs`, which collects money *for customers* through their
//! commercial documents. Commercial terms come from `config/pricing.json` (or `PRICING_CONFIG`);
//! nothing here hard-codes a price. The billing provider (Stripe Billing, test mode until the
//! owner authorises live payments) is the source of truth for charges, proration, tax and
//! invoices; this module mirrors its state through verified, idempotent webhooks and derives
//! server-side entitlements from it.
//!
//! Access rules (never delete data on a billing problem):
//! - `trialing` before `trial_ends_at`, `active`, `internal` → full access for the plan.
//! - `past_due`/`unpaid` → full access until `grace_until` (default 14 days), then read-only.
//! - trial ended without a subscription, `canceled` after period end, `incomplete_expired` →
//!   read-only: sign in, view, export and download stay available; creating/sending is blocked
//!   with HTTP 402 `billing_required` until the customer subscribes or reactivates.

use crate::{error::{AppError, AppResult}, AppState};
use chrono::{DateTime, Duration, TimeZone, Utc};
use serde::Deserialize;
use serde_json::{json, Value};
use sqlx::PgPool;
use std::sync::OnceLock;
use uuid::Uuid;

// ───────────── commercial configuration ─────────────

#[derive(Debug, Clone, Deserialize)]
pub struct PlanCfg {
    pub id: String,
    pub name: String,
    pub annual_per_user_month: f64,
    pub monthly_per_user: f64,
    #[serde(default)] pub features: Vec<String>,
    #[serde(default)] pub highlight: bool,
    #[serde(default, rename = "for")] pub audience: String,
}
#[derive(Debug, Clone, Deserialize)]
pub struct TrialCfg { pub plan: String, pub days: i64, pub card_required: bool }
#[derive(Debug, Clone, Deserialize)]
pub struct FoundingCfg { pub enabled: bool, pub percent_off: f64, pub duration_months: i64, pub max_organisations: i64 }
#[derive(Debug, Clone, Deserialize)]
pub struct Pricing {
    pub currency: String,
    pub trial: TrialCfg,
    #[serde(default = "one")] pub seat_minimum: i64,
    pub plans: Vec<PlanCfg>,
    pub fair_use: Value,
    #[serde(default)] pub pass_through: Value,
    pub founding_offer: FoundingCfg,
}
fn one() -> i64 { 1 }

const DEFAULT_PRICING: &str = include_str!("../../config/pricing.json");

impl Pricing {
    pub fn parse(s: &str) -> Result<Pricing, String> {
        let p: Pricing = serde_json::from_str(s).map_err(|e| format!("pricing config: {e}"))?;
        p.validate()?; Ok(p)
    }
    pub fn validate(&self) -> Result<(), String> {
        if self.plans.is_empty() { return Err("pricing config: no plans".into()); }
        for p in &self.plans {
            if !(p.monthly_per_user > 0.0 && p.annual_per_user_month > 0.0) { return Err(format!("pricing config: plan {} needs positive prices", p.id)); }
            if p.annual_per_user_month > p.monthly_per_user { return Err(format!("pricing config: plan {} annual price exceeds monthly", p.id)); }
            if !p.id.chars().all(|c| c.is_ascii_lowercase() || c == '_') { return Err(format!("pricing config: bad plan id {}", p.id)); }
        }
        if self.plan(&self.trial.plan).is_none() { return Err("pricing config: trial plan is not a plan".into()); }
        if self.seat_minimum < 1 { return Err("pricing config: seat_minimum must be ≥ 1".into()); }
        Ok(())
    }
    pub fn plan(&self, id: &str) -> Option<&PlanCfg> { self.plans.iter().find(|p| p.id == id) }
    /// Per-seat price in cents for an interval (annual = 12 × the monthly equivalent).
    pub fn unit_cents(&self, plan: &str, interval: &str) -> Option<i64> {
        let p = self.plan(plan)?;
        Some(match interval { "annual" => (p.annual_per_user_month * 12.0 * 100.0).round() as i64, "monthly" => (p.monthly_per_user * 100.0).round() as i64, _ => return None })
    }
    pub fn fair_use_for(&self, plan: &str, seats: i64) -> Value {
        let f = &self.fair_use;
        let per = |k: &str| f[k].as_object().map(|o| o.get(plan).and_then(|v| v.as_i64()).unwrap_or(0)).or_else(|| f[k].as_i64()).unwrap_or(0);
        json!({
            "documents_sent_per_month": per("documents_sent_per_seat_month") * seats,
            "ai_requests_per_month": per("ai_requests_per_seat_month") * seats,
            "storage_gb": per("storage_gb_per_seat") * seats,
            "api_requests_per_minute": per("api_requests_per_minute"),
        })
    }
}

static PRICING: OnceLock<Pricing> = OnceLock::new();
/// Loaded once: `PRICING_CONFIG` file if set, else the bundled `config/pricing.json`.
pub fn pricing() -> &'static Pricing {
    PRICING.get_or_init(|| {
        let src = std::env::var("PRICING_CONFIG").ok().filter(|p| !p.is_empty()).map(|p| std::fs::read_to_string(&p).unwrap_or_else(|e| panic!("PRICING_CONFIG {p}: {e}"))).unwrap_or_else(|| DEFAULT_PRICING.to_string());
        Pricing::parse(&src).unwrap_or_else(|e| panic!("{e}"))
    })
}

/// Mirror configured plans into the `plans` table (features feed `check_feature`).
pub async fn sync_plans(pool: &PgPool) -> anyhow::Result<()> {
    let p = pricing();
    for (i, pl) in p.plans.iter().enumerate() {
        let mut features = serde_json::Map::new();
        for f in &pl.features { features.insert(f.clone(), json!(true)); }
        features.insert("api".into(), json!(true));
        let ai = p.fair_use["ai_requests_per_seat_month"][&pl.id].as_i64().unwrap_or(0);
        sqlx::query("INSERT INTO plans (id, name, monthly_price_eur, annual_price_eur, max_users, max_documents_per_month, max_storage_mb, ai_credits_per_month, features, public, sort)
                     VALUES ($1,$2,$3::numeric,$4::numeric,100000,1000000,$5,$6,$7,true,$8)
                     ON CONFLICT (id) DO UPDATE SET name=EXCLUDED.name, monthly_price_eur=EXCLUDED.monthly_price_eur, annual_price_eur=EXCLUDED.annual_price_eur,
                       max_users=EXCLUDED.max_users, max_documents_per_month=EXCLUDED.max_documents_per_month, max_storage_mb=EXCLUDED.max_storage_mb,
                       ai_credits_per_month=EXCLUDED.ai_credits_per_month, features=EXCLUDED.features, public=true, sort=EXCLUDED.sort")
            .bind(&pl.id).bind(&pl.name).bind(pl.monthly_per_user.to_string()).bind(pl.annual_per_user_month.to_string())
            .bind((p.fair_use["storage_gb_per_seat"].as_i64().unwrap_or(10) * 1024) as i32).bind(ai as i32).bind(Value::Object(features)).bind(i as i32).execute(pool).await?;
    }
    Ok(())
}

// ───────────── subscription state & entitlements ─────────────

#[derive(Debug, Clone, PartialEq)]
pub enum Access { Full, Grace { until: DateTime<Utc> }, ReadOnly { reason: &'static str } }

/// Pure access decision (unit-tested).
pub fn decide_access(status: &str, has_provider_sub: bool, trial_ends: Option<DateTime<Utc>>, period_end: Option<DateTime<Utc>>, grace_until: Option<DateTime<Utc>>, now: DateTime<Utc>) -> Access {
    match status {
        "internal" | "active" => Access::Full,
        "trialing" => match trial_ends { Some(t) if t <= now && !has_provider_sub => Access::ReadOnly { reason: "trial_ended" }, _ => Access::Full },
        "past_due" | "unpaid" => match grace_until { Some(g) if g > now => Access::Grace { until: g }, _ => Access::ReadOnly { reason: "payment_failed" } },
        "canceled" => match period_end { Some(p) if p > now => Access::Full, _ => Access::ReadOnly { reason: "subscription_canceled" } },
        "incomplete" => Access::Full, // first invoice being paid; Stripe expires it after 23h
        "paused" => Access::ReadOnly { reason: "subscription_paused" },
        _ => Access::ReadOnly { reason: "subscription_expired" },
    }
}

#[derive(Debug, Clone, sqlx::FromRow)]
pub struct Sub {
    pub org_id: Uuid, pub plan_id: String, pub billing_interval: String, pub status: String, pub seats: i32,
    pub trial_ends_at: Option<DateTime<Utc>>, pub current_period_end: Option<DateTime<Utc>>, pub cancel_at_period_end: bool,
    pub grace_until: Option<DateTime<Utc>>, pub provider_customer_id: Option<String>, pub provider_subscription_id: Option<String>,
    pub discount_code: Option<String>, pub founding: bool, pub last_event_at: Option<DateTime<Utc>>,
}
const SUB_COLS: &str = "org_id, plan_id, billing_interval, status, seats, trial_ends_at, current_period_end, cancel_at_period_end, grace_until, provider_customer_id, provider_subscription_id, discount_code, founding, last_event_at";

pub async fn load(pool: &PgPool, org: Uuid) -> AppResult<Option<Sub>> {
    Ok(sqlx::query_as::<_, Sub>(&format!("SELECT {SUB_COLS} FROM subscriptions WHERE org_id=$1")).bind(org).fetch_optional(pool).await?)
}

pub fn access_of(s: &Sub, now: DateTime<Utc>) -> Access {
    decide_access(&s.status, s.provider_subscription_id.is_some(), s.trial_ends_at, s.current_period_end, s.grace_until, now)
}

/// New organisation: Growth (configurable) trial, no card, no seat minimum.
pub async fn start_trial(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, org: Uuid) -> AppResult<()> {
    let t = &pricing().trial;
    sqlx::query("UPDATE organizations SET plan_id=$2 WHERE id=$1").bind(org).bind(&t.plan).execute(&mut **tx).await?;
    sqlx::query("INSERT INTO subscriptions (org_id, plan_id, status, seats, trial_ends_at) VALUES ($1,$2,'trialing',1, now() + make_interval(days => $3))
                 ON CONFLICT (org_id) DO NOTHING").bind(org).bind(&t.plan).bind(t.days as i32).execute(&mut **tx).await?;
    Ok(())
}

/// Paths a read-only organisation may still call with a mutating method (billing, account,
/// export, support). Everything else that writes gets HTTP 402.
pub fn mutation_allowed_when_locked(path: &str) -> bool {
    // routes are nested under /api/v1, so extractors may see the path with or without the prefix
    let path = path.strip_prefix("/api/v1").unwrap_or(path);
    const ALLOW: &[&str] = &["/billing", "/auth/", "/support", "/exports", "/notifications", "/account", "/onboarding", "/agent-approvals"];
    ALLOW.iter().any(|p| path.starts_with(p)) || path.ends_with("/export") || path.contains("/download")
}

/// Called by the `Auth` extractor for mutating requests. Cheap: one indexed row.
pub async fn enforce_write_access(pool: &PgPool, org: Uuid, path: &str) -> AppResult<()> {
    if mutation_allowed_when_locked(path) { return Ok(()); }
    let Some(s) = load(pool, org).await? else { return Ok(()) };
    if let Access::ReadOnly { reason } = access_of(&s, Utc::now()) {
        return Err(AppError::Billing(format!("{reason}: your workspace is read-only. Your documents are safe and can still be viewed and exported. Choose a plan in Settings → Billing to continue.")));
    }
    Ok(())
}

pub async fn seats_used(pool: &PgPool, org: Uuid) -> AppResult<i64> {
    Ok(sqlx::query_scalar("SELECT (SELECT count(*) FROM memberships WHERE org_id=$1) + (SELECT count(*) FROM invitations WHERE org_id=$1 AND accepted_at IS NULL AND expires_at > now())").bind(org).fetch_one(pool).await?)
}

/// Seat check before inviting. Trials and internal plans are not seat-limited; paid
/// subscriptions are limited to their purchased seats (add seats in Billing; prorated).
pub async fn check_seat_available(pool: &PgPool, org: Uuid) -> AppResult<()> {
    let Some(s) = load(pool, org).await? else { return Ok(()) };
    if matches!(s.status.as_str(), "trialing" | "internal") { return Ok(()); }
    let used = seats_used(pool, org).await?;
    if used >= s.seats as i64 { return Err(AppError::Billing(format!("seat_limit: all {} paid seat(s) are in use. Add a seat in Settings → Billing (charged pro rata) before inviting.", s.seats))); }
    Ok(())
}

/// Server-side entitlements for the UI and API clients.
pub async fn entitlements(pool: &PgPool, org: Uuid) -> AppResult<Value> {
    let p = pricing();
    let s = load(pool, org).await?;
    // organizations.plan_id is the entitlement source (kept in sync with the subscription)
    let plan_id: String = sqlx::query_scalar("SELECT plan_id FROM organizations WHERE id=$1").bind(org).fetch_one(pool).await?;
    let seats = s.as_ref().map(|s| s.seats as i64).unwrap_or(1);
    let used = seats_used(pool, org).await?;
    let features: Value = sqlx::query_scalar("SELECT features FROM plans WHERE id=$1").bind(&plan_id).fetch_optional(pool).await?.unwrap_or(json!({}));
    let now = Utc::now();
    let access = s.as_ref().map(|s| access_of(s, now)).unwrap_or(Access::Full);
    let docs_sent: i64 = sqlx::query_scalar("SELECT count(*) FROM documents WHERE org_id=$1 AND sent_at >= date_trunc('month', now())").bind(org).fetch_one(pool).await.unwrap_or(0);
    let ai_used: i64 = sqlx::query_scalar("SELECT count(*) FROM ai_requests WHERE org_id=$1 AND created_at >= date_trunc('month', now())").bind(org).fetch_one(pool).await.unwrap_or(0);
    let storage_bytes: i64 = sqlx::query_scalar("SELECT coalesce(sum(size_bytes),0)::bigint FROM files WHERE org_id=$1").bind(org).fetch_one(pool).await.unwrap_or(0);
    let limit_seats = if s.as_ref().is_some_and(|s| matches!(s.status.as_str(), "trialing" | "internal")) { used.max(seats) } else { seats };
    let fair = p.fair_use_for(&plan_id, limit_seats.max(1));
    Ok(json!({
        "plan": plan_id,
        "plan_name": p.plan(&plan_id).map(|x| x.name.clone()).unwrap_or(plan_id.clone()),
        "status": s.as_ref().map(|s| s.status.clone()).unwrap_or("internal".into()),
        "interval": s.as_ref().map(|s| s.billing_interval.clone()),
        "trial_ends_at": s.as_ref().and_then(|s| s.trial_ends_at),
        "trial_days_left": s.as_ref().and_then(|s| s.trial_ends_at).filter(|_| s.as_ref().is_some_and(|s| s.status == "trialing")).map(|t| ((t - now).num_hours().max(0) + 23) / 24),
        "current_period_end": s.as_ref().and_then(|s| s.current_period_end),
        "cancel_at_period_end": s.as_ref().map(|s| s.cancel_at_period_end).unwrap_or(false),
        "access": match &access { Access::Full => json!({"mode": "full"}), Access::Grace { until } => json!({"mode": "grace", "until": until}), Access::ReadOnly { reason } => json!({"mode": "read_only", "reason": reason}) },
        "seats": {"purchased": seats, "used": used},
        "features": features,
        "fair_use": {"limits": fair, "usage": {"documents_sent_this_month": docs_sent, "ai_requests_this_month": ai_used, "storage_gb": (storage_bytes as f64 / 1e9 * 100.0).round() / 100.0}},
        "founding": s.as_ref().map(|s| s.founding).unwrap_or(false),
        "has_payment_method": s.as_ref().map(|s| s.provider_subscription_id.is_some()).unwrap_or(false),
    }))
}

/// Fair-use guard for AI requests (per organisation per month, scales with seats).
pub async fn check_ai_fair_use(pool: &PgPool, org: Uuid) -> AppResult<()> {
    let e = entitlements(pool, org).await?;
    let used = e["fair_use"]["usage"]["ai_requests_this_month"].as_i64().unwrap_or(0);
    let plan = e["plan"].as_str().unwrap_or("");
    // plans outside the commercial config (legacy/internal: free, team, enterprise) keep their
    // per-organisation credit allowance from the plans table
    let limit = if pricing().plan(plan).is_some() { e["fair_use"]["limits"]["ai_requests_per_month"].as_i64().unwrap_or(0) }
        else { sqlx::query_scalar::<_, i32>("SELECT ai_credits_per_month FROM plans WHERE id=$1").bind(plan).fetch_optional(pool).await?.unwrap_or(0) as i64 };
    if limit > 0 && used >= limit { return Err(AppError::Limit(format!("fair-use limit reached: {limit} AI requests this month; it resets on the 1st, or add seats"))); }
    if limit == 0 { return Err(AppError::Limit("the AI assistant is not included in your plan".into())); }
    Ok(())
}

// ───────────── price preview (display only; the provider computes invoices) ─────────────

pub fn preview(plan: &str, interval: &str, seats: i64, percent_off: f64) -> Result<Value, String> {
    let p = pricing();
    if seats < p.seat_minimum { return Err(format!("minimum {} seat(s)", p.seat_minimum)); }
    let unit = p.unit_cents(plan, interval).ok_or("unknown plan or interval")?;
    let gross = unit * seats;
    let discount = ((gross as f64) * percent_off / 100.0).round() as i64;
    Ok(json!({"plan": plan, "interval": interval, "seats": seats, "unit_cents": unit, "subtotal_cents": gross, "discount_cents": discount, "total_before_tax_cents": gross - discount, "currency": p.currency, "tax": "calculated by the billing provider at checkout (VAT by customer location / reverse charge with a valid VAT number)"}))
}

// ───────────── provider client (Stripe Billing REST) ─────────────

pub struct Stripe { base: String, key: String }
impl Stripe {
    pub fn from_env() -> Option<Stripe> {
        let key = std::env::var("BILLING_STRIPE_SECRET_KEY").ok().filter(|k| !k.is_empty())?;
        Some(Stripe { base: std::env::var("BILLING_STRIPE_API_BASE").unwrap_or_else(|_| "https://api.stripe.com".into()).trim_end_matches('/').to_string(), key })
    }
    pub fn is_test_mode(&self) -> bool { self.key.starts_with("sk_test_") || self.key.starts_with("rk_test_") }
    fn client(&self) -> reqwest::Client {
        let mut b = reqwest::Client::builder().timeout(std::time::Duration::from_secs(30));
        if self.base.starts_with("http://127.0.0.1") || self.base.starts_with("http://localhost") { b = b.no_proxy(); }
        b.build().unwrap()
    }
    pub async fn post(&self, path: &str, form: &[(String, String)], idem: Option<&str>) -> Result<Value, String> {
        let mut rb = self.client().post(format!("{}{}", self.base, path)).basic_auth(&self.key, Some("")).header("Stripe-Version", "2025-03-31.basil").form(form);
        if let Some(k) = idem { rb = rb.header("Idempotency-Key", k); }
        Self::finish(rb.send().await.map_err(|e| format!("billing provider unreachable: {e}"))?).await
    }
    pub async fn get(&self, path: &str, q: &[(String, String)]) -> Result<Value, String> {
        let rb = self.client().get(format!("{}{}", self.base, path)).basic_auth(&self.key, Some("")).header("Stripe-Version", "2025-03-31.basil").query(q);
        Self::finish(rb.send().await.map_err(|e| format!("billing provider unreachable: {e}"))?).await
    }
    async fn finish(r: reqwest::Response) -> Result<Value, String> {
        let status = r.status();
        let v: Value = r.json().await.map_err(|e| format!("billing provider: invalid response: {e}"))?;
        if !status.is_success() { return Err(format!("billing provider error ({}): {}", status.as_u16(), v["error"]["message"].as_str().unwrap_or("unknown"))); }
        Ok(v)
    }
    /// Price id for a plan/interval by its lookup key `wd_<plan>_<interval>` (created by
    /// `wigmore-api billing-sync-catalog` in the owner's test-mode account).
    pub async fn price_id(&self, plan: &str, interval: &str) -> Result<String, String> {
        let lk = lookup_key(plan, interval);
        let v = self.get("/v1/prices", &[("lookup_keys[]".into(), lk.clone()), ("active".into(), "true".into())]).await?;
        v["data"][0]["id"].as_str().map(String::from).ok_or(format!("no active price with lookup key {lk}; run billing-sync-catalog"))
    }
}
pub fn lookup_key(plan: &str, interval: &str) -> String { format!("wd_{plan}_{interval}") }

/// Create products and per-seat prices for every configured plan (idempotent by lookup key).
pub async fn sync_catalog(s: &Stripe) -> Result<Vec<String>, String> {
    let p = pricing();
    let mut out = vec![];
    for pl in &p.plans {
        let prod_id = format!("wd_{}", pl.id);
        if s.get(&format!("/v1/products/{prod_id}"), &[]).await.is_err() {
            s.post("/v1/products", &[("id".into(), prod_id.clone()), ("name".into(), format!("Wigmore Doc {}", pl.name)), ("tax_code".into(), "txcd_10103001".into())], Some(&format!("prod-{prod_id}"))).await?;
        }
        for interval in ["monthly", "annual"] {
            let lk = lookup_key(&pl.id, interval);
            let unit = p.unit_cents(&pl.id, interval).unwrap();
            let existing = s.get("/v1/prices", &[("lookup_keys[]".into(), lk.clone())]).await?;
            if existing["data"][0]["unit_amount"].as_i64() == Some(unit) { out.push(format!("{lk}: unchanged")); continue; }
            s.post("/v1/prices", &[("product".into(), prod_id.clone()), ("currency".into(), p.currency.to_lowercase()), ("unit_amount".into(), unit.to_string()),
                ("recurring[interval]".into(), if interval == "annual" { "year".into() } else { "month".into() }), ("tax_behavior".into(), "exclusive".into()),
                ("lookup_key".into(), lk.clone()), ("transfer_lookup_key".into(), "true".into())], None).await?;
            out.push(format!("{lk}: {unit} cents"));
        }
    }
    Ok(out)
}

// ───────────── webhook verification & processing ─────────────

/// Stripe-Signature: `t=<unix>,v1=<hex hmac>[,v1=...]`, HMAC-SHA256 over `"{t}.{body}"`,
/// timestamp tolerance 300 s, constant-time comparison.
pub fn verify_signature(secret: &str, header: &str, body: &[u8], now: i64) -> Result<(), &'static str> {
    let mut t: Option<i64> = None; let mut sigs = vec![];
    for part in header.split(',') { match part.trim().split_once('=') { Some(("t", v)) => t = v.parse().ok(), Some(("v1", v)) => sigs.push(v.to_string()), _ => {} } }
    let t = t.ok_or("missing timestamp")?;
    if (now - t).abs() > 300 { return Err("timestamp outside tolerance"); }
    if sigs.is_empty() { return Err("missing v1 signature"); }
    let mut msg = format!("{t}.").into_bytes(); msg.extend_from_slice(body);
    let want = crate::security::hmac_sha256_hex(secret.as_bytes(), &msg);
    if sigs.iter().any(|s| crate::security::verify_hmac(secret.as_bytes(), &msg, s) && s.len() == want.len()) { Ok(()) } else { Err("signature mismatch") }
}

fn ts(v: &Value) -> Option<DateTime<Utc>> { v.as_i64().and_then(|t| Utc.timestamp_opt(t, 0).single()) }

async fn org_for_customer(pool: &PgPool, obj: &Value) -> AppResult<Option<Uuid>> {
    if let Some(o) = obj["metadata"]["org_id"].as_str().and_then(|s| Uuid::parse_str(s).ok()) { return Ok(Some(o)); }
    let cust = obj["customer"].as_str().or(obj["id"].as_str().filter(|i| i.starts_with("cus_"))).unwrap_or("");
    Ok(sqlx::query_scalar("SELECT org_id FROM subscriptions WHERE provider_customer_id=$1").bind(cust).fetch_optional(pool).await?)
}

/// Apply one verified event. Idempotent (event id stored once) and order-safe (subscription
/// snapshots older than the newest applied event are ignored). Returns the outcome label.
pub async fn process_event(st: &AppState, ev: &Value) -> AppResult<&'static str> {
    let id = ev["id"].as_str().ok_or(AppError::BadRequest("event id missing".into()))?;
    let typ = ev["type"].as_str().unwrap_or("");
    let created = ts(&ev["created"]).unwrap_or_else(Utc::now);
    let obj = &ev["data"]["object"];
    let org = org_for_customer(&st.pool, obj).await?;
    let inserted = sqlx::query("INSERT INTO billing_events (id, type, org_id, event_created, payload) VALUES ($1,$2,$3,$4,$5) ON CONFLICT (id) DO NOTHING")
        .bind(id).bind(typ).bind(org).bind(created).bind(ev).execute(&st.pool).await?.rows_affected();
    if inserted == 0 { return Ok("duplicate"); }
    let outcome = match apply(st, typ, obj, org, created).await {
        Ok(o) => o,
        Err(e) => { sqlx::query("UPDATE billing_events SET outcome='error', error=$2 WHERE id=$1").bind(id).bind(e.to_string()).execute(&st.pool).await?; return Err(e); }
    };
    sqlx::query("UPDATE billing_events SET outcome=$2 WHERE id=$1").bind(id).bind(outcome).execute(&st.pool).await?;
    Ok(outcome)
}

async fn apply(st: &AppState, typ: &str, obj: &Value, org: Option<Uuid>, created: DateTime<Utc>) -> AppResult<&'static str> {
    let Some(org) = org else { return Ok("ignored_unknown_customer") };
    match typ {
        "checkout.session.completed" => {
            if let (Some(c), Some(sub)) = (obj["customer"].as_str(), obj["subscription"].as_str()) {
                sqlx::query("UPDATE subscriptions SET provider_customer_id=$2, provider_subscription_id=coalesce(provider_subscription_id,$3), updated_at=now() WHERE org_id=$1").bind(org).bind(c).bind(sub).execute(&st.pool).await?;
            }
            Ok("applied")
        }
        "customer.subscription.created" | "customer.subscription.updated" | "customer.subscription.deleted" | "customer.subscription.paused" | "customer.subscription.resumed" => {
            let last: Option<DateTime<Utc>> = sqlx::query_scalar("SELECT last_event_at FROM subscriptions WHERE org_id=$1").bind(org).fetch_optional(&st.pool).await?.flatten();
            if last.is_some_and(|l| l > created) { return Ok("ignored_stale"); }
            apply_subscription_snapshot(st, org, obj, created).await?;
            Ok("applied")
        }
        "invoice.paid" | "invoice.payment_failed" | "invoice.finalized" | "invoice.voided" | "invoice.marked_uncollectible" | "invoice.updated" => {
            upsert_invoice(&st.pool, org, obj).await?;
            if typ == "invoice.payment_failed" {
                // grace period starts at the first failure and is not extended by retries
                sqlx::query("UPDATE subscriptions SET status=CASE WHEN status IN ('active','trialing') THEN 'past_due' ELSE status END, grace_until=coalesce(grace_until, now() + make_interval(days => $2)), updated_at=now() WHERE org_id=$1")
                    .bind(org).bind(grace_days()).execute(&st.pool).await?;
                crate::audit::record_pool(&st.pool, org, None, "billing", "billing.payment_failed", json!({"invoice": obj["id"], "attempt": obj["attempt_count"]})).await?;
                let _ = crate::routes::notify(&st.pool, org, None, "Payment failed", "We couldn't take your subscription payment. Update your card in Settings → Billing. Your data is safe and nothing is deleted.", Some("/settings/billing")).await;
            }
            if typ == "invoice.paid" {
                sqlx::query("UPDATE subscriptions SET grace_until=NULL, status=CASE WHEN status IN ('past_due','unpaid','incomplete') THEN 'active' ELSE status END, updated_at=now() WHERE org_id=$1").bind(org).execute(&st.pool).await?;
            }
            Ok("applied")
        }
        _ => Ok("ignored_type"),
    }
}

pub fn grace_days() -> i32 { std::env::var("BILLING_GRACE_DAYS").ok().and_then(|v| v.parse().ok()).unwrap_or(14) }

/// Map a provider subscription object onto our row (plan from the price lookup key).
pub async fn apply_subscription_snapshot(st: &AppState, org: Uuid, obj: &Value, created: DateTime<Utc>) -> AppResult<()> {
    let item = &obj["items"]["data"][0];
    let lk = item["price"]["lookup_key"].as_str().unwrap_or("");
    let (plan, interval) = parse_lookup_key(lk).ok_or(AppError::BadRequest(format!("subscription price has no recognised lookup key ('{lk}')")))?;
    if pricing().plan(&plan).is_none() { return Err(AppError::BadRequest(format!("unknown plan {plan}"))); }
    let seats = item["quantity"].as_i64().unwrap_or(1).max(1) as i32;
    let status = obj["status"].as_str().unwrap_or("incomplete");
    let status = if ["trialing","active","past_due","unpaid","canceled","incomplete","incomplete_expired","paused"].contains(&status) { status } else { "incomplete" };
    let period_end = ts(&item["current_period_end"]).or_else(|| ts(&obj["current_period_end"]));
    sqlx::query("UPDATE subscriptions SET plan_id=$2, billing_interval=$3, status=$4, seats=$5, current_period_end=$6, cancel_at_period_end=$7, canceled_at=$8,
                 trial_ends_at=CASE WHEN $4='trialing' THEN coalesce($9, trial_ends_at) ELSE trial_ends_at END,
                 provider_subscription_id=$10, provider_customer_id=coalesce($11, provider_customer_id), last_event_at=$12,
                 grace_until=CASE WHEN $4 IN ('active','trialing') THEN NULL ELSE grace_until END, updated_at=now() WHERE org_id=$1")
        .bind(org).bind(&plan).bind(&interval).bind(status).bind(seats).bind(period_end).bind(obj["cancel_at_period_end"].as_bool().unwrap_or(false)).bind(ts(&obj["canceled_at"]))
        .bind(ts(&obj["trial_end"])).bind(obj["id"].as_str()).bind(obj["customer"].as_str()).bind(created).execute(&st.pool).await?;
    sqlx::query("UPDATE organizations SET plan_id=$2 WHERE id=$1").bind(org).bind(&plan).execute(&st.pool).await?;
    crate::audit::record_pool(&st.pool, org, None, "billing", "billing.subscription_synced", json!({"plan": plan, "interval": interval, "status": status, "seats": seats})).await?;
    Ok(())
}

pub fn parse_lookup_key(lk: &str) -> Option<(String, String)> {
    let rest = lk.strip_prefix("wd_")?;
    let (plan, interval) = rest.rsplit_once('_')?;
    matches!(interval, "monthly" | "annual").then(|| (plan.to_string(), interval.to_string()))
}

async fn upsert_invoice(pool: &PgPool, org: Uuid, inv: &Value) -> AppResult<()> {
    let Some(id) = inv["id"].as_str() else { return Ok(()) };
    let tax: i64 = inv["total_taxes"].as_array().map(|a| a.iter().filter_map(|t| t["amount"].as_i64()).sum()).or(inv["tax"].as_i64()).unwrap_or(0);
    sqlx::query("INSERT INTO billing_invoices (id, org_id, number, status, currency, amount_due_cents, amount_paid_cents, tax_cents, hosted_invoice_url, invoice_pdf, period_start, period_end)
                 VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12)
                 ON CONFLICT (id) DO UPDATE SET number=EXCLUDED.number, status=EXCLUDED.status, amount_due_cents=EXCLUDED.amount_due_cents, amount_paid_cents=EXCLUDED.amount_paid_cents,
                   tax_cents=EXCLUDED.tax_cents, hosted_invoice_url=EXCLUDED.hosted_invoice_url, invoice_pdf=EXCLUDED.invoice_pdf, updated_at=now()")
        .bind(id).bind(org).bind(inv["number"].as_str()).bind(inv["status"].as_str().unwrap_or("open")).bind(inv["currency"].as_str().unwrap_or("eur"))
        .bind(inv["amount_due"].as_i64().unwrap_or(0)).bind(inv["amount_paid"].as_i64().unwrap_or(0)).bind(tax)
        .bind(inv["hosted_invoice_url"].as_str()).bind(inv["invoice_pdf"].as_str()).bind(ts(&inv["period_start"])).bind(ts(&inv["period_end"])).execute(pool).await?;
    Ok(())
}

/// Reconcile one organisation from the provider (source of truth). Used by the nightly job,
/// the admin "Reconcile" button and after a missed webhook.
pub async fn reconcile(st: &AppState, org: Uuid) -> AppResult<Value> {
    let s = load(&st.pool, org).await?.ok_or(AppError::NotFound)?;
    let Some(sub_id) = s.provider_subscription_id.clone() else { return Ok(json!({"reconciled": false, "reason": "no provider subscription"})) };
    let stripe = Stripe::from_env().ok_or(AppError::Conflict("billing provider not configured".into()))?;
    let obj = stripe.get(&format!("/v1/subscriptions/{sub_id}"), &[]).await.map_err(AppError::BadRequest)?;
    apply_subscription_snapshot(st, org, &obj, Utc::now()).await?;
    Ok(json!({"reconciled": true, "status": obj["status"]}))
}

/// Trial reminder / expiry sweep (worker): notifies 3 days before and on expiry. Never deletes.
pub async fn sweep(pool: &PgPool) -> AppResult<u64> {
    let rows: Vec<(Uuid, DateTime<Utc>)> = sqlx::query_as("SELECT org_id, trial_ends_at FROM subscriptions WHERE status='trialing' AND provider_subscription_id IS NULL AND trial_ends_at IS NOT NULL
        AND trial_ends_at < now() + interval '3 days' AND NOT EXISTS (SELECT 1 FROM notifications n WHERE n.org_id=subscriptions.org_id AND n.title LIKE 'Trial%' AND n.created_at > now() - interval '2 days')").fetch_all(pool).await?;
    let mut n = 0;
    for (org, ends) in rows {
        let (title, body) = if ends <= Utc::now() { ("Trial ended", "Your trial has ended. Your workspace is read-only until you choose a plan; nothing has been deleted.") } else { ("Trial ends soon", "Your trial ends in less than 3 days. Choose a plan in Settings → Billing to keep sending documents.") };
        crate::routes::notify(pool, org, None, title, body, Some("/settings/billing")).await?; n += 1;
    }
    let _ = Duration::zero();
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn bundled_pricing_valid() {
        let p = Pricing::parse(DEFAULT_PRICING).unwrap();
        assert_eq!(p.unit_cents("starter", "monthly"), Some(1900));
        assert_eq!(p.unit_cents("starter", "annual"), Some(18000));
        assert_eq!(p.unit_cents("growth", "annual"), Some(46800));
        assert_eq!(p.unit_cents("business", "monthly"), Some(8500));
        assert_eq!(p.trial.plan, "growth"); assert_eq!(p.trial.days, 14); assert!(!p.trial.card_required);
        assert_eq!(p.seat_minimum, 1);
        assert!(p.plan("business").unwrap().features.contains(&"sso".to_string()));
        assert!(!p.plan("growth").unwrap().features.contains(&"sso".to_string()));
    }
    #[test] fn invalid_pricing_rejected() {
        assert!(Pricing::parse(&DEFAULT_PRICING.replace("\"annual_per_user_month\": 15", "\"annual_per_user_month\": 25")).unwrap_err().contains("annual price exceeds"));
        assert!(Pricing::parse(&DEFAULT_PRICING.replace("\"plan\": \"growth\"", "\"plan\": \"platinum\"")).is_err());
    }
    #[test] fn previews() {
        let v = preview("growth", "monthly", 3, 0.0).unwrap(); assert_eq!(v["total_before_tax_cents"], 14700);
        let v = preview("growth", "annual", 3, 30.0).unwrap(); assert_eq!(v["subtotal_cents"], 140400); assert_eq!(v["discount_cents"], 42120); assert_eq!(v["total_before_tax_cents"], 98280);
        assert!(preview("growth", "weekly", 1, 0.0).is_err()); assert!(preview("growth", "monthly", 0, 0.0).is_err());
    }
    #[test] fn fair_use_scales_with_seats() {
        let p = pricing();
        assert_eq!(p.fair_use_for("growth", 4)["ai_requests_per_month"], 1200);
        assert_eq!(p.fair_use_for("starter", 4)["ai_requests_per_month"], 0);
        assert_eq!(p.fair_use_for("business", 2)["documents_sent_per_month"], 1000);
    }
    #[test] fn access_matrix() {
        let now = Utc::now(); let past = now - Duration::days(1); let fut = now + Duration::days(1);
        assert_eq!(decide_access("trialing", false, Some(fut), None, None, now), Access::Full);
        assert_eq!(decide_access("trialing", false, Some(past), None, None, now), Access::ReadOnly { reason: "trial_ended" });
        assert_eq!(decide_access("trialing", true, Some(past), None, None, now), Access::Full, "subscribed during trial: provider will bill at trial end");
        assert_eq!(decide_access("past_due", true, None, None, Some(fut), now), Access::Grace { until: fut });
        assert_eq!(decide_access("past_due", true, None, None, Some(past), now), Access::ReadOnly { reason: "payment_failed" });
        assert_eq!(decide_access("canceled", true, None, Some(fut), None, now), Access::Full);
        assert_eq!(decide_access("canceled", true, None, Some(past), None, now), Access::ReadOnly { reason: "subscription_canceled" });
        assert_eq!(decide_access("internal", false, None, None, None, now), Access::Full);
        assert_eq!(decide_access("active", true, None, None, None, now), Access::Full);
    }
    #[test] fn locked_paths() {
        assert!(mutation_allowed_when_locked("/api/v1/billing/checkout"));
        assert!(mutation_allowed_when_locked("/api/v1/auth/logout"));
        assert!(mutation_allowed_when_locked("/api/v1/support/requests"));
        assert!(!mutation_allowed_when_locked("/api/v1/documents"));
        assert!(!mutation_allowed_when_locked("/api/v1/documents/x/send"));
        assert!(mutation_allowed_when_locked("/billing/preview"), "nested router path");
        assert!(!mutation_allowed_when_locked("/documents"));
    }
    #[test] fn signature() {
        let body = br#"{"id":"evt_1"}"#; let now = 1_700_000_000;
        let sig = crate::security::hmac_sha256_hex(b"whsec_t", format!("{now}.{}", std::str::from_utf8(body).unwrap()).as_bytes());
        assert!(verify_signature("whsec_t", &format!("t={now},v1={sig}"), body, now + 10).is_ok());
        assert!(verify_signature("whsec_t", &format!("t={now},v1=deadbeef,v1={sig}"), body, now).is_ok(), "any v1 may match (secret rolling)");
        assert_eq!(verify_signature("whsec_t", &format!("t={now},v1={sig}"), body, now + 301), Err("timestamp outside tolerance"));
        assert_eq!(verify_signature("whsec_x", &format!("t={now},v1={sig}"), body, now), Err("signature mismatch"));
        assert_eq!(verify_signature("whsec_t", &format!("t={now},v1={sig}"), br#"{"id":"evt_2"}"#, now), Err("signature mismatch"));
        assert!(verify_signature("whsec_t", "v1=abc", body, now).is_err());
    }
    #[test] fn lookup_keys() {
        assert_eq!(parse_lookup_key("wd_growth_annual"), Some(("growth".into(), "annual".into())));
        assert_eq!(parse_lookup_key("wd_starter_monthly"), Some(("starter".into(), "monthly".into())));
        assert_eq!(parse_lookup_key("wd_growth_weekly"), None);
        assert_eq!(parse_lookup_key("other"), None);
    }
}
