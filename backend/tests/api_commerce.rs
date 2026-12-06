mod common;
use axum::{body::Body, http::{Request, StatusCode}};
use common::*;
use serde_json::json;

async fn catalogue(t: &T, o: &str) {
    t.product(o, "PLAT", "recurring", "45.00", "6.00").await;
    t.product(o, "ONB", "one_time", "2500.00", "1100.00").await;
}

#[tokio::test] async fn price_comes_from_price_book_not_client() { let t = setup().await; let (o, _, _) = t.org().await; catalogue(&t, &o).await;
    let (s, v) = t.post("/api/v1/quotes/calculate", &o, json!({"items":[{"sku":"PLAT","quantity":"10","unit_price":"0.01"}]})).await; assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["totals"]["mrr"], "450.00"); assert_eq!(v["totals"]["tax_total"], "103.50"); }
#[tokio::test] async fn quote_create_and_totals_definitions() { let t = setup().await; let (o, _, _) = t.org().await; catalogue(&t, &o).await;
    let (s, v) = t.post("/api/v1/quotes", &o, json!({"items":[{"sku":"PLAT","quantity":"20"},{"sku":"ONB","quantity":"1"}], "term_months": 24, "annual_uplift_pct": "5"})).await; assert_eq!(s, StatusCode::CREATED, "{v}");
    // MRR 900; Y1 10800 + Y2 11340 + onboarding 2500 = 24640
    assert_eq!(v["totals"]["tcv"], "24640.00"); assert_eq!(v["totals"]["acv"], "12320.00"); assert_eq!(v["totals"]["one_time_revenue"], "2500.00"); assert!(v["number"].as_str().unwrap().starts_with("Q-")); }
#[tokio::test] async fn customer_specific_price_book() { let t = setup().await; let (o, _, _) = t.org().await; catalogue(&t, &o).await;
    let (_, c) = t.post("/api/v1/companies", &o, json!({"name":"VIP"})).await; let (_, b) = t.post("/api/v1/price-books", &o, json!({"name":"VIP book","company_id": c["id"]})).await;
    let (_, prods) = t.get("/api/v1/products?q=PLAT", &o).await; let pid = prods[0]["id"].as_str().unwrap();
    t.put(&format!("/api/v1/price-books/{}/entries", b["id"].as_str().unwrap()), &o, json!({"product_id": pid, "unit_price":"40.00"})).await;
    let (_, v) = t.post("/api/v1/quotes/calculate", &o, json!({"company_id": c["id"], "items":[{"sku":"PLAT","quantity":"10"}]})).await; assert_eq!(v["totals"]["mrr"], "400.00");
    let (_, v) = t.post("/api/v1/quotes/calculate", &o, json!({"items":[{"sku":"PLAT","quantity":"10"}]})).await; assert_eq!(v["totals"]["mrr"], "450.00"); }
#[tokio::test] async fn tiered_product_via_api() { let t = setup().await; let (o, _, _) = t.org().await;
    t.post("/api/v1/products", &o, json!({"sku":"API","name":"API calls","charge_type":"one_time","pricing_model":"tiered","tiers":[{"up_to":"100","unit_price":"1.00"},{"up_to":null,"unit_price":"0.50"}]})).await;
    let (_, v) = t.post("/api/v1/quotes/calculate", &o, json!({"items":[{"sku":"API","quantity":"150"}]})).await; assert_eq!(v["totals"]["subtotal"], "125.00"); }
#[tokio::test] async fn dependency_enforced_via_api() { let t = setup().await; let (o, _, _) = t.org().await; catalogue(&t, &o).await;
    t.post("/api/v1/products", &o, json!({"sku":"ADDON","name":"Add-on","charge_type":"recurring","unit_price":"5","requires_skus":["PLAT"]})).await;
    let (s, v) = t.post("/api/v1/quotes/calculate", &o, json!({"items":[{"sku":"ADDON","quantity":"1"}]})).await; assert_eq!(s, StatusCode::BAD_REQUEST); assert!(v["message"].as_str().unwrap().contains("requires PLAT")); }
#[tokio::test] async fn bundle_components_included() { let t = setup().await; let (o, _, _) = t.org().await; catalogue(&t, &o).await;
    t.post("/api/v1/products", &o, json!({"sku":"STARTER","name":"Starter bundle","charge_type":"one_time","unit_price":"3000","bundle_skus":["ONB"]})).await;
    let (_, v) = t.post("/api/v1/quotes/calculate", &o, json!({"items":[{"sku":"STARTER","quantity":"1"}]})).await; let lines = v["totals"]["lines"].as_array().unwrap(); assert_eq!(lines.len(), 2); assert!(lines[1]["name"].as_str().unwrap().contains("bundled")); assert_eq!(v["totals"]["subtotal"], "3000.00"); }
