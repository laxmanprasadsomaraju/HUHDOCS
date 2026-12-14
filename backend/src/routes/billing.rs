//! Subscription billing API (platform plans). See `crate::billing` for the model.
use crate::{audit, auth::Auth, billing::{self, Stripe}, error::{AppError, AppResult}, AppState};
use axum::{body::Bytes, extract::State, http::{HeaderMap, StatusCode}, routing::{get, post}, Json, Router};
use serde_json::{json, Value};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/public/pricing", get(public_pricing))
        .route("/billing", get(overview))
        .route("/billing/preview", post(preview))
        .route("/billing/checkout", post(checkout))
        .route("/billing/portal", post(portal))
        .route("/billing/change", post(change))
        .route("/billing/cancel", post(cancel))
        .route("/billing/reactivate", post(reactivate))
        .route("/billing/reconcile", post(reconcile))
        .route("/billing/webhook", post(webhook))
        .route("/platform/billing/discounts", get(list_discounts).post(create_discount))
        .route("/platform/billing/metrics", get(saas_metrics))
}

fn s(b: &Value, k: &str) -> Option<String> { b.get(k).and_then(|v| v.as_str()).map(|x| x.trim().to_string()).filter(|x| !x.is_empty()) }
fn stripe() -> AppResult<Stripe> { Stripe::from_env().ok_or(AppError::Conflict("billing is not configured on this server (BILLING_STRIPE_SECRET_KEY)".into())) }
fn platform(a: &Auth) -> AppResult<()> { if a.is_platform_admin { Ok(()) } else { Err(AppError::Forbidden("platform administrators only".into())) } }

/// Public commercial configuration (used by the marketing site and the in-app plan picker).
async fn public_pricing() -> Json<Value> {
    let p = billing::pricing();
    Json(json!({
        "currency": p.currency, "trial": {"plan": p.trial.plan, "days": p.trial.days, "card_required": p.trial.card_required}, "seat_minimum": p.seat_minimum,
        "plans": p.plans.iter().map(|pl| json!({"id": pl.id, "name": pl.name, "annual_per_user_month": pl.annual_per_user_month, "monthly_per_user": pl.monthly_per_user, "features": pl.features, "for": pl.audience, "highlight": pl.highlight})).collect::<Vec<_>>(),
        "fair_use": p.fair_use, "founding_offer": {"enabled": p.founding_offer.enabled, "percent_off": p.founding_offer.percent_off, "duration_months": p.founding_offer.duration_months},
        "prices_exclude_vat": true,
    }))
}

async fn overview(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    let ent = billing::entitlements(&st.pool, a.org_id).await?;
    let invoices: Value = if a.can("billing") {
        sqlx::query_scalar("SELECT coalesce(json_agg(i ORDER BY created_at DESC), '[]') FROM (SELECT id, number, status, currency, amount_due_cents, amount_paid_cents, tax_cents, hosted_invoice_url, invoice_pdf, period_start, period_end, created_at FROM billing_invoices WHERE org_id=$1 ORDER BY created_at DESC LIMIT 50) i").bind(a.org_id).fetch_one(&st.pool).await?
    } else { json!([]) };
    let provider = Stripe::from_env().map(|s| json!({"configured": true, "test_mode": s.is_test_mode()})).unwrap_or(json!({"configured": false}));
    Ok(Json(json!({"entitlements": ent, "invoices": invoices, "provider": provider})))
}

async fn discount_percent(st: &AppState, code: Option<&str>) -> AppResult<(f64, Option<(String, Option<i32>, bool)>)> {
    let Some(code) = code else { return Ok((0.0, None)) };
    let row: Option<(rust_decimal::Decimal, Option<i32>, Option<i32>, i32, bool, bool)> = sqlx::query_as("SELECT percent_off, duration_months, max_redemptions, redeemed, founding, active FROM billing_discounts WHERE code=$1").bind(code.to_uppercase()).fetch_optional(&st.pool).await?;
    let (pct, dur, max, used, founding, active) = row.ok_or(AppError::BadRequest("unknown discount code".into()))?;
    if !active || max.is_some_and(|m| used >= m) { return Err(AppError::BadRequest("this discount code is no longer available".into())); }
    Ok((pct.to_string().parse().unwrap_or(0.0), Some((code.to_uppercase(), dur, founding))))
}

