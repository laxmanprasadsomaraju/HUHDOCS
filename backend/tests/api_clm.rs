mod common;
use axum::http::StatusCode;
use common::*;
use serde_json::json;
use std::sync::{Arc, Mutex};

pub const MSA: &str = "This Master Services Agreement is effective as of 1 March 2025 between Wigmore Demo Ltd and Acme Robotics. The initial term of two (2) years. Thereafter the Agreement shall automatically renew for successive periods of one (1) year unless either party gives at least ninety (90) days' prior written notice. The Customer shall pay fees of €48,000.00 per year. Supplier shall deliver monthly service reports to the Customer. The supplier processes personal data on behalf of the Customer. This Agreement is governed by the laws of Ireland.";

// ───────── Contracts ─────────
#[tokio::test] async fn import_extract_confirm() { let t = setup().await; let (o, _, _) = t.org().await;
    let (s, v) = t.post("/api/v1/contracts/import", &o, json!({"title":"Acme MSA","text": MSA})).await; assert_eq!(s, StatusCode::CREATED, "{v}");
    let ex = v["extractions"].as_array().unwrap(); assert!(ex.iter().any(|e| e["field"] == "notice_period_days" && e["value"] == "90")); assert!(ex.iter().all(|e| e["excerpt"].is_string()));
    assert!(v["risks"].as_array().unwrap().iter().any(|r| r["title"] == "Personal data without DPA"));
    let id = v["id"].as_str().unwrap(); let (_, c) = t.get(&format!("/api/v1/contracts/{id}"), &o).await; assert!(c["expiration_date"].is_null(), "nothing applied before confirmation");
    for e in c["extractions"].as_array().unwrap().iter().filter(|e| ["expiration_date","notice_period_days","auto_renew","value"].contains(&e["field"].as_str().unwrap())) {
        let (s, _) = t.post(&format!("/api/v1/contracts/{id}/extractions/{}/confirm", e["id"].as_str().unwrap()), &o, json!({})).await; assert_eq!(s, StatusCode::OK); }
    let (_, c) = t.get(&format!("/api/v1/contracts/{id}"), &o).await; assert_eq!(c["expiration_date"], "2027-02-28"); assert_eq!(c["notice_period_days"], 90); assert_eq!(c["auto_renew"], true); assert_eq!(c["status"], "active");
    assert!(c["extractions"].as_array().unwrap().iter().any(|e| e["confirmed_by_name"].is_string())); assert!(!c["reminders"].as_array().unwrap().is_empty(), "renewal reminder scheduled"); }
#[tokio::test] async fn confirm_with_correction() { let t = setup().await; let (o, _, _) = t.org().await; let (_, v) = t.post("/api/v1/contracts/import", &o, json!({"text": MSA})).await; let id = v["id"].as_str().unwrap();
    let (_, c) = t.get(&format!("/api/v1/contracts/{id}"), &o).await; let e = c["extractions"].as_array().unwrap().iter().find(|e| e["field"] == "notice_period_days").unwrap().clone();
    t.post(&format!("/api/v1/contracts/{id}/extractions/{}/confirm", e["id"].as_str().unwrap()), &o, json!({"value":"60"})).await;
    let (_, c) = t.get(&format!("/api/v1/contracts/{id}"), &o).await; assert_eq!(c["notice_period_days"], 60); }
