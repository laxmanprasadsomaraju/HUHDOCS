//! Subscription billing lifecycle. Provider calls go to stripe-mock (Stripe's official
//! OpenAPI-validating mock, MIT) on 127.0.0.1:12111 when it is running; webhook events are
//! signed exactly as Stripe signs them. This is contract-level verification, not a live
//! Stripe test-mode run (that needs the owner's test keys: see docs/PHASE4_BILLING_VERIFICATION.md).
mod common;
use axum::{body::Body, http::{Request, StatusCode}};
use common::*;
use serde_json::{json, Value};

const WHSEC: &str = "whsec_test_billing_secret";

fn env() {
    std::env::set_var("BILLING_STRIPE_WEBHOOK_SECRET", WHSEC);
    std::env::set_var("BILLING_STRIPE_SECRET_KEY", "sk_test_123");
    std::env::set_var("BILLING_STRIPE_API_BASE", "http://127.0.0.1:12111");
}
async fn stripe_mock_up() -> bool {
    reqwest::Client::builder().no_proxy().build().unwrap().get("http://127.0.0.1:12111/v1/customers").basic_auth("sk_test_123", Some("")).send().await.map(|r| r.status().is_success()).unwrap_or(false)
}

async fn send_event(t: &T, ev: &Value, secret: &str) -> (StatusCode, Value) {
    let body = ev.to_string();
    let ts = chrono::Utc::now().timestamp();
    let sig = wigmore_api::security::hmac_sha256_hex(secret.as_bytes(), format!("{ts}.{body}").as_bytes());
    let (s, b, _) = t.raw(Request::builder().method("POST").uri("/api/v1/billing/webhook").header("content-type", "application/json").header("stripe-signature", format!("t={ts},v1={sig}")).body(Body::from(body)).unwrap()).await;
    (s, serde_json::from_slice(&b).unwrap_or(Value::Null))
}

fn sub_event(id: &str, created: i64, org: &str, lk: &str, qty: i64, status: &str) -> Value {
    json!({"id": id, "type": "customer.subscription.updated", "created": created, "data": {"object": {
        "id": format!("sub_{org}"), "object": "subscription", "customer": format!("cus_{org}"), "status": status, "cancel_at_period_end": false,
        "metadata": {"org_id": org}, "current_period_end": created + 30 * 86400,
        "items": {"data": [{"id": "si_1", "quantity": qty, "current_period_end": created + 30 * 86400, "price": {"id": "price_x", "lookup_key": lk}}]}}}})
}