async fn preview(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    let _ = a;
    let (pct, _) = discount_percent(&st, s(&b, "discount_code").as_deref()).await?;
    let seats = b["seats"].as_i64().unwrap_or(1);
    billing::preview(&s(&b, "plan").unwrap_or_default(), &s(&b, "interval").unwrap_or("monthly".into()), seats, pct).map(Json).map_err(AppError::BadRequest)
}

/// Mirror a discount code to the provider as a coupon (once) and return its id.
async fn ensure_coupon(st: &AppState, sp: &Stripe, code: &str, pct: f64, dur: Option<i32>) -> AppResult<String> {
    let existing: Option<String> = sqlx::query_scalar("SELECT provider_coupon_id FROM billing_discounts WHERE code=$1").bind(code).fetch_one(&st.pool).await?;
    if let Some(id) = existing { return Ok(id); }
    let mut form = vec![("id".to_string(), format!("wd_{}", code.to_lowercase())), ("percent_off".into(), pct.to_string()), ("name".into(), code.to_string())];
    match dur { Some(m) => { form.push(("duration".into(), "repeating".into())); form.push(("duration_in_months".into(), m.to_string())); } None => form.push(("duration".into(), "forever".into())) }
    let v = sp.post("/v1/coupons", &form, Some(&format!("coupon-{code}"))).await.map_err(AppError::BadRequest)?;
    let id = v["id"].as_str().unwrap_or_default().to_string();
    sqlx::query("UPDATE billing_discounts SET provider_coupon_id=$2 WHERE code=$1").bind(code).bind(&id).execute(&st.pool).await?;
    Ok(id)
}

async fn ensure_customer(st: &AppState, sp: &Stripe, a: &Auth) -> AppResult<String> {
    let sub = billing::load(&st.pool, a.org_id).await?.ok_or(AppError::NotFound)?;
    if let Some(c) = sub.provider_customer_id { return Ok(c); }
    let (name,): (String,) = sqlx::query_as("SELECT name FROM organizations WHERE id=$1").bind(a.org_id).fetch_one(&st.pool).await?;
    let v = sp.post("/v1/customers", &[("name".into(), name), ("email".into(), a.email.clone()), ("metadata[org_id]".into(), a.org_id.to_string())], Some(&format!("cust-{}", a.org_id))).await.map_err(AppError::BadRequest)?;
    let id = v["id"].as_str().ok_or(AppError::BadRequest("billing provider returned no customer id".into()))?.to_string();
    sqlx::query("UPDATE subscriptions SET provider_customer_id=$2, updated_at=now() WHERE org_id=$1 AND provider_customer_id IS NULL").bind(a.org_id).bind(&id).execute(&st.pool).await?;
    Ok(id)
}

