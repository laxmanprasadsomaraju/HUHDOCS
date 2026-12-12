//! Signing extras: in-person, delegation, reassignment, SMS OTP (Twilio contract mock),
//! ID verification (Stripe Identity contract mock), template roles + settings inheritance,
//! bulk signed download, audit CSV, payment reminders.
mod common;
use axum::{body::Body, http::{Request, StatusCode}};
use common::*;
use serde_json::{json, Value};
use std::sync::OnceLock;

static MOCK: OnceLock<String> = OnceLock::new();
fn mock() -> String {
    MOCK.get_or_init(|| {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../scripts/mock-providers/server.mjs");
        let mut child = std::process::Command::new("node").arg(root).arg("0").stdout(std::process::Stdio::piped()).spawn().expect("node");
        use std::io::BufRead; let mut line = String::new();
        std::io::BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
        let base = format!("http://127.0.0.1:{}", line.trim().strip_prefix("MOCK_LISTENING ").unwrap());
        std::mem::forget(child);
        unsafe {
            std::env::set_var("INTEGRATIONS_MOCK_BASE", &base);
            std::env::set_var("SMS_PROVIDER", "twilio"); std::env::set_var("TWILIO_ACCOUNT_SID", "AC0123456789abcdef"); std::env::set_var("TWILIO_AUTH_TOKEN", "tw-token"); std::env::set_var("TWILIO_FROM", "+15005550006");
            std::env::set_var("STRIPE_IDENTITY_KEY", "sk_test_mock");
        }
        base
    }).clone()
}
fn http() -> reqwest::Client { reqwest::Client::builder().no_proxy().build().unwrap() }
async fn requests() -> Vec<Value> { http().get(format!("{}/__requests", mock())).send().await.unwrap().json().await.unwrap() }
fn sign_body() -> Value { json!({"consent": true, "signature": {"method": "typed", "value": "Signer Name"}}) }
fn tok(url: &str) -> String { url.rsplit('/').next().unwrap().split('?').next().unwrap().to_string() }
async fn latest_link(t: &T, email: &str) -> String {
    let body: String = sqlx::query_scalar("SELECT body FROM outbox_emails WHERE to_email=$1 ORDER BY created_at DESC LIMIT 1").bind(email).fetch_one(&t.st.pool).await.unwrap();
    body.split("/sign/").nth(1).unwrap().split_whitespace().next().unwrap().trim_end_matches('.').to_string()
}
async fn sent(t: &T, o: &str, recips: Value) -> (String, Value) {
    let id = t.doc(o).await;
    let (s, v) = t.post(&format!("/api/v1/documents/{id}/recipients"), o, json!({"signing_mode": "parallel", "recipients": recips})).await; assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = t.post(&format!("/api/v1/documents/{id}/send"), o, json!({})).await; assert_eq!(s, StatusCode::OK, "{v}");
    (id, v)
}
async fn audit_actions(t: &T, o: &str, id: &str) -> Vec<String> {
    let (_, c) = t.get(&format!("/api/v1/documents/{id}/certificate"), o).await;
    c["audit_trail"].as_array().unwrap().iter().map(|e| e["action"].as_str().unwrap().to_string()).collect()
}

#[tokio::test]
async fn in_person_signing_records_host() {
    mock(); let t = setup().await; let (o, _, owner_email) = t.org().await;
    let e = format!("walkin-{}@client.dev", uniq());
    let (id, _) = sent(&t, &o, json!([{"name": "Walk In", "email": e}])).await;
    let (_, d) = t.get(&format!("/api/v1/documents/{id}"), &o).await; let rid = d["recipients"][0]["id"].as_str().unwrap().to_string();
    let viewer = t.member(&o, "viewer").await;
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/recipients/{rid}/in-person"), &viewer, json!({})).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, v) = t.post(&format!("/api/v1/documents/{id}/recipients/{rid}/in-person"), &o, json!({})).await; assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["expires_in_minutes"], 30); assert!(v["url"].as_str().unwrap().contains("in_person=1"));
    let link = tok(v["url"].as_str().unwrap());
    let (s, v) = t.req("POST", &format!("/api/v1/public/sign/{link}/complete"), None, Some(sign_body())).await; assert_eq!(s, StatusCode::OK, "{v}"); assert_eq!(v["status"], "completed");
    let (_, c) = t.get(&format!("/api/v1/documents/{id}/certificate"), &o).await;
    let signed = c["audit_trail"].as_array().unwrap().iter().find(|e| e["action"] == "recipient.signed").unwrap().clone();
    assert_eq!(signed["details"]["in_person"]["host_email"], owner_email, "{signed}");
    assert!(audit_actions(&t, &o, &id).await.contains(&"recipient.in_person_started".to_string()));
    // signed recipient cannot be hosted again; draft documents cannot host
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/recipients/{rid}/in-person"), &o, json!({})).await; assert_eq!(s, StatusCode::CONFLICT);
}