#[tokio::test]
async fn trial_then_subscription_lifecycle() {
    env();
    let t = setup().await;
    let (o, org, _) = t.org().await;

    // 1. registration starts a 14-day Growth trial with no card
    let (s, v) = t.get("/api/v1/billing", &o).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let e = &v["entitlements"];
    assert_eq!(e["plan"], "growth"); assert_eq!(e["status"], "trialing"); assert_eq!(e["access"]["mode"], "full");
    assert!(e["trial_days_left"].as_i64().unwrap() >= 13 && e["trial_days_left"].as_i64().unwrap() <= 14, "{e}");
    assert_eq!(e["has_payment_method"], false);
    assert_eq!(e["features"]["workflows"], true); assert!(e["features"]["sso"].is_null(), "SSO is Business-only");

    // 2. verified webhook: subscription becomes active on Growth annual, 3 seats
    let now = chrono::Utc::now().timestamp();
    let (s, r) = send_event(&t, &sub_event(&format!("evt_a_{org}"), now - 100, &org, "wd_growth_annual", 3, "active"), WHSEC).await;
    assert_eq!(s, StatusCode::OK, "{r}"); assert_eq!(r["outcome"], "applied");
    let (_, v) = t.get("/api/v1/billing", &o).await;
    let e = &v["entitlements"];
    assert_eq!(e["status"], "active"); assert_eq!(e["interval"], "annual"); assert_eq!(e["seats"]["purchased"], 3); assert_eq!(e["has_payment_method"], true);

    // 3. replay of the same event is a no-op; an older snapshot arriving late is ignored
    let (_, r) = send_event(&t, &sub_event(&format!("evt_a_{org}"), now - 100, &org, "wd_growth_annual", 3, "active"), WHSEC).await;
    assert_eq!(r["outcome"], "duplicate");
    let (_, r) = send_event(&t, &sub_event(&format!("evt_old_{org}"), now - 5000, &org, "wd_starter_monthly", 1, "canceled"), WHSEC).await;
    assert_eq!(r["outcome"], "ignored_stale");
    let (_, v) = t.get("/api/v1/billing", &o).await; assert_eq!(v["entitlements"]["plan"], "growth");

    // 4. forged / wrong-secret / stale-timestamp webhooks are rejected
    let (s, _) = send_event(&t, &sub_event(&format!("evt_forged_{org}"), now, &org, "wd_business_annual", 99, "active"), "whsec_wrong").await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let body = sub_event("evt_stale_ts", now, &org, "wd_business_annual", 99, "active").to_string();
    let old = now - 3600; let sig = wigmore_api::security::hmac_sha256_hex(WHSEC.as_bytes(), format!("{old}.{body}").as_bytes());
    let (s, _, _) = t.raw(Request::builder().method("POST").uri("/api/v1/billing/webhook").header("stripe-signature", format!("t={old},v1={sig}")).body(Body::from(body)).unwrap()).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);

    // 5. payment failure → grace period (still full access) → after grace: read-only, data kept
    let d0: i64 = sqlx::query_scalar("SELECT count(*) FROM documents WHERE org_id=$1::uuid").bind(&org).fetch_one(&t.st.pool).await.unwrap();
    let doc = t.doc(&o).await;
    let inv = json!({"id": format!("evt_f_{org}"), "type": "invoice.payment_failed", "created": now - 50, "data": {"object": {"id": format!("in_{org}"), "object": "invoice", "customer": format!("cus_{org}"), "status": "open", "amount_due": 140400, "amount_paid": 0, "currency": "eur", "attempt_count": 1, "number": "WD-0001", "metadata": {}}}});
    let (_, r) = send_event(&t, &inv, WHSEC).await; assert_eq!(r["outcome"], "applied", "{r}");
    let (_, v) = t.get("/api/v1/billing", &o).await;
    assert_eq!(v["entitlements"]["status"], "past_due"); assert_eq!(v["entitlements"]["access"]["mode"], "grace");
    assert_eq!(v["invoices"][0]["status"], "open");
    let (s, _) = t.post("/api/v1/documents", &o, json!({"title": "during grace"})).await; assert_eq!(s, StatusCode::CREATED);
    sqlx::query("UPDATE subscriptions SET grace_until = now() - interval '1 minute' WHERE org_id=$1::uuid").bind(&org).execute(&t.st.pool).await.unwrap();
    let (s, v) = t.post("/api/v1/documents", &o, json!({"title": "after grace"})).await;
    assert_eq!(s, StatusCode::PAYMENT_REQUIRED, "{v}"); assert_eq!(v["error"], "billing_required");
    let (s, _) = t.get(&format!("/api/v1/documents/{doc}"), &o).await; assert_eq!(s, StatusCode::OK, "documents stay readable");
    let (s, _, _) = t.raw(Request::builder().uri(format!("/api/v1/documents/{doc}/export.pdf")).header("authorization", format!("Bearer {o}")).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::OK, "export stays available");
    let d1: i64 = sqlx::query_scalar("SELECT count(*) FROM documents WHERE org_id=$1::uuid").bind(&org).fetch_one(&t.st.pool).await.unwrap();
    assert_eq!(d1, d0 + 2, "nothing deleted on payment failure");

    // 6. invoice paid → active again, writes allowed
    let paid = json!({"id": format!("evt_p_{org}"), "type": "invoice.paid", "created": now - 10, "data": {"object": {"id": format!("in_{org}"), "object": "invoice", "customer": format!("cus_{org}"), "status": "paid", "amount_due": 140400, "amount_paid": 140400, "currency": "eur", "number": "WD-0001", "hosted_invoice_url": "https://invoice.stripe.com/i/test", "total_taxes": [{"amount": 32292}]}}});
    let (_, r) = send_event(&t, &paid, WHSEC).await; assert_eq!(r["outcome"], "applied");
    let (_, v) = t.get("/api/v1/billing", &o).await;
    assert_eq!(v["entitlements"]["status"], "active"); assert_eq!(v["invoices"][0]["status"], "paid"); assert_eq!(v["invoices"][0]["tax_cents"], 32292);
    let (s, _) = t.post("/api/v1/documents", &o, json!({"title": "paid again"})).await; assert_eq!(s, StatusCode::CREATED);

    // 7. seats are enforced for paid subscriptions (members + pending invitations)
    let (_, r) = send_event(&t, &sub_event(&format!("evt_seats_{org}"), now - 5, &org, "wd_growth_annual", 1, "active"), WHSEC).await;
    assert_eq!(r["outcome"], "applied");
    let (s, v) = t.post("/api/v1/invitations", &o, json!({"email": format!("x-{}@test.dev", uniq()), "role": "member"})).await;
    assert_eq!(s, StatusCode::PAYMENT_REQUIRED, "{v}"); assert!(v["message"].as_str().unwrap().contains("seat_limit"));

    // 8. subscription deleted at period end → read-only, re-subscribe path available
    let mut del = sub_event(&format!("evt_del_{org}"), now - 1, &org, "wd_growth_annual", 1, "canceled");
    del["type"] = json!("customer.subscription.deleted");
    del["data"]["object"]["items"]["data"][0]["current_period_end"] = json!(now - 60);
    let (_, r) = send_event(&t, &del, WHSEC).await; assert_eq!(r["outcome"], "applied");
    let (_, v) = t.get("/api/v1/billing", &o).await;
    assert_eq!(v["entitlements"]["access"]["mode"], "read_only"); assert_eq!(v["entitlements"]["access"]["reason"], "subscription_canceled");
    let (s, _) = t.post("/api/v1/documents", &o, json!({"title": "x"})).await; assert_eq!(s, StatusCode::PAYMENT_REQUIRED);
}