#[tokio::test] async fn approval_flow_and_segregation() { let t = setup().await; let (o, _, _) = t.org().await; catalogue(&t, &o).await; let rep = t.member(&o, "member").await; let mgr = t.member(&o, "manager").await;
    let (_, q) = t.post("/api/v1/quotes", &rep, json!({"items":[{"sku":"PLAT","quantity":"10","discount":{"percent":"30"}}]})).await; let id = q["id"].as_str().unwrap();
    assert_eq!(q["totals"]["requires_approval"], true);
    let (_, s1) = t.post(&format!("/api/v1/quotes/{id}/submit"), &rep, json!({})).await; assert_eq!(s1["status"], "pending_approval");
    let (s, _) = t.post(&format!("/api/v1/quotes/{id}/decision"), &rep, json!({"decision":"approved"})).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = t.post(&format!("/api/v1/quotes/{id}/decision"), &mgr, json!({"decision":"approved","comment":"ok for Q4"})).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.put(&format!("/api/v1/quotes/{id}"), &rep, json!({"items":[{"sku":"PLAT","quantity":"1"}]})).await; assert_eq!(s, StatusCode::CONFLICT, "approved quote is locked");
    let (_, n) = t.get("/api/v1/notifications", &rep).await; assert!(n.as_array().unwrap().iter().any(|x| x["title"] == "Quote approved")); }
#[tokio::test] async fn auto_approval_within_policy() { let t = setup().await; let (o, _, _) = t.org().await; catalogue(&t, &o).await;
    let (_, q) = t.post("/api/v1/quotes", &o, json!({"items":[{"sku":"PLAT","quantity":"10"}]})).await; let (_, v) = t.post(&format!("/api/v1/quotes/{}/submit", q["id"].as_str().unwrap()), &o, json!({})).await; assert_eq!(v["status"], "approved"); }
#[tokio::test] async fn quote_versioning() { let t = setup().await; let (o, _, _) = t.org().await; catalogue(&t, &o).await;
    let (_, q) = t.post("/api/v1/quotes", &o, json!({"items":[{"sku":"PLAT","quantity":"10"}]})).await; let id = q["id"].as_str().unwrap();
    let (s, v) = t.post(&format!("/api/v1/quotes/{id}/versions"), &o, json!({})).await; assert_eq!(s, StatusCode::CREATED); assert_eq!(v["version"], 2);
    let (_, g) = t.get(&format!("/api/v1/quotes/{}", v["id"].as_str().unwrap()), &o).await; assert_eq!(g["versions"].as_array().unwrap().len(), 2); assert_eq!(g["number"], q["number"]);
    let (_, old) = t.get(&format!("/api/v1/quotes/{id}"), &o).await; assert_eq!(old["status"], "superseded"); }
#[tokio::test] async fn quote_to_document_requires_approval() { let t = setup().await; let (o, _, _) = t.org().await; catalogue(&t, &o).await;
    let (_, q) = t.post("/api/v1/quotes", &o, json!({"items":[{"sku":"PLAT","quantity":"10"}]})).await; let id = q["id"].as_str().unwrap();
    let (s, _) = t.post(&format!("/api/v1/quotes/{id}/document"), &o, json!({})).await; assert_eq!(s, StatusCode::CONFLICT);
    t.post(&format!("/api/v1/quotes/{id}/submit"), &o, json!({})).await; let (s, v) = t.post(&format!("/api/v1/quotes/{id}/document"), &o, json!({})).await; assert_eq!(s, StatusCode::CREATED);
    let (_, d) = t.get(&format!("/api/v1/documents/{}", v["document_id"].as_str().unwrap()), &o).await; assert!(d["content"].to_string().contains("€553.50"), "pricing table filled from engine: {}", d["content"]); }