/// Start a subscription: hosted Checkout (card details never touch our servers).
async fn checkout(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("billing")?;
    let plan = s(&b, "plan").ok_or(AppError::BadRequest("plan required".into()))?;
    let interval = s(&b, "interval").unwrap_or("monthly".into());
    let used = billing::seats_used(&st.pool, a.org_id).await?;
    let seats = b["seats"].as_i64().unwrap_or(used.max(1));
    if seats < used { return Err(AppError::BadRequest(format!("you have {used} members and pending invitations; choose at least {used} seats"))); }
    let (pct, disc) = discount_percent(&st, s(&b, "discount_code").as_deref()).await?;
    billing::preview(&plan, &interval, seats, pct).map_err(AppError::BadRequest)?;
    let sub = billing::load(&st.pool, a.org_id).await?.ok_or(AppError::NotFound)?;
    if sub.provider_subscription_id.is_some() && sub.status != "canceled" && sub.status != "incomplete_expired" { return Err(AppError::Conflict("a subscription already exists; use change plan or the billing portal".into())); }
    let sp = stripe()?;
    let customer = ensure_customer(&st, &sp, &a).await?;
    let price = sp.price_id(&plan, &interval).await.map_err(AppError::BadRequest)?;
    let app = &st.cfg.public_app_url;
    let mut form: Vec<(String, String)> = vec![
        ("mode".into(), "subscription".into()), ("customer".into(), customer), ("client_reference_id".into(), a.org_id.to_string()),
        ("line_items[0][price]".into(), price), ("line_items[0][quantity]".into(), seats.to_string()),
        ("success_url".into(), format!("{app}/settings/billing?checkout=success")), ("cancel_url".into(), format!("{app}/settings/billing?checkout=cancelled")),
        ("subscription_data[metadata][org_id]".into(), a.org_id.to_string()), ("tax_id_collection[enabled]".into(), "true".into()),
        ("customer_update[name]".into(), "auto".into()), ("customer_update[address]".into(), "auto".into()), ("billing_address_collection".into(), "required".into()),
    ];
    if std::env::var("BILLING_AUTOMATIC_TAX").as_deref() == Ok("true") { form.push(("automatic_tax[enabled]".into(), "true".into())); }
    // keep remaining trial days: billing starts when the trial would have ended
    if sub.status == "trialing" { if let Some(t) = sub.trial_ends_at.filter(|t| *t > chrono::Utc::now() + chrono::Duration::hours(48)) { form.push(("subscription_data[trial_end]".into(), t.timestamp().to_string())); } }
    if let Some((code, dur, _)) = &disc { let c = ensure_coupon(&st, &sp, code, pct, *dur).await?; form.push(("discounts[0][coupon]".into(), c)); }
    let idem = format!("checkout-{}-{plan}-{interval}-{seats}-{}", a.org_id, chrono::Utc::now().timestamp() / 300);
    let v = sp.post("/v1/checkout/sessions", &form, Some(&idem)).await.map_err(AppError::BadRequest)?;
    if let Some((code, _, founding)) = &disc {
        sqlx::query("UPDATE subscriptions SET discount_code=$2, founding=$3 WHERE org_id=$1").bind(a.org_id).bind(code).bind(*founding).execute(&st.pool).await?;
    }
    audit::record_pool(&st.pool, a.org_id, Some(a.user_id), &a.actor(), "billing.checkout_started", json!({"plan": plan, "interval": interval, "seats": seats, "discount": disc.as_ref().map(|d| d.0.clone())})).await?;
    Ok(Json(json!({"url": v["url"], "session_id": v["id"]})))
}

async fn portal(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("billing")?;
    let sp = stripe()?;
    let customer = ensure_customer(&st, &sp, &a).await?;
    let v = sp.post("/v1/billing_portal/sessions", &[("customer".into(), customer), ("return_url".into(), format!("{}/settings/billing", st.cfg.public_app_url))], None).await.map_err(AppError::BadRequest)?;
    Ok(Json(json!({"url": v["url"]})))
}