#[tokio::test] async fn obligations_amendments_renewals() { let t = setup().await; let (o, _, _) = t.org().await;
    let exp = (chrono::Utc::now().date_naive() + chrono::Duration::days(45)).to_string();
    let (_, c) = t.post("/api/v1/contracts", &o, json!({"title":"Support","effective_date":"2025-01-01","expiration_date": exp, "notice_period_days": 30, "value":"12000"})).await; let id = c["id"].as_str().unwrap();
    let (s, _) = t.post(&format!("/api/v1/contracts/{id}/obligations"), &o, json!({"description":"Quarterly report","due_date": (chrono::Utc::now().date_naive() + chrono::Duration::days(10)).to_string()})).await; assert_eq!(s, StatusCode::CREATED);
    let (_, r) = t.get("/api/v1/contracts/renewals?days=90", &o).await; assert!(r["items"].as_array().unwrap().iter().any(|x| x["id"] == id && x["bucket"] == "upcoming"));
    let new_exp = (chrono::Utc::now().date_naive() + chrono::Duration::days(400)).to_string();
    let (s, _) = t.post(&format!("/api/v1/contracts/{id}/amendments"), &o, json!({"summary":"Extend by a year","changes":{"expiration_date": new_exp, "value":"15000"}})).await; assert_eq!(s, StatusCode::CREATED);
    let (_, c) = t.get(&format!("/api/v1/contracts/{id}"), &o).await; assert_eq!(c["expiration_date"], new_exp); assert_eq!(c["amendments"][0]["changes"]["_before"]["value"], 12000.0);
    let (s, v) = t.post(&format!("/api/v1/contracts/{id}/renew"), &o, json!({})).await; assert_eq!(s, StatusCode::CREATED);
    let (_, old) = t.get(&format!("/api/v1/contracts/{id}"), &o).await; assert_eq!(old["status"], "renewed");
    let (s, _) = t.post(&format!("/api/v1/contracts/{id}/renew"), &o, json!({})).await; assert_eq!(s, StatusCode::CONFLICT);
    let (_, n) = t.get(&format!("/api/v1/contracts/{}", v["id"].as_str().unwrap()), &o).await; assert!(n["title"].as_str().unwrap().contains("renewal")); }
#[tokio::test] async fn risk_review_suggests_approved_clauses() { let t = setup().await; let (o, _, _) = t.org().await; let (_, v) = t.post("/api/v1/contracts/import", &o, json!({"text": MSA})).await;
    t.post("/api/v1/content-blocks", &o, json!({"name":"Automatic renewal opt-out clause","kind":"clause","approved":true})).await;
    let (_, r) = t.post(&format!("/api/v1/contracts/{}/risk-review", v["id"].as_str().unwrap()), &o, json!({})).await; assert!(r["disclaimer"].as_str().unwrap().contains("not legal advice")); assert_eq!(r["approved_replacement_clauses"].as_array().unwrap().len(), 1); }

// ───────── Forms ─────────
#[tokio::test] async fn public_form_validation_and_conditional() { let t = setup().await; let (o, _, _) = t.org().await;
    let (s, f) = t.post("/api/v1/forms", &o, json!({"name":"Lead","schema":{"fields":[{"key":"email","label":"Email","type":"email","required":true},{"key":"plan","label":"Plan","type":"select","options":["Team","Enterprise"]},{"key":"seats","label":"Seats","type":"number","required":true,"show_if":{"field":"plan","equals":"Enterprise"}}]}})).await; assert_eq!(s, StatusCode::CREATED); assert!(f["embed"].as_str().unwrap().contains("<iframe"));
    let slug = f["public_slug"].as_str().unwrap();
    let (s, g) = t.req("GET", &format!("/api/v1/public/forms/{slug}"), None, None).await; assert_eq!(s, StatusCode::OK); assert_eq!(g["schema"]["fields"].as_array().unwrap().len(), 3);
    let (s, _) = t.req("POST", &format!("/api/v1/public/forms/{slug}"), None, Some(json!({"data":{"email":"bad","plan":"Team"}}))).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.req("POST", &format!("/api/v1/public/forms/{slug}"), None, Some(json!({"data":{"email":"a@b.co","plan":"Enterprise"}}))).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.req("POST", &format!("/api/v1/public/forms/{slug}"), None, Some(json!({"data":{"email":"a@b.co","plan":"Team"}}))).await; assert_eq!(s, StatusCode::CREATED);
    let (_, subs) = t.get(&format!("/api/v1/forms/{}/submissions", f["id"].as_str().unwrap()), &o).await; assert_eq!(subs.as_array().unwrap().len(), 1);
    let (s, _) = t.req("POST", &format!("/api/v1/public/forms/{slug}"), None, Some(json!({"_hp":"bot","data":{}}))).await; assert_eq!(s, StatusCode::CREATED); let (_, subs) = t.get(&format!("/api/v1/forms/{}/submissions", f["id"].as_str().unwrap()), &o).await; assert_eq!(subs.as_array().unwrap().len(), 1, "honeypot submission dropped"); }