#[tokio::test]
async fn trial_expiry_is_read_only_not_deleted() {
    env();
    let t = setup().await;
    let (o, org, _) = t.org().await;
    let doc = t.doc(&o).await;
    sqlx::query("UPDATE subscriptions SET trial_ends_at = now() - interval '1 hour' WHERE org_id=$1::uuid").bind(&org).execute(&t.st.pool).await.unwrap();
    let (_, v) = t.get("/api/v1/billing", &o).await;
    assert_eq!(v["entitlements"]["access"]["reason"], "trial_ended");
    let (s, v) = t.post("/api/v1/documents", &o, json!({"title": "blocked"})).await; assert_eq!(s, StatusCode::PAYMENT_REQUIRED, "{v}");
    let (s, _) = t.get(&format!("/api/v1/documents/{doc}"), &o).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.post("/api/v1/billing/preview", &o, json!({"plan": "growth", "interval": "monthly", "seats": 2})).await; assert_eq!(s, StatusCode::OK, "billing stays reachable");
}

#[tokio::test]
async fn public_pricing_and_preview_from_config() {
    env();
    let t = setup().await;
    let (s, v) = t.req("GET", "/api/v1/public/pricing", None, None).await;
    assert_eq!(s, StatusCode::OK);
    assert_eq!(v["trial"]["days"], 14); assert_eq!(v["trial"]["card_required"], false); assert_eq!(v["seat_minimum"], 1);
    let g = v["plans"].as_array().unwrap().iter().find(|p| p["id"] == "growth").unwrap();
    assert_eq!(g["annual_per_user_month"], 39.0); assert_eq!(g["monthly_per_user"], 49.0);
    let (o, _, _) = t.org().await;
    let (s, v) = t.post("/api/v1/billing/preview", &o, json!({"plan": "business", "interval": "annual", "seats": 2, "discount_code": "founding"})).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["subtotal_cents"], 165600); assert_eq!(v["discount_cents"], 49680);
    let (s, _) = t.post("/api/v1/billing/preview", &o, json!({"plan": "growth", "interval": "monthly", "seats": 1, "discount_code": "NOPE"})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
}