#[tokio::test]
async fn delegation_and_reassignment() {
    mock(); let t = setup().await; let (o, _, _) = t.org().await;
    let (a, b) = (format!("ann-{}@client.dev", uniq()), format!("ben-{}@client.dev", uniq()));
    let (id, v) = sent(&t, &o, json!([{"name": "Ann Original", "email": a, "auth_method": "access_code", "access_code": "1234"}, {"name": "Ben Original", "email": b}])).await;
    let ann = tok(v["links"].as_array().unwrap().iter().find(|l| l["email"] == a).unwrap()["url"].as_str().unwrap());
    // recipient must verify before delegating
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{ann}/delegate"), None, Some(json!({"name": "Dee Legate", "email": "dee@client.dev"}))).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{ann}/verify"), None, Some(json!({"code": "1234"}))).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{ann}/delegate"), None, Some(json!({"name": "Ben Again", "email": b}))).await; assert_eq!(s, StatusCode::CONFLICT, "cannot delegate to an existing recipient");
    let dee = format!("dee-{}@client.dev", uniq());
    let (s, v) = t.req("POST", &format!("/api/v1/public/sign/{ann}/delegate"), None, Some(json!({"name": "Dee Legate", "email": dee, "reason": "On leave"}))).await; assert_eq!(s, StatusCode::OK, "{v}");
    let (s, _) = t.req("GET", &format!("/api/v1/public/sign/{ann}"), None, None).await; assert_eq!(s, StatusCode::UNAUTHORIZED, "old link invalidated");
    let dl = latest_link(&t, &dee).await;
    let (s, v) = t.req("GET", &format!("/api/v1/public/sign/{dl}"), None, None).await; assert_eq!(s, StatusCode::OK);
    assert_eq!(v["requires_verification"], true); assert_eq!(v["method"], "email_otp", "sender's access code does not carry over to the delegate");
    // sender reassigns Ben before he signs
    let (_, d) = t.get(&format!("/api/v1/documents/{id}"), &o).await;
    let ben = d["recipients"].as_array().unwrap().iter().find(|r| r["email"] == b).unwrap()["id"].as_str().unwrap().to_string();
    let cara = format!("cara-{}@client.dev", uniq());
    let (s, v) = t.post(&format!("/api/v1/documents/{id}/recipients/{ben}/reassign"), &o, json!({"name": "Cara New", "email": cara, "reason": "Ben left the company"})).await; assert_eq!(s, StatusCode::OK, "{v}");
    let cl = latest_link(&t, &cara).await;
    let (s, v) = t.req("POST", &format!("/api/v1/public/sign/{cl}/complete"), None, Some(sign_body())).await; assert_eq!(s, StatusCode::OK, "{v}");
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/recipients/{ben}/reassign"), &o, json!({"name": "Too Late", "email": "late@client.dev"})).await; assert_eq!(s, StatusCode::CONFLICT, "signed slot cannot be reassigned");
    let acts = audit_actions(&t, &o, &id).await;
    assert!(acts.contains(&"recipient.delegated".into()) && acts.contains(&"recipient.reassigned".into()), "{acts:?}");
    let (_, d) = t.get(&format!("/api/v1/documents/{id}"), &o).await;
    assert!(d["recipients"].as_array().unwrap().iter().any(|r| r["email"] == dee));
    // the original signers are told their link no longer works
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM outbox_emails WHERE to_email=$1 AND subject LIKE 'You are no longer a signer%'").bind(&a).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(n, 1);
    // template setting disables delegation
    sqlx::query("UPDATE documents SET allow_delegation=false WHERE id=$1::uuid").bind(&id).execute(&t.st.pool).await.unwrap();
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{dl}/delegate"), None, Some(json!({"name": "X Y", "email": "xy@client.dev"}))).await; assert!(s == StatusCode::FORBIDDEN, "{s}");
}