// ───────── Workflows ─────────
#[tokio::test] async fn workflow_validation() { let t = setup().await; let (o, _, _) = t.org().await;
    let (s, _) = t.post("/api/v1/workflows", &o, json!({"name":"x","trigger":"nope","definition":{"steps":[{"id":"a","type":"create_task"}]}})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.post("/api/v1/workflows", &o, json!({"name":"x","trigger":"document.created","definition":{"steps":[{"id":"a","type":"create_task","next":"missing"}]}})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let m = t.member(&o, "member").await; let (s, _) = t.post("/api/v1/workflows", &m, json!({"name":"x","trigger":"document.created","definition":{"steps":[{"id":"a","type":"ai_action","config":{"authorised":true}}]}})).await; assert_eq!(s, StatusCode::FORBIDDEN, "only admins authorise AI actions"); }
#[tokio::test] async fn workflow_branching_and_versions() { let t = setup().await; let (o, _, _) = t.org().await;
    let def = json!({"steps":[{"id":"c","type":"condition","config":{"field":"payload.title","op":"contains","value":"VIP"},"on_true":"t1","on_false":"t2"},{"id":"t1","type":"create_task","config":{"title":"VIP follow-up {{payload.title}}"}},{"id":"t2","type":"create_task","config":{"title":"Standard follow-up"}}]});
    let (_, w) = t.post("/api/v1/workflows", &o, json!({"name":"Route","trigger":"document.created","definition": def})).await; let wid = w["id"].as_str().unwrap();
    t.post("/api/v1/documents", &o, json!({"title":"VIP deal"})).await; t.post("/api/v1/documents", &o, json!({"title":"Small deal"})).await; t.drain().await;
    let (_, tasks) = t.get("/api/v1/tasks", &o).await; let titles: Vec<String> = tasks.as_array().unwrap().iter().map(|x| x["title"].as_str().unwrap().to_string()).collect();
    assert!(titles.contains(&"VIP follow-up VIP deal".to_string())); assert!(titles.contains(&"Standard follow-up".to_string()));
    let (_, runs) = t.get(&format!("/api/v1/workflows/{wid}/runs"), &o).await; assert_eq!(runs.as_array().unwrap().len(), 2); assert!(runs.as_array().unwrap().iter().all(|r| r["status"] == "succeeded" && r["workflow_version"] == 1));
    let (_, u) = t.put(&format!("/api/v1/workflows/{wid}"), &o, json!({"definition": def})).await; assert_eq!(u["version"], 2); }
#[tokio::test] async fn workflow_test_mode_simulates() { let t = setup().await; let (o, _, _) = t.org().await;
    let (_, w) = t.post("/api/v1/workflows", &o, json!({"name":"Mail","trigger":"form.submitted","definition":{"steps":[{"id":"e","type":"send_email","config":{"to":"{{payload.data.email}}","subject":"Hi","body":"x"},"next":"d"},{"id":"d","type":"delay","config":{"seconds":3600},"next":"k"},{"id":"k","type":"create_task","config":{"title":"t"}}]}})).await;
    let before: i64 = sqlx::query_scalar("SELECT count(*) FROM outbox_emails WHERE to_email='sim@x.dev'").fetch_one(&t.st.pool).await.unwrap();
    let (_, r) = t.post(&format!("/api/v1/workflows/{}/test", w["id"].as_str().unwrap()), &o, json!({"payload":{"data":{"email":"sim@x.dev"}}})).await; assert_eq!(r["run"]["log"][0]["status"], "simulated");
    let after: i64 = sqlx::query_scalar("SELECT count(*) FROM outbox_emails WHERE to_email='sim@x.dev'").fetch_one(&t.st.pool).await.unwrap(); assert_eq!(before, after, "test mode sends nothing");
    // parallel tests share the job queue (SKIP LOCKED), so another test's drain may be finishing our resume job: poll briefly.
    let mut runs = json!([]); for _ in 0..40 { t.drain().await; runs = t.get(&format!("/api/v1/workflows/{}/runs", w["id"].as_str().unwrap()), &o).await.1; if runs[0]["status"] == "succeeded" { break; } tokio::time::sleep(std::time::Duration::from_millis(100)).await; }
    assert_eq!(runs[0]["status"], "succeeded", "delay resumed in test mode: {}", runs[0]); }