/// Upgrade, downgrade, change interval or seats — prorated by the provider.
async fn change(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("billing")?;
    let sub = billing::load(&st.pool, a.org_id).await?.ok_or(AppError::NotFound)?;
    let sub_id = sub.provider_subscription_id.clone().ok_or(AppError::Conflict("no paid subscription yet; start one with checkout".into()))?;
    let plan = s(&b, "plan").unwrap_or(sub.plan_id.clone());
    let interval = s(&b, "interval").unwrap_or(sub.billing_interval.clone());
    let seats = b["seats"].as_i64().unwrap_or(sub.seats as i64);
    let used = billing::seats_used(&st.pool, a.org_id).await?;
    if seats < used { return Err(AppError::BadRequest(format!("{used} seats are in use (members + pending invitations); remove members before reducing seats"))); }
    billing::preview(&plan, &interval, seats, 0.0).map_err(AppError::BadRequest)?;
    if plan != "business" && sub.plan_id == "business" {
        let sso_enforced: bool = sqlx::query_scalar("SELECT coalesce(bool_or(enforced), false) FROM sso_connections WHERE org_id=$1").bind(a.org_id).fetch_one(&st.pool).await?;
        if sso_enforced { return Err(AppError::Conflict("SSO is enforced for your organisation and is a Business feature; turn off SSO enforcement before downgrading".into())); }
    }
    let sp = stripe()?;
    let cur = sp.get(&format!("/v1/subscriptions/{sub_id}"), &[]).await.map_err(AppError::BadRequest)?;
    let item = cur["items"]["data"][0]["id"].as_str().ok_or(AppError::BadRequest("subscription has no item".into()))?.to_string();
    let price = sp.price_id(&plan, &interval).await.map_err(AppError::BadRequest)?;
    let form = vec![("items[0][id]".to_string(), item), ("items[0][price]".into(), price), ("items[0][quantity]".into(), seats.to_string()),
        ("proration_behavior".into(), "create_prorations".into()), ("payment_behavior".into(), "pending_if_incomplete".into())];
    let v = sp.post(&format!("/v1/subscriptions/{sub_id}"), &form, Some(&format!("change-{sub_id}-{plan}-{interval}-{seats}-{}", chrono::Utc::now().timestamp() / 60))).await.map_err(AppError::BadRequest)?;
    audit::record_pool(&st.pool, a.org_id, Some(a.user_id), &a.actor(), "billing.subscription_change_requested", json!({"from": {"plan": sub.plan_id, "interval": sub.billing_interval, "seats": sub.seats}, "to": {"plan": plan, "interval": interval, "seats": seats}})).await?;
    // the webhook is authoritative; apply the returned snapshot now so the UI is current
    if billing::parse_lookup_key(v["items"]["data"][0]["price"]["lookup_key"].as_str().unwrap_or("")).is_some() { billing::apply_subscription_snapshot(&st, a.org_id, &v, chrono::Utc::now()).await?; }
    Ok(Json(json!({"ok": true, "status": v["status"]})))
}