#[tokio::test]
async fn sms_otp_and_id_verification() {
    mock(); let t = setup().await; let (o, _, _) = t.org().await;
    // bad phone is refused at recipient entry
    let id = t.doc(&o).await;
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/recipients"), &o, json!({"recipients": [{"name": "Sam Sms", "email": "s@client.dev", "auth_method": "sms_otp", "phone": "087 123"}]})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let e = format!("sam-{}@client.dev", uniq()); let i = format!("ida-{}@client.dev", uniq());
    let (_, v) = sent(&t, &o, json!([{"name": "Sam Sms", "email": e, "auth_method": "sms_otp", "phone": "+353871234567"}, {"name": "Ida Verify", "email": i, "auth_method": "id_verification"}])).await;
    let links = v["links"].as_array().unwrap();
    let sam = tok(links.iter().find(|l| l["email"] == e).unwrap()["url"].as_str().unwrap());
    let (s, v) = t.req("POST", &format!("/api/v1/public/sign/{sam}/otp"), None, Some(json!({}))).await; assert_eq!(s, StatusCode::OK, "{v}"); assert_eq!(v["channel"], "sms"); assert_eq!(v["sent_to"], "+35•••67");
    let r = requests().await; let sms = r.iter().rev().find(|x| x["host"] == "api.twilio.com").unwrap();
    let body = sms["body_text"].as_str().unwrap(); assert!(body.contains("To=%2B353871234567"));
    let code: String = url::form_urlencoded::parse(body.as_bytes()).find(|(k, _)| k == "Body").unwrap().1.chars().filter(|c| c.is_ascii_digit()).take(6).collect();
    let stored: String = sqlx::query_scalar("SELECT body_redacted FROM sms_messages WHERE provider='twilio' ORDER BY id DESC LIMIT 1").fetch_one(&t.st.pool).await.unwrap(); assert!(!stored.contains(&code), "code never stored in clear");
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{sam}/verify"), None, Some(json!({"code": "000000"}))).await; assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{sam}/verify"), None, Some(json!({"code": code}))).await; assert_eq!(s, StatusCode::OK);
    let (s, v) = t.req("POST", &format!("/api/v1/public/sign/{sam}/complete"), None, Some(sign_body())).await; assert_eq!(s, StatusCode::OK, "{v}");
    // ID verification: blocked until the provider says verified
    let ida = tok(links.iter().find(|l| l["email"] == i).unwrap()["url"].as_str().unwrap());
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{ida}/complete"), None, Some(sign_body())).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, v) = t.req("POST", &format!("/api/v1/public/sign/{ida}/idv/start"), None, Some(json!({}))).await; assert_eq!(s, StatusCode::OK, "{v}");
    assert!(v["verification_url"].as_str().unwrap().starts_with("https://verify.stripe.com/")); let sess = v["session"].as_str().unwrap().to_string();
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{ida}/verify"), None, Some(json!({}))).await; assert_eq!(s, StatusCode::UNAUTHORIZED, "requires_input is not verified");
    http().post(format!("{}/api.stripe.com/__idv/{sess}/verified", mock())).send().await.unwrap();
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{ida}/verify"), None, Some(json!({}))).await; assert_eq!(s, StatusCode::OK);
    let (s, v) = t.req("POST", &format!("/api/v1/public/sign/{ida}/complete"), None, Some(sign_body())).await; assert_eq!(s, StatusCode::OK, "{v}"); assert_eq!(v["status"], "completed");
    let r = requests().await; let create = r.iter().find(|x| x["path"] == "/v1/identity/verification_sessions").unwrap();
    assert!(create["body_text"].as_str().unwrap().contains("type=document")); assert!(create["headers"]["idempotency-key"].is_string());
    let (_, caps) = t.get("/api/v1/signing/capabilities", &o).await; assert_eq!(caps["auth_methods"]["sms_otp"], true); assert_eq!(caps["auth_methods"]["kba"], false);
}