#[tokio::test] async fn workflow_idempotent_on_duplicate_events() { let t = setup().await; let (o, org, _) = t.org().await;
    let (_, w) = t.post("/api/v1/workflows", &o, json!({"name":"Once","trigger":"payment.received","definition":{"steps":[{"id":"k","type":"create_task","config":{"title":"Thank customer"}}]}})).await;
    let org = uuid::Uuid::parse_str(&org).unwrap();
    for _ in 0..3 { wigmore_api::worker::emit(&t.st.pool, org, "payment.received", json!({"event_id":"pay-123","amount":"10"})).await.unwrap(); } t.drain().await;
    let (_, runs) = t.get(&format!("/api/v1/workflows/{}/runs", w["id"].as_str().unwrap()), &o).await; assert_eq!(runs.as_array().unwrap().len(), 1);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM tasks WHERE org_id=$1 AND title='Thank customer'").bind(org).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(n, 1); }
#[tokio::test] async fn workflow_failure_logged_and_retry_does_not_duplicate() { let t = setup().await; let (o, org, _) = t.org().await;
    let (_, w) = t.post("/api/v1/workflows", &o, json!({"name":"CRM","trigger":"document.created","definition":{"steps":[{"id":"t","type":"create_task","config":{"title":"Before CRM"},"next":"c"},{"id":"c","type":"update_crm","config":{"provider":"internal","contact_email":"missing@nowhere.dev","fields":{"title":"VIP"}}}]}})).await;
    t.doc(&o).await; t.drain().await;
    let (_, runs) = t.get(&format!("/api/v1/workflows/{}/runs", w["id"].as_str().unwrap()), &o).await; let run = &runs[0];
    assert_eq!(run["status"], "failed"); assert!(run["error"].as_str().unwrap().contains("no contact with email missing@nowhere.dev"), "{run}");
    // make the dependency available, retry: the completed step must not run again
    t.post("/api/v1/contacts", &o, json!({"first_name":"M","email":"missing@nowhere.dev"})).await;
    t.post(&format!("/api/v1/workflow-runs/{}/retry", run["id"].as_str().unwrap()), &o, json!({})).await; t.drain().await;
    let (_, runs) = t.get(&format!("/api/v1/workflows/{}/runs", w["id"].as_str().unwrap()), &o).await; assert_eq!(runs[0]["status"], "succeeded");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM tasks WHERE org_id=$1::uuid AND title='Before CRM'").bind(&org).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(n, 1); }
#[tokio::test] async fn incoming_webhook_and_signed_outgoing_webhook() { let t = setup().await; let (o, _, _) = t.org().await;
    let got: Arc<Mutex<Vec<(String, String)>>> = Arc::new(Mutex::new(vec![])); let g2 = got.clone();
    let app = axum::Router::new().route("/hook", axum::routing::post(move |h: axum::http::HeaderMap, body: String| { let g = g2.clone(); async move { g.lock().unwrap().push((h.get("x-wigmore-signature").map(|v| v.to_str().unwrap().to_string()).unwrap_or_default(), body)); "ok" } }));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap(); let addr = l.local_addr().unwrap(); tokio::spawn(async move { axum::serve(l, app).await.unwrap(); });
    let (s, ep) = t.post("/api/v1/webhook-endpoints", &o, json!({"url": format!("http://{addr}/hook"), "events":["document.created"]})).await; assert_eq!(s, StatusCode::CREATED); let secret = ep["secret"].as_str().unwrap().to_string();
    let (_, w) = t.post("/api/v1/workflows", &o, json!({"name":"Inbound","trigger":"webhook.incoming","definition":{"steps":[{"id":"k","type":"create_task","config":{"title":"Inbound {{payload.ref}}"}}]}})).await;
    let hook = w["webhook_url"].as_str().unwrap().to_string();
    let (s, _) = t.req("POST", &hook, None, Some(json!({"ref":"R-9"}))).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.req("POST", &hook.replace(hook.rsplit('/').next().unwrap(), "wrongsecret"), None, Some(json!({}))).await; assert_eq!(s, StatusCode::NOT_FOUND);
    t.doc(&o).await; t.drain().await;
    let (_, tasks) = t.get("/api/v1/tasks", &o).await; assert!(tasks.as_array().unwrap().iter().any(|x| x["title"] == "Inbound R-9"));
    let calls = got.lock().unwrap().clone(); assert_eq!(calls.len(), 1);
    let (sig, body) = &calls[0]; let ts = sig.split(',').next().unwrap().trim_start_matches("t="); let v1 = sig.split("v1=").nth(1).unwrap();
    assert!(wigmore_api::security::verify_hmac(secret.as_bytes(), format!("{ts}.{body}").as_bytes(), v1), "receiver can verify signature"); }