// ───────── Payments ─────────
async fn approved_quote(t: &T, o: &str) -> String { catalogue(t, o).await; let (_, q) = t.post("/api/v1/quotes", o, json!({"items":[{"sku":"ONB","quantity":"1"}]})).await; let id = q["id"].as_str().unwrap().to_string(); t.post(&format!("/api/v1/quotes/{id}/submit"), o, json!({})).await; id }
async fn checkout(t: &T, o: &str, q: &str, key: &str) -> (StatusCode, serde_json::Value) {
    let (s, b, _) = t.raw(Request::builder().method("POST").uri("/api/v1/payments/checkout").header("authorization", format!("Bearer {o}")).header("content-type", "application/json").header("idempotency-key", key).body(Body::from(json!({"quote_id": q}).to_string())).unwrap()).await;
    (s, serde_json::from_slice(&b).unwrap_or_default())
}
#[tokio::test] async fn checkout_requires_idempotency_key() { let t = setup().await; let (o, _, _) = t.org().await; let q = approved_quote(&t, &o).await; let (s, _) = t.post("/api/v1/payments/checkout", &o, json!({"quote_id": q})).await; assert_eq!(s, StatusCode::BAD_REQUEST); }
#[tokio::test] async fn checkout_idempotent_replay() { let t = setup().await; let (o, _, _) = t.org().await; let q = approved_quote(&t, &o).await;
    let (s1, a) = checkout(&t, &o, &q, "key-1").await; let (s2, b) = checkout(&t, &o, &q, "key-1").await; assert_eq!(s1, StatusCode::CREATED); assert!(s2 == StatusCode::CREATED || s2 == StatusCode::OK, "replay returns the stored response"); assert_eq!(a["id"], b["id"]);
    assert_eq!(a["amount"], "3075.00", "amount from engine schedule (2500 + 23% VAT)");
    let (_, l) = t.get("/api/v1/payments", &o).await; assert_eq!(l.as_array().unwrap().len(), 1); }
#[tokio::test] async fn sandbox_payment_settles_once() { let t = setup().await; let (o, _, _) = t.org().await; let q = approved_quote(&t, &o).await; let (_, c) = checkout(&t, &o, &q, "k").await; let r = c["provider_ref"].as_str().unwrap(); let same = format!("evt_{}", uniq()); let other = format!("evt_{}", uniq());
    let (s, v) = t.req("POST", &format!("/api/v1/public/payments/{r}/sandbox-complete"), None, Some(json!({"event_id": same}))).await; assert_eq!(s, StatusCode::OK); assert_eq!(v["status"], "succeeded");
    let (_, v) = t.req("POST", &format!("/api/v1/public/payments/{r}/sandbox-complete"), None, Some(json!({"event_id": same}))).await; assert_eq!(v["duplicate"], true);
    let (_, v) = t.req("POST", &format!("/api/v1/public/payments/{r}/sandbox-complete"), None, Some(json!({"event_id": other}))).await; assert_eq!(v["no_change"], true, "already settled; no double settlement");
    let (_, qq) = t.get(&format!("/api/v1/quotes/{q}"), &o).await; assert_eq!(qq["status"], "accepted");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events WHERE action='payment.succeeded' AND details->>'payment'=$1").bind(c["id"].as_str().unwrap()).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(n, 1); }
#[tokio::test] async fn failed_then_retry_succeeds() { let t = setup().await; let (o, _, _) = t.org().await; let q = approved_quote(&t, &o).await; let (_, c) = checkout(&t, &o, &q, "k2").await; let r = c["provider_ref"].as_str().unwrap();
    let (_, v) = t.req("POST", &format!("/api/v1/public/payments/{r}/sandbox-complete"), None, Some(json!({"outcome":"fail"}))).await; assert_eq!(v["status"], "failed");
    let (_, v) = t.req("POST", &format!("/api/v1/public/payments/{r}/sandbox-complete"), None, Some(json!({}))).await; assert_eq!(v["status"], "succeeded"); }
#[tokio::test] async fn webhook_signature_enforced() { let t = setup().await;
    let raw = json!({"id": format!("evt_{}", uniq()),"type":"payment.succeeded","data":{"reference":"sbx_x"}}).to_string();
    let send = |sig: String| Request::builder().method("POST").uri("/api/v1/webhooks/payments/sandbox").header("x-wigmore-signature", sig).body(Body::from(raw.clone())).unwrap();
    let (s, _, _) = t.raw(send("t=1,v1=deadbeef".into())).await; assert_eq!(s, StatusCode::UNAUTHORIZED);
    let ts = chrono::Utc::now().timestamp(); let sig = wigmore_api::security::hmac_sha256_hex(b"wrong", format!("{ts}.{raw}").as_bytes());
    let (s, _, _) = t.raw(send(format!("t={ts},v1={sig}"))).await; assert_eq!(s, StatusCode::UNAUTHORIZED);
    let sig = wigmore_api::security::hmac_sha256_hex(b"whsec_test", format!("{ts}.{raw}").as_bytes());
    let (s, _, _) = t.raw(send(format!("t={ts},v1={sig}"))).await; assert_eq!(s, StatusCode::OK);
    let (s, _, _) = t.raw(Request::builder().method("POST").uri("/api/v1/webhooks/payments/unknown").body(Body::from("{}")).unwrap()).await; assert_eq!(s, StatusCode::NOT_FOUND); }