#[tokio::test]
async fn template_roles_settings_inheritance() {
    mock(); let t = setup().await; let (o, _, _) = t.org().await;
    let (s, v) = t.post("/api/v1/templates", &o, json!({"name": "Role template", "category": "Agreement", "content": {"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"Agreement"}]}]}})).await; assert_eq!(s, StatusCode::CREATED, "{v}");
    let tid = v["id"].as_str().unwrap().to_string();
    let (s, _) = t.put(&format!("/api/v1/templates/{tid}/settings"), &o, json!({"settings": {"signing_mode": "sequential", "nope": 1}})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, v) = t.put(&format!("/api/v1/templates/{tid}/settings"), &o, json!({"settings": {"signing_mode": "parallel", "expires_in_days": 7, "reminder_days": 2, "allow_delegation": false, "message": "Please sign our agreement"},
        "roles": [{"role": "Client", "kind": "signer", "signing_order": 1, "auth_method": "email_otp"}, {"role": "Finance", "kind": "approver", "signing_order": 2}, {"role": "Observer", "kind": "cc", "required": false}]})).await; assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = t.post("/api/v1/documents", &o, json!({"template_id": tid})).await; assert_eq!(s, StatusCode::CREATED); let id = v["id"].as_str().unwrap().to_string();
    let (_, d) = t.get(&format!("/api/v1/documents/{id}"), &o).await; assert_eq!(d["signing_mode"], "parallel"); assert_eq!(d["allow_delegation"], false); assert_eq!(d["reminder_days"], 2);
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/apply-template-roles"), &o, json!({"assignments": {"Client": {"name": "C Lient", "email": "c@x.dev"}}})).await; assert_eq!(s, StatusCode::BAD_REQUEST, "Finance is required");
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/apply-template-roles"), &o, json!({"assignments": {"Client": {"name": "C", "email": "c@x.dev"}, "Finance": {"name": "F", "email": "f@x.dev"}, "Ghost": {"name": "G", "email": "g@x.dev"}}})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let c = format!("client-{}@x.dev", uniq());
    let (s, v) = t.post(&format!("/api/v1/documents/{id}/apply-template-roles"), &o, json!({"assignments": {"Client": {"name": "Clara Client", "email": c}, "Finance": {"name": "Fin Ance", "email": format!("fin-{}@x.dev", uniq())}}})).await; assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["recipients"][0]["auth_method"], "email_otp"); assert_eq!(v["recipients"][1]["role"], "approver");
    let (s, r) = t.post(&format!("/api/v1/documents/{id}/recipients"), &o, json!({"recipients": v["recipients"]})).await; assert_eq!(s, StatusCode::OK, "{r}");
    let (s, v) = t.post(&format!("/api/v1/documents/{id}/send"), &o, json!({})).await; assert_eq!(s, StatusCode::OK, "{v}");
    let (_, d) = t.get(&format!("/api/v1/documents/{id}"), &o).await;
    let exp = chrono::DateTime::parse_from_rfc3339(d["expires_at"].as_str().unwrap()).unwrap(); let days = (exp.with_timezone(&chrono::Utc) - chrono::Utc::now()).num_hours();
    assert!((160..=170).contains(&days), "expires in 7 days from template, got {days}h");
    let subj: String = sqlx::query_scalar("SELECT body FROM outbox_emails WHERE to_email=$1 ORDER BY created_at DESC LIMIT 1").bind(&c).fetch_one(&t.st.pool).await.unwrap(); assert!(subj.contains("Please sign our agreement"));
    let role: Option<String> = sqlx::query_scalar("SELECT template_role FROM recipients WHERE email=$1").bind(&c).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(role.as_deref(), Some("Client"));
}

#[tokio::test]
async fn bulk_download_audit_csv_payment_reminders() {
    mock(); let t = setup().await; let (o, org, _) = t.org().await;
    let mut done = vec![];
    for _ in 0..2 { let e = format!("p-{}@client.dev", uniq()); let (id, v) = sent(&t, &o, json!([{"name": "Pat Signer", "email": e}])).await;
        let l = tok(v["links"][0]["url"].as_str().unwrap()); let (s, v) = t.req("POST", &format!("/api/v1/public/sign/{l}/complete"), None, Some(sign_body())).await; assert_eq!(s, StatusCode::OK, "{v}"); done.push(id); }
    let draft = t.doc(&o).await;
    let mut ids = done.clone(); ids.push(draft);
    let (s, b, h) = t.raw(Request::builder().method("POST").uri("/api/v1/documents/bulk-download").header("authorization", format!("Bearer {o}")).header("content-type", "application/json").body(Body::from(json!({"document_ids": ids}).to_string())).unwrap()).await;
    assert_eq!(s, StatusCode::OK); assert_eq!(h["content-type"], "application/zip"); assert_eq!(h["x-skipped-documents"], "1");
    let mut z = zip::ZipArchive::new(std::io::Cursor::new(b)).unwrap();
    assert_eq!(z.len(), 3, "2 PDFs + manifest");
    let names: Vec<String> = (0..z.len()).map(|i| z.by_index(i).unwrap().name().unwrap().to_string()).collect();
    assert!(names.contains(&"Test doc-signed.pdf".to_string()) && names.contains(&"Test doc-signed-2.pdf".to_string()), "{names:?}");
    let mut manifest = String::new(); { use std::io::Read; z.by_name("manifest.csv").unwrap().read_to_string(&mut manifest).unwrap(); }
    let mut pdf = vec![]; { use std::io::Read; z.by_name("Test doc-signed.pdf").unwrap().read_to_end(&mut pdf).unwrap(); }
    assert!(pdf.starts_with(b"%PDF")); assert!(manifest.contains(&wigmore_api::security::sha256_hex(&pdf)), "manifest hash matches the archived bytes");
    let (other, _, _) = t.org().await;
    let (s, _) = t.post("/api/v1/documents/bulk-download", &other, json!({"document_ids": done})).await; assert_eq!(s, StatusCode::BAD_REQUEST, "other tenant gets nothing");
    // audit CSV
    let (s, b, h) = t.raw(Request::builder().uri(format!("/api/v1/documents/{}/audit.csv", done[0])).header("authorization", format!("Bearer {o}")).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::OK); assert!(h["content-type"].to_str().unwrap().starts_with("text/csv"));
    let csv = String::from_utf8(b).unwrap(); assert!(csv.starts_with("id,occurred_at_utc,actor,action")); assert!(csv.contains("recipient.signed") && csv.contains("document.sent"));
    let member = t.member(&o, "member").await;
    let (s, _, _) = t.raw(Request::builder().uri("/api/v1/settings/audit-log/export.csv?from=2020-01-01").header("authorization", format!("Bearer {member}")).body(Body::empty()).unwrap()).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, b, _) = t.raw(Request::builder().uri("/api/v1/settings/audit-log/export.csv?from=2020-01-01&action=recipient.").header("authorization", format!("Bearer {o}")).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::OK); let csv = String::from_utf8(b).unwrap(); assert!(csv.lines().skip(1).all(|l| l.contains(",recipient.")), "action filter");
    let (s, _, _) = t.raw(Request::builder().uri("/api/v1/settings/audit-log/export.csv?from=yesterday").header("authorization", format!("Bearer {o}")).body(Body::empty()).unwrap()).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    // payment reminders: manual (rate limited hourly) and automatic after 3 days
    let orgid = uuid::Uuid::parse_str(&org).unwrap(); let payer = format!("payer-{}@client.dev", uniq());
    let pid: uuid::Uuid = sqlx::query_scalar("INSERT INTO payments (org_id, provider, provider_ref, amount, currency, status, idempotency_key, payer_email, created_at) VALUES ($1,'sandbox',$2,'99.00','EUR','pending',$2,$3, now() - interval '4 days') RETURNING id").bind(orgid).bind(format!("pay_{}", uniq())).bind(&payer).fetch_one(&t.st.pool).await.unwrap();
    let (s, v) = t.post(&format!("/api/v1/payments/{pid}/remind"), &o, json!({})).await; assert_eq!(s, StatusCode::OK, "{v}");
    let (s, _) = t.post(&format!("/api/v1/payments/{pid}/remind"), &o, json!({})).await; assert_eq!(s, StatusCode::CONFLICT, "manual reminders at most hourly");
    sqlx::query("UPDATE payments SET last_reminder_at=now() - interval '4 days' WHERE id=$1").bind(pid).execute(&t.st.pool).await.unwrap();
    let n = wigmore_api::routes::signing_ext::payment_reminders(&t.st, Some(orgid), None, false).await.unwrap(); assert_eq!(n, 1);
    let mails: Vec<String> = sqlx::query_scalar("SELECT body FROM outbox_emails WHERE to_email=$1").bind(&payer).fetch_all(&t.st.pool).await.unwrap();
    assert_eq!(mails.len(), 2); assert!(mails[0].contains("99.00 EUR") && mails[0].contains("/pay/pay_"));
    sqlx::query("UPDATE payments SET status='succeeded', last_reminder_at=now() - interval '9 days' WHERE id=$1").bind(pid).execute(&t.st.pool).await.unwrap();
    assert_eq!(wigmore_api::routes::signing_ext::payment_reminders(&t.st, Some(orgid), None, false).await.unwrap(), 0, "paid → no reminder");
}