#[tokio::test] async fn ssrf_blocked_for_webhooks() { let mut t = setup().await; t.st.cfg.allow_private_webhooks = false; t.app = wigmore_api::app(t.st.clone()); let (o, _, _) = t.org().await;
    for url in ["http://169.254.169.254/latest/meta-data", "https://127.0.0.1/x", "https://10.0.0.5/", "file:///etc/passwd"] { let (s, _) = t.post("/api/v1/webhook-endpoints", &o, json!({"url": url})).await; assert_eq!(s, StatusCode::BAD_REQUEST, "{url}"); } }

// ───────── Deal rooms ─────────
#[tokio::test] async fn deal_room_portal() { let t = setup().await; let (o, _, _) = t.org().await; let id = t.doc(&o).await; let buyer = format!("buyer{}@client.dev", uniq());
    t.post(&format!("/api/v1/documents/{id}/recipients"), &o, json!({"recipients":[{"name":"Buyer","email": buyer}]})).await; t.post(&format!("/api/v1/documents/{id}/send"), &o, json!({})).await;
    let (s, r) = t.post("/api/v1/deal-rooms", &o, json!({"name":"Acme expansion","password":"open-sesame","video_url":"https://video.example/intro"})).await; assert_eq!(s, StatusCode::CREATED); let rid = r["id"].as_str().unwrap(); let slug = r["slug"].as_str().unwrap();
    t.post(&format!("/api/v1/deal-rooms/{rid}/documents"), &o, json!({"document_id": id})).await;
    let (_, sh) = t.post(&format!("/api/v1/deal-rooms/{rid}/stakeholders"), &o, json!({"name":"Buyer","email": buyer})).await; let key = sh["invite_url"].as_str().unwrap().split("k=").nth(1).unwrap().to_string();
    let (_, meta) = t.req("GET", &format!("/api/v1/public/rooms/{slug}"), None, None).await; assert_eq!(meta["password_required"], true);
    let (s, _) = t.req("POST", &format!("/api/v1/public/rooms/{slug}/unlock"), None, Some(json!({"email":"x@y.dev","password":"wrong"}))).await; assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, u) = t.req("POST", &format!("/api/v1/public/rooms/{slug}/unlock"), None, Some(json!({"key": key}))).await; assert_eq!(s, StatusCode::OK); let vt = u["token"].as_str().unwrap();
    let (s, c) = t.req("GET", &format!("/api/v1/public/rooms/{slug}/content?token={vt}"), None, None).await; assert_eq!(s, StatusCode::OK);
    assert!(c["documents"][0]["html"].as_str().unwrap().contains(&buyer), "watermarked with viewer"); assert!(c["documents"][0]["sign_url"].is_string()); assert!(c["notice"].as_str().unwrap().contains("screenshots"));
    let (s, _) = t.req("POST", &format!("/api/v1/public/rooms/{slug}/comments?token={vt}"), None, Some(json!({"body":"Can we do net-45?"}))).await; assert_eq!(s, StatusCode::OK);
    let mid = c["milestones"][0]["id"].as_str().unwrap(); let (s, m) = t.req("POST", &format!("/api/v1/public/rooms/{slug}/milestones/{mid}?token={vt}"), None, None).await; assert_eq!(s, StatusCode::OK); assert_eq!(m["done"], true);
    let (s, _) = t.req("GET", &format!("/api/v1/public/rooms/{slug}/content?token=forged.token"), None, None).await; assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (_, room) = t.get(&format!("/api/v1/deal-rooms/{rid}"), &o).await; assert_eq!(room["comments"].as_array().unwrap().len(), 1); assert_eq!(room["analytics"][0]["viewer"], buyer.as_str()); }