/// Requests to the provider are validated by stripe-mock against Stripe's OpenAPI spec.
#[tokio::test]
async fn checkout_portal_cancel_contract_with_stripe_mock() {
    env();
    if !stripe_mock_up().await { eprintln!("SKIP: stripe-mock not running on :12111"); return; }
    let t = setup().await;
    let (o, org, _) = t.org().await;
    let (s, v) = t.post("/api/v1/billing/checkout", &o, json!({"plan": "growth", "interval": "annual", "seats": 2, "discount_code": "FOUNDING"})).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert!(v["url"].as_str().unwrap().starts_with("https://"), "{v}");
    let cust: Option<String> = sqlx::query_scalar("SELECT provider_customer_id FROM subscriptions WHERE org_id=$1::uuid").bind(&org).fetch_one(&t.st.pool).await.unwrap();
    assert!(cust.unwrap().starts_with("cus_"));
    let (s, v) = t.post("/api/v1/billing/portal", &o, json!({})).await;
    assert_eq!(s, StatusCode::OK, "{v}"); assert!(v["url"].as_str().unwrap().starts_with("https://"));
    // cancel before any subscription exists is refused with a clear message
    let (s, v) = t.post("/api/v1/billing/cancel", &o, json!({})).await; assert_eq!(s, StatusCode::CONFLICT, "{v}");
    // attach a provider subscription then cancel at period end and reactivate
    sqlx::query("UPDATE subscriptions SET provider_subscription_id='sub_' || replace($1, '-', ''), status='active' WHERE org_id=$1::uuid").bind(&org).execute(&t.st.pool).await.unwrap();
    let (s, v) = t.post("/api/v1/billing/cancel", &o, json!({})).await; assert_eq!(s, StatusCode::OK, "{v}"); assert_eq!(v["cancel_at_period_end"], true);
    let (s, v) = t.post("/api/v1/billing/reactivate", &o, json!({})).await; assert_eq!(s, StatusCode::OK, "{v}"); assert_eq!(v["cancel_at_period_end"], false);
    // seat change below members is refused before calling the provider
    let (s, v) = t.post("/api/v1/billing/change", &o, json!({"seats": 0})).await; assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    let (s, v) = t.post("/api/v1/billing/change", &o, json!({"plan": "business", "seats": 2})).await; assert_eq!(s, StatusCode::OK, "{v}");
}

#[tokio::test]
async fn members_cannot_manage_billing() {
    env();
    let t = setup().await;
    let (o, _, _) = t.org().await;
    let m = t.member(&o, "member").await;
    let (s, _) = t.post("/api/v1/billing/checkout", &m, json!({"plan": "growth"})).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, v) = t.get("/api/v1/billing", &m).await; assert_eq!(s, StatusCode::OK); assert_eq!(v["invoices"], json!([]));
}