async fn set_cancel(st: &AppState, a: &Auth, at_end: bool) -> AppResult<Json<Value>> {
    a.require("billing")?;
    let sub = billing::load(&st.pool, a.org_id).await?.ok_or(AppError::NotFound)?;
    let Some(sub_id) = sub.provider_subscription_id.clone() else {
        return Err(AppError::Conflict(if at_end { "there is no paid subscription to cancel (trials end on their own)".into() } else { "no subscription to reactivate; choose a plan".into() }));
    };
    if !at_end && sub.status == "canceled" { return Err(AppError::Conflict("this subscription has ended; start a new one with checkout (your data is still here)".into())); }
    let sp = stripe()?;
    sp.post(&format!("/v1/subscriptions/{sub_id}"), &[("cancel_at_period_end".into(), at_end.to_string())], None).await.map_err(AppError::BadRequest)?;
    sqlx::query("UPDATE subscriptions SET cancel_at_period_end=$2, updated_at=now() WHERE org_id=$1").bind(a.org_id).bind(at_end).execute(&st.pool).await?;
    audit::record_pool(&st.pool, a.org_id, Some(a.user_id), &a.actor(), if at_end { "billing.cancel_scheduled" } else { "billing.reactivated" }, json!({"subscription": sub_id})).await?;
    Ok(Json(json!({"ok": true, "cancel_at_period_end": at_end, "access_until": sub.current_period_end})))
}
async fn cancel(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> { set_cancel(&st, &a, true).await }
async fn reactivate(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> { set_cancel(&st, &a, false).await }

async fn reconcile(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("billing")?;
    Ok(Json(billing::reconcile(&st, a.org_id).await?))
}

async fn webhook(State(st): State<AppState>, headers: HeaderMap, body: Bytes) -> AppResult<(StatusCode, Json<Value>)> {
    let secret = std::env::var("BILLING_STRIPE_WEBHOOK_SECRET").ok().filter(|x| !x.is_empty()).ok_or(AppError::NotFound)?;
    let sig = headers.get("stripe-signature").and_then(|v| v.to_str().ok()).unwrap_or("");
    if let Err(e) = billing::verify_signature(&secret, sig, &body, chrono::Utc::now().timestamp()) {
        tracing::warn!(reason = e, "billing webhook rejected");
        return Err(AppError::BadRequest(format!("invalid signature: {e}")));
    }
    let ev: Value = serde_json::from_slice(&body).map_err(|_| AppError::BadRequest("invalid JSON".into()))?;
    let outcome = billing::process_event(&st, &ev).await?;
    Ok((StatusCode::OK, Json(json!({"received": true, "outcome": outcome}))))
}

async fn list_discounts(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    platform(&a)?;
    Ok(Json(sqlx::query_scalar("SELECT coalesce(json_agg(d ORDER BY created_at DESC), '[]') FROM billing_discounts d").fetch_one(&st.pool).await?))
}
async fn create_discount(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    platform(&a)?;
    let code = s(&b, "code").ok_or(AppError::BadRequest("code required".into()))?.to_uppercase();
    if !code.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') || code.len() > 32 { return Err(AppError::BadRequest("code: letters, digits and dashes, max 32".into())); }
    let pct = b["percent_off"].as_f64().filter(|p| *p > 0.0 && *p <= 100.0).ok_or(AppError::BadRequest("percent_off must be in (0, 100]".into()))?;
    sqlx::query("INSERT INTO billing_discounts (code, percent_off, duration_months, max_redemptions, founding) VALUES ($1,$2::numeric,$3,$4,$5)")
        .bind(&code).bind(pct.to_string()).bind(b["duration_months"].as_i64().map(|x| x as i32)).bind(b["max_redemptions"].as_i64().map(|x| x as i32)).bind(b["founding"].as_bool().unwrap_or(false)).execute(&st.pool).await?;
    audit::record_pool(&st.pool, a.org_id, Some(a.user_id), &a.actor(), "billing.discount_created", json!({"code": code, "percent_off": pct})).await?;
    Ok((StatusCode::CREATED, Json(json!({"code": code}))))
}

/// Founding-customer offer from configuration: a code created once with the configured limit.
pub async fn ensure_founding_code(pool: &sqlx::PgPool) -> anyhow::Result<()> {
    let f = &billing::pricing().founding_offer;
    if !f.enabled { sqlx::query("UPDATE billing_discounts SET active=false WHERE code='FOUNDING'").execute(pool).await?; return Ok(()); }
    sqlx::query("INSERT INTO billing_discounts (code, percent_off, duration_months, max_redemptions, founding) VALUES ('FOUNDING',$1::numeric,$2,$3,true) ON CONFLICT (code) DO NOTHING")
        .bind(f.percent_off.to_string()).bind(f.duration_months as i32).bind(f.max_organisations as i32).execute(pool).await?;
    Ok(())
}

/// Owner dashboard: subscription metrics derived from mirrored provider state plus measured
/// platform costs. MRR uses list prices less recorded discounts; the provider's own reports
/// remain authoritative for revenue recognition.
async fn saas_metrics(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    platform(&a)?;
    let p = billing::pricing();
    let rows: Vec<(String, String, String, i32, Option<String>, bool)> = sqlx::query_as("SELECT plan_id, billing_interval, status, seats, discount_code, cancel_at_period_end FROM subscriptions").fetch_all(&st.pool).await?;
    let discounts: Vec<(String, rust_decimal::Decimal)> = sqlx::query_as("SELECT code, percent_off FROM billing_discounts").fetch_all(&st.pool).await?;
    let pct = |c: &Option<String>| c.as_ref().and_then(|c| discounts.iter().find(|d| &d.0 == c)).map(|d| d.1.to_string().parse::<f64>().unwrap_or(0.0)).unwrap_or(0.0);
    let (mut mrr_cents, mut seats_paid, mut active, mut trialing, mut past_due, mut canceling) = (0f64, 0i64, 0i64, 0i64, 0i64, 0i64);
    for (plan, interval, status, seats, code, cape) in &rows {
        match status.as_str() {
            "active" | "past_due" => {
                let unit = p.unit_cents(plan, interval).unwrap_or(0) as f64;
                let monthly = if interval == "annual" { unit / 12.0 } else { unit };
                mrr_cents += monthly * (*seats as f64) * (1.0 - pct(code) / 100.0);
                seats_paid += *seats as i64; active += 1;
                if status == "past_due" { past_due += 1; }
                if *cape { canceling += 1; }
            }
            "trialing" => trialing += 1,
            _ => {}
        }
    }
    let churned_30d: i64 = sqlx::query_scalar("SELECT count(*) FROM subscriptions WHERE status='canceled' AND canceled_at > now() - interval '30 days'").fetch_one(&st.pool).await?;
    let converted_30d: i64 = sqlx::query_scalar("SELECT count(DISTINCT org_id) FROM billing_events WHERE type='customer.subscription.created' AND received_at > now() - interval '30 days'").fetch_one(&st.pool).await?;
    let trials_started_30d: i64 = sqlx::query_scalar("SELECT count(*) FROM subscriptions WHERE trial_ends_at IS NOT NULL AND created_at > now() - interval '30 days'").fetch_one(&st.pool).await?;
    let failed_30d: i64 = sqlx::query_scalar("SELECT count(*) FROM billing_events WHERE type='invoice.payment_failed' AND received_at > now() - interval '30 days'").fetch_one(&st.pool).await?;
    let variable_cost: f64 = sqlx::query_scalar::<_, Option<rust_decimal::Decimal>>("SELECT sum(quantity * unit_cost_eur) FROM usage_records WHERE occurred_at > now() - interval '30 days'").fetch_one(&st.pool).await?.map(|d| d.to_string().parse().unwrap_or(0.0)).unwrap_or(0.0)
        + sqlx::query_scalar::<_, Option<rust_decimal::Decimal>>("SELECT sum(cost_eur) FROM ai_requests WHERE created_at > now() - interval '30 days'").fetch_one(&st.pool).await?.map(|d| d.to_string().parse().unwrap_or(0.0)).unwrap_or(0.0);
    let fixed: f64 = std::env::var("PLATFORM_FIXED_COST_EUR_MONTHLY").ok().and_then(|v| v.parse().ok()).unwrap_or(0.0);
    let mrr = mrr_cents / 100.0;
    let margin = if mrr > 0.0 { Some(((mrr - variable_cost - fixed) / mrr * 1000.0).round() / 10.0) } else { None };
    Ok(Json(json!({
        "currency": p.currency, "mrr": (mrr * 100.0).round() / 100.0, "arr": (mrr * 12.0 * 100.0).round() / 100.0,
        "subscriptions": {"active": active, "trialing": trialing, "past_due": past_due, "scheduled_to_cancel": canceling, "paid_seats": seats_paid},
        "last_30_days": {"trials_started": trials_started_30d, "conversions": converted_30d, "churned": churned_30d, "failed_payments": failed_30d,
            "logo_churn_rate_percent": if active + churned_30d > 0 { Some(((churned_30d as f64) / ((active + churned_30d) as f64) * 1000.0).round() / 10.0) } else { None }},
        "costs_last_30_days": {"variable_eur": (variable_cost * 100.0).round() / 100.0, "fixed_eur": fixed},
        "gross_margin_percent": margin,
        "notes": "MRR from list prices less recorded discount codes, excluding VAT. Costs: metered email/SMS/storage/AI usage plus PLATFORM_FIXED_COST_EUR_MONTHLY."
    })))
}