#[tokio::test] async fn deal_room_expiry() { let t = setup().await; let (o, _, _) = t.org().await; let (_, r) = t.post("/api/v1/deal-rooms", &o, json!({"name":"Old","expires_at":"2020-01-01T00:00:00Z"})).await;
    let (s, _) = t.req("GET", &format!("/api/v1/public/rooms/{}", r["slug"].as_str().unwrap()), None, None).await; assert_eq!(s, StatusCode::CONFLICT); }

// ───────── AI gateway ─────────
#[tokio::test] async fn ai_local_capabilities() { let t = setup().await; let (o, _, _) = t.org().await;
    let (s, v) = t.post("/api/v1/ai/summarise", &o, json!({"text": MSA})).await; assert_eq!(s, StatusCode::OK); assert_eq!(v["provider"], "local"); assert_eq!(v["data_sent_externally"], false); assert!(!v["result"]["summary"].as_array().unwrap().is_empty());
    let (_, v) = t.post("/api/v1/ai/extract_obligations", &o, json!({"text": MSA})).await; assert!(v["result"]["items"].as_array().unwrap().iter().all(|i| i["source_excerpt"].is_string() && i["confirmed"] == false));
    let (_, v) = t.post("/api/v1/ai/report_from_text", &o, json!({"question":"revenue by customer last 90 days"})).await; let def = v["result"]["report_definition"].clone();
    let (s, _) = t.post("/api/v1/reports/run", &o, def).await; assert_eq!(s, StatusCode::OK);
    let (s, v) = t.post("/api/v1/ai/translate", &o, json!({"text":"Hello","language":"German"})).await; assert_eq!(s, StatusCode::BAD_REQUEST); assert!(v["message"].as_str().unwrap().contains("No content has been sent")); }
#[tokio::test] async fn ai_proposal_is_draft_needing_review() { let t = setup().await; let (o, _, _) = t.org().await;
    let (_, v) = t.post("/api/v1/ai/generate_proposal", &o, json!({"company":"Acme","requirements":"SSO for 200 users; migration from PandaDoc; training"})).await; assert_eq!(v["requires_human_approval"], true);
    let (_, d) = t.get(&format!("/api/v1/documents/{}", v["result"]["document_id"].as_str().unwrap()), &o).await; assert_eq!(d["status"], "draft"); assert!(d["tags"].as_array().unwrap().contains(&json!("needs-review"))); assert!(!d["content"].to_string().contains("€")); }
#[tokio::test] async fn ai_credit_limit() { let t = setup().await; let (o, org, _) = t.org().await; sqlx::query("UPDATE plans SET ai_credits_per_month=50 WHERE id='free'").execute(&t.st.pool).await.unwrap(); sqlx::query("UPDATE organizations SET plan_id='free' WHERE id=$1::uuid").bind(&org).execute(&t.st.pool).await.unwrap();
    sqlx::query("INSERT INTO ai_requests (org_id, capability, provider) SELECT $1::uuid, 'summarise', 'local' FROM generate_series(1,50)").bind(&org).execute(&t.st.pool).await.unwrap();
    let (s, _) = t.post("/api/v1/ai/summarise", &o, json!({"text": MSA})).await; assert_eq!(s, StatusCode::PAYMENT_REQUIRED); }

// ───────── Integrations & migration ─────────
#[tokio::test] async fn connector_credentials_encrypted_and_honest_status() { let t = setup().await; let (o, org, _) = t.org().await;
    // OAuth providers refuse a bare API key and point to the OAuth flow
    let (s, v) = t.post("/api/v1/integrations/salesforce/connect", &o, json!({"api_key":"sf-secret-123"})).await; assert_eq!(s, StatusCode::BAD_REQUEST); assert!(v.to_string().contains("oauth/start"), "{v}");
    // a manually issued access token can be stored (encrypted) for evaluation
    let (s, v) = t.post("/api/v1/integrations/salesforce/connect", &o, json!({"access_token":"sf-secret-123", "config": {"instance_url": "https://acme.my.salesforce.com"}})).await; assert_eq!(s, StatusCode::OK, "{v}"); assert_eq!(v["status"], "connected");
    let enc: String = sqlx::query_scalar("SELECT encrypted_credentials FROM connectors WHERE org_id=$1::uuid AND provider='salesforce'").bind(&org).fetch_one(&t.st.pool).await.unwrap(); assert!(!enc.contains("sf-secret-123"));
    let (_, cat) = t.get("/api/v1/integrations", &o).await; assert!(!cat.to_string().contains("sf-secret-123"));
    assert!(cat.as_array().unwrap().iter().all(|c| c["live_verified"] == false), "no live verification claimed");
    let m = t.member(&o, "member").await; let (s, _) = t.post("/api/v1/integrations/hubspot/connect", &m, json!({"access_token":"x"})).await; assert_eq!(s, StatusCode::FORBIDDEN); }