#[tokio::test]
async fn public_contact_status_and_support_queue() {
    let t = setup().await;
    let (s, v) = t.req("POST", "/api/v1/public/contact", None, Some(json!({"kind": "demo", "name": "Niamh", "email": "niamh@agency.ie", "company": "Agency Ltd", "message": "We send ~40 proposals a month"}))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}"); assert!(v["reference"].as_str().unwrap().starts_with("WD-"));
    let (s, _) = t.req("POST", "/api/v1/public/contact", None, Some(json!({"kind": "contact", "name": "x", "email": "not-an-email", "message": "hi"}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, v) = t.req("POST", "/api/v1/public/contact", None, Some(json!({"kind": "contact", "name": "bot", "email": "bot@x.io", "message": "spam", "website": "http://spam"}))).await;
    assert_eq!(s, StatusCode::ACCEPTED); assert!(v.get("reference").is_none(), "honeypot submissions are not stored");
    let (s, v) = t.req("GET", "/api/v1/public/status", None, None).await;
    assert_eq!(s, StatusCode::OK);
    assert!(["operational", "degraded", "down"].contains(&v["status"].as_str().unwrap()), "{v}");
    let names: Vec<&str> = v["components"].as_array().unwrap().iter().map(|c| c["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"Application & API") && names.contains(&"Document storage"), "{v}");
    assert_eq!(v["components"][0]["status"], "operational", "database is reachable in tests");
    // in-app support request, visible to its author, isolated from other orgs
    let (o, _, _) = t.org().await;
    let (s, v) = t.post("/api/v1/support/requests", &o, json!({"kind": "bug", "subject": "PDF export blank", "message": "Steps: …", "page": "/documents/1"})).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let id = v["id"].as_str().unwrap().to_string();
    let (_, list) = t.get("/api/v1/support/requests", &o).await; assert_eq!(list.as_array().unwrap().len(), 1);
    let (o2, _, _) = t.org().await;
    let (s, _) = t.get(&format!("/api/v1/support/requests/{id}"), &o2).await; assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = t.get("/api/v1/platform/support", &o).await; assert_eq!(s, StatusCode::FORBIDDEN, "queue is platform-admin only");
}

#[tokio::test]
async fn onboarding_checklist_reflects_real_progress() {
    let t = setup().await;
    let (o, _, _) = t.org().await;
    let (s, v) = t.get("/api/v1/onboarding", &o).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["total"], 10); assert_eq!(v["done"], 0, "fresh org has done nothing: {v}");
    assert!(v["time_to_first_send_seconds"].is_null());
    let _ = t.doc(&o).await;
    let (s, _) = t.post("/api/v1/contacts", &o, json!({"first_name": "Aoife", "last_name": "Kelly", "email": format!("a-{}@client.ie", uniq())})).await; assert!(s.is_success());
    let (_, v) = t.get("/api/v1/onboarding", &o).await;
    let done: Vec<&str> = v["steps"].as_array().unwrap().iter().filter(|s| s["done"] == true).map(|s| s["key"].as_str().unwrap()).collect();
    assert!(done.contains(&"proposal") && done.contains(&"contacts"), "{v}");
    assert!(!done.contains(&"send"));
    let (s, _) = t.post("/api/v1/onboarding/dismiss", &o, json!({})).await; assert_eq!(s, StatusCode::OK);
    let (_, v) = t.get("/api/v1/onboarding", &o).await; assert_eq!(v["dismissed"], true);
}

#[tokio::test]
async fn new_workspace_gets_removable_sample_data() {
    let t = setup().await;
    let email = format!("s{}@t.dev", uniq());
    let (s, v) = t.req("POST", "/api/v1/auth/register", None, Some(json!({"email": email, "name": "Owner", "organization": format!("Sample Org {}", uniq()), "password": "correct horse battery 9", "accept_terms": true}))).await;
    assert_eq!(s, StatusCode::CREATED, "{v}");
    let o = v["token"].as_str().unwrap().to_string();
    let (_, docs) = t.get("/api/v1/documents", &o).await;
    let list = docs.get("items").cloned().unwrap_or(docs.clone());
    let titles: Vec<String> = list.as_array().unwrap().iter().map(|d| d["title"].as_str().unwrap_or("").to_string()).collect();
    assert!(titles.iter().any(|x| x.starts_with("Sample proposal")), "{titles:?}");
    // the sample proposal carries engine-priced rows and the showcase blocks
    let id = list.as_array().unwrap().iter().find(|d| d["title"].as_str().unwrap_or("").starts_with("Sample proposal")).unwrap()["id"].as_str().unwrap().to_string();
    let (_, d) = t.get(&format!("/api/v1/documents/{id}"), &o).await; let c = d["content"].to_string();
    for k in ["tableOfContentsBlock", "pricingTable", "signatureField", "details", "blockMath", "columns", "coverPage"] { assert!(c.contains(k), "missing {k}"); }
    let (_, q) = t.get("/api/v1/quotes", &o).await; assert!(q.to_string().contains("Q-SAMPLE-"), "{q}");
    // onboarding ignores sample rows
    let (_, ob) = t.get("/api/v1/onboarding", &o).await;
    assert!(ob["steps"].as_array().unwrap().iter().filter(|s| ["contacts", "products", "proposal", "quote"].contains(&s["key"].as_str().unwrap_or(""))).all(|s| s["done"] == false), "{ob}");
    // remove: documents soft-deleted, the rest gone; adding again is refused (once per org)
    let (s, r) = t.delete("/api/v1/onboarding/sample-data", &o).await; assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(r["removed"]["documents"], 2); assert_eq!(r["removed"]["quotes"], 1); assert_eq!(r["removed"]["companies"], 3);
    let (_, docs) = t.get("/api/v1/documents", &o).await; assert!(!docs.to_string().contains("Sample proposal"));
    let (s, _) = t.post("/api/v1/onboarding/sample-data", &o, json!({})).await; assert_eq!(s, StatusCode::CONFLICT);
}