// ───────── Reports ─────────
#[tokio::test] async fn kpis_with_definitions() { let t = setup().await; let (o, _, _) = t.org().await; t.doc(&o).await;
    let (s, v) = t.get("/api/v1/reports/kpis?relative=last_30_days", &o).await; assert_eq!(s, StatusCode::OK); assert_eq!(v["values"]["documents_created"], 1);
    assert!(v["definitions"].as_array().unwrap().len() >= 10); assert!(v["definitions"].as_array().unwrap().iter().all(|d| d["calculation"].is_string() && d["date_scope"].is_string())); }
#[tokio::test] async fn custom_report_grouping_pivot_drilldown() { let t = setup().await; let (o, _, _) = t.org().await; catalogue(&t, &o).await;
    let (_, c1) = t.post("/api/v1/companies", &o, json!({"name":"Alpha"})).await; let (_, c2) = t.post("/api/v1/companies", &o, json!({"name":"Beta"})).await;
    t.post("/api/v1/quotes", &o, json!({"company_id": c1["id"], "items":[{"sku":"PLAT","quantity":"10"},{"sku":"ONB","quantity":"1"}]})).await;
    t.post("/api/v1/quotes", &o, json!({"company_id": c2["id"], "items":[{"sku":"PLAT","quantity":"5"}]})).await;
    let (_, r) = t.post("/api/v1/reports/run", &o, json!({"dataset":"quote_lines","metrics":["revenue"],"group_by":["product"],"relative":"all_time"})).await;
    let rows = r["rows"].as_array().unwrap(); assert_eq!(rows.len(), 2); assert_eq!(r["totals"]["revenue"], 3175.0);
    let (_, r) = t.post("/api/v1/reports/run", &o, json!({"dataset":"quote_lines","metrics":["revenue"],"group_by":["customer","product"],"relative":"all_time"})).await; assert_eq!(r["pivot"]["data"]["Alpha"]["Product ONB"], 2500.0);
    let (_, d) = t.post("/api/v1/reports/drilldown", &o, json!({"dataset":"quote_lines","relative":"all_time","drill":{"customer":"Beta"}})).await; assert_eq!(d["rows"].as_array().unwrap().len(), 1);
    let (_, v) = t.get("/api/v1/reports/validate", &o).await; assert_eq!(v["valid"], true, "{v}"); }
#[tokio::test] async fn report_exports() { let t = setup().await; let (o, _, _) = t.org().await; t.doc(&o).await;
    let ex = |fmt: &str| Request::builder().method("POST").uri("/api/v1/reports/export").header("authorization", format!("Bearer {o}")).header("content-type", "application/json").body(Body::from(json!({"dataset":"documents","metrics":["count"],"group_by":["status"],"relative":"all_time","format": fmt}).to_string())).unwrap();
    let (s, b, h) = t.raw(ex("csv")).await; assert_eq!(s, StatusCode::OK); assert!(h["content-type"].to_str().unwrap().starts_with("text/csv")); assert!(String::from_utf8_lossy(&b).starts_with("status,count") || String::from_utf8_lossy(&b).starts_with("count,status"));
    let (s, b, _) = t.raw(ex("xlsx")).await; assert_eq!(s, StatusCode::OK); assert!(b.starts_with(b"PK")); }
#[tokio::test] async fn report_rejects_injection() { let t = setup().await; let (o, _, _) = t.org().await;
    let (s, _) = t.post("/api/v1/reports/run", &o, json!({"dataset":"documents","metrics":["count(*) FROM users;--"]})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.post("/api/v1/reports/run", &o, json!({"dataset":"password_hashes"})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, v) = t.post("/api/v1/reports/run", &o, json!({"dataset":"documents","metrics":["count"],"filters":[{"field":"status","op":"eq","value":"x' OR '1'='1"}],"relative":"all_time"})).await; assert_eq!(s, StatusCode::OK); assert_eq!(v["rows"][0]["count"], 0); }
#[tokio::test] async fn saved_scheduled_report_sends() { let t = setup().await; let (o, _, _) = t.org().await;
    let (s, v) = t.post("/api/v1/reports/saved", &o, json!({"name":"Weekly docs","schedule":"weekly","recipients":["boss@x.dev"],"definition":{"dataset":"documents","metrics":["count"],"group_by":["status"],"relative":"last_7_days"}})).await; assert_eq!(s, StatusCode::CREATED);
    let (_, r) = t.post(&format!("/api/v1/reports/saved/{}/send", v["id"].as_str().unwrap()), &o, json!({})).await; assert_eq!(r["sent_to"], 1); }
#[tokio::test] async fn viewer_needs_reports_permission() { let t = setup().await; let (o, _, _) = t.org().await; let v = t.member(&o, "viewer").await; let (s, _) = t.get("/api/v1/reports/kpis", &v).await; assert_eq!(s, StatusCode::FORBIDDEN); }