#[tokio::test] async fn hubspot_crm_update_against_stub_server() { let t = setup().await; let (o, org, _) = t.org().await;
    // A local stub stands in for HubSpot's API so the real HTTP code path is exercised (not a live HubSpot account).
    let seen: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(vec![])); let s2 = seen.clone();
    let app = axum::Router::new().route("/api.hubapi.com/crm/v3/objects/contacts/{email}", axum::routing::patch(move |axum::extract::Path(e): axum::extract::Path<String>, h: axum::http::HeaderMap, body: String| { let s = s2.clone(); async move { s.lock().unwrap().push(format!("{e}|{}|{body}", h.get("authorization").unwrap().to_str().unwrap())); axum::Json(json!({"id":"1"})) } }));
    let l = tokio::net::TcpListener::bind("127.0.0.1:0").await.unwrap(); let addr = l.local_addr().unwrap(); tokio::spawn(async move { axum::serve(l, app).await.unwrap(); });
    unsafe { std::env::set_var("INTEGRATIONS_MOCK_BASE", format!("http://{addr}")); }
    let (s, v) = t.post("/api/v1/integrations/hubspot/connect", &o, json!({"access_token":"pat-test-token"})).await; assert_eq!(s, StatusCode::OK, "{v}");
    let r = wigmore_api::routes::integrations::crm_update(&t.st, uuid::Uuid::parse_str(&org).unwrap(), "hubspot", "jane@acme.dev", &json!({"lifecyclestage":"customer"})).await.unwrap(); assert_eq!(r.1["status"], 200);
    let calls = seen.lock().unwrap().clone(); assert_eq!(calls.len(), 1); assert!(calls[0].contains("Bearer pat-test-token")); assert!(calls[0].contains("lifecyclestage")); }
#[tokio::test] async fn pandadoc_migration() { let t = setup().await; let (o, _, _) = t.org().await;
    let payload = json!({"contacts":[{"id":"c1","email":"p1@acme.dev","first_name":"Pat","last_name":"One","company":"Acme"},{"id":"c2","email":"invalid"},{"id":"c3","email":"p1@acme.dev"}],
        "product_catalog":[{"uuid":"u1","sku":"PD-1","title":"Imported seat","price":"19.99","billing_type":"recurring"}],"templates":[{"name":"PD Proposal","content":"Hello {{client.company}}\n\nScope here"}]});
    let (s, v) = t.post("/api/v1/migration/pandadoc", &o, payload).await; assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["contacts"]["imported"], 1); assert_eq!(v["contacts"]["skipped"], 2); assert_eq!(v["products"]["imported"], 1); assert_eq!(v["templates"]["imported"], 1); assert!(v["limitations"].as_array().unwrap().len() >= 3);
    let (_, q) = t.post("/api/v1/quotes/calculate", &o, json!({"items":[{"sku":"PD-1","quantity":"2"}]})).await; assert_eq!(q["totals"]["mrr"], "39.98"); }

// ───────── Admin / GDPR / platform ─────────
#[tokio::test] async fn usage_and_metering() { let t = setup().await; let (o, _, _) = t.org().await; t.doc(&o).await; let (_, u) = t.get("/api/v1/settings/usage", &o).await; assert_eq!(u["documents_this_month"], 1); assert!(u["metered_this_month"]["documents_created"]["quantity"].as_i64().unwrap() >= 1); }
#[tokio::test] async fn org_export_contains_only_own_data() { let t = setup().await; let (a, _, _) = t.org().await; let (b, _, _) = t.org().await; let secret = format!("Secret{}", uniq()); t.post("/api/v1/documents", &b, json!({"title": secret})).await; t.doc(&a).await;
    let (s, v) = t.get("/api/v1/settings/gdpr/export", &a).await; assert_eq!(s, StatusCode::OK); assert!(!v.to_string().contains(&secret)); assert_eq!(v["data"]["documents"].as_array().unwrap().len(), 1); }
#[tokio::test] async fn plan_downgrade_guard() { let t = setup().await; let (o, org, _) = t.org().await; t.member(&o, "member").await; t.member(&o, "member").await;
    // trialing/paid orgs cannot switch plans directly (billing provider only)
    let (s, v) = t.post("/api/v1/settings/plan", &o, json!({"plan_id":"business"})).await; assert_eq!(s, StatusCode::CONFLICT); assert!(v["message"].as_str().unwrap().contains("Billing"));
    // internal orgs keep the direct switch, guarded by the user-count check
    sqlx::query("UPDATE subscriptions SET status='internal' WHERE org_id=$1::uuid").bind(&org).execute(&t.st.pool).await.unwrap();
    let (s, v) = t.post("/api/v1/settings/plan", &o, json!({"plan_id":"free"})).await; assert_eq!(s, StatusCode::CONFLICT); assert!(v["message"].as_str().unwrap().contains("users"), "{v}"); }
#[tokio::test] async fn branding_validation() { let t = setup().await; let (o, _, _) = t.org().await;
    let (s, _) = t.put("/api/v1/settings/organization", &o, json!({"brand_color":"red;}"})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.put("/api/v1/settings/organization", &o, json!({"custom_domain":"bad domain"})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.put("/api/v1/settings/organization", &o, json!({"brand_color":"#112233","custom_domain":"docs.acme.eu","retention_days":365})).await; assert_eq!(s, StatusCode::OK); }
#[tokio::test] async fn retention_keeps_signed_records() { let t = setup().await; let (o, org, _) = t.org().await; let d = t.doc(&o).await; let d2 = t.doc(&o).await;
    sqlx::query("UPDATE documents SET deleted_at=now()-interval '40 days' WHERE id=$1::uuid").bind(&d).execute(&t.st.pool).await.unwrap();
    sqlx::query("UPDATE documents SET deleted_at=now()-interval '40 days', status='completed' WHERE id=$1::uuid").bind(&d2).execute(&t.st.pool).await.unwrap();
    let (_, r) = t.post("/api/v1/settings/gdpr/retention/run", &o, json!({})).await; assert_eq!(r["documents_deleted"], 1);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM documents WHERE org_id=$1::uuid").bind(&org).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(n, 1); }
#[tokio::test] async fn org_deletion_requires_confirmation() { let t = setup().await; let (o, org, _) = t.org().await; t.doc(&o).await;
    let (s, _) = t.post("/api/v1/settings/organization/delete", &o, json!({"confirm_name":"nope"})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let name: String = sqlx::query_scalar("SELECT name FROM organizations WHERE id=$1::uuid").bind(&org).fetch_one(&t.st.pool).await.unwrap();
    let (s, _) = t.post("/api/v1/settings/organization/delete", &o, json!({"confirm_name": name})).await; assert_eq!(s, StatusCode::OK);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM documents WHERE org_id=$1::uuid").bind(&org).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(n, 0); }
#[tokio::test] async fn platform_admin_only() { let t = setup().await; let (o, _, _) = t.org().await; let (s, _) = t.get("/api/v1/platform/overview", &o).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (_, me) = t.get("/api/v1/auth/me", &o).await; sqlx::query("UPDATE users SET is_platform_admin=true WHERE id=$1::uuid").bind(me["user"]["id"].as_str().unwrap()).execute(&t.st.pool).await.unwrap();
    let (s, v) = t.get("/api/v1/platform/overview", &o).await; assert_eq!(s, StatusCode::OK); assert!(v["tenants"].as_i64().unwrap() >= 1); assert!(v["mrr_eur"].is_number());
    let (_, ts) = t.get("/api/v1/platform/tenants", &o).await; assert!(ts.as_array().unwrap()[0]["cost_eur_this_month"].is_number()); }
#[tokio::test] async fn suspended_tenant_blocked() { let t = setup().await; let (o, org, _) = t.org().await; sqlx::query("UPDATE organizations SET suspended=true WHERE id=$1::uuid").bind(&org).execute(&t.st.pool).await.unwrap(); let (s, _) = t.get("/api/v1/documents", &o).await; assert_eq!(s, StatusCode::UNAUTHORIZED); }
