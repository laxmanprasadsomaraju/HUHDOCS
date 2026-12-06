mod common;
use axum::{body::Body, http::{Request, StatusCode}};
use common::*;
use serde_json::{json, Value};

async fn send_two(t: &T, o: &str, mode: &str) -> (String, Vec<String>) {
    let id = t.doc(o).await;
    let (s, v) = t.post(&format!("/api/v1/documents/{id}/recipients"), o, json!({"signing_mode": mode, "recipients": [
        {"name":"Alice Signer","email": format!("alice{}@client.dev", uniq()), "signing_order": 1},
        {"name":"Bob Signer","email": format!("bob{}@client.dev", uniq()), "signing_order": 2}]})).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = t.post(&format!("/api/v1/documents/{id}/send"), o, json!({"message":"Please sign"})).await;
    assert_eq!(s, StatusCode::OK, "{v}");
    (id, v["links"].as_array().unwrap().iter().map(|l| T::token_from(l["url"].as_str().unwrap())).collect())
}
fn sign_body() -> Value { json!({"consent": true, "signature": {"method": "typed", "value": "Signer Name"}}) }
async fn latest_link(t: &T, email_like: &str) -> String {
    let body: String = sqlx::query_scalar("SELECT body FROM outbox_emails WHERE to_email LIKE $1 ORDER BY created_at DESC LIMIT 1").bind(format!("{email_like}%")).fetch_one(&t.st.pool).await.unwrap();
    body.split("/sign/").nth(1).unwrap().split_whitespace().next().unwrap().trim_end_matches('.').to_string()
}

#[tokio::test] async fn sequential_signing_full_flow() { let t = setup().await; let (o, _, _) = t.org().await; let (id, links) = send_two(&t, &o, "sequential").await;
    assert_eq!(links.len(), 1, "sequential sends only to first signer");
    let (s, v) = t.req("GET", &format!("/api/v1/public/sign/{}", links[0]), None, None).await; assert_eq!(s, StatusCode::OK); assert!(v["html"].as_str().unwrap().contains("Hello Acme")); assert!(v["document_hash"].as_str().unwrap().len() == 64);
    let (_, d) = t.get(&format!("/api/v1/documents/{id}"), &o).await; assert_eq!(d["status"], "viewed");
    let (s, v) = t.req("POST", &format!("/api/v1/public/sign/{}/complete", links[0]), None, Some(sign_body())).await; assert_eq!(s, StatusCode::OK, "{v}"); assert_eq!(v["status"], "partially_signed");
    let bob = latest_link(&t, "bob").await;
    let (s, v) = t.req("POST", &format!("/api/v1/public/sign/{bob}/complete"), None, Some(sign_body())).await; assert_eq!(s, StatusCode::OK, "{v}"); assert_eq!(v["status"], "completed");
    let (_, d) = t.get(&format!("/api/v1/documents/{id}"), &o).await; assert_eq!(d["status"], "completed"); assert!(d["file_key"].is_string());
    let (_, ver) = t.get(&format!("/api/v1/documents/{id}/verify"), &o).await; assert_eq!(ver["valid"], true, "{ver}");
    let (s, b, _) = t.raw(Request::builder().uri(format!("/api/v1/documents/{id}/export.pdf")).header("authorization", format!("Bearer {o}")).body(Body::empty()).unwrap()).await; assert_eq!(s, StatusCode::OK); assert!(b.starts_with(b"%PDF")); assert!(wigmore_api::pdf::page_count(&b) >= 2, "document + certificate pages");
    let (_, cert) = t.get(&format!("/api/v1/documents/{id}/certificate"), &o).await; assert!(cert["audit_trail"].as_array().unwrap().iter().filter(|e| e["action"] == "recipient.signed").count() == 2); }
#[tokio::test] async fn sequential_blocks_out_of_order() { let t = setup().await; let (o, _, _) = t.org().await; let (id, _) = send_two(&t, &o, "sequential").await;
    // Forge Bob's token directly to check the server enforces order (not just email timing)
    let tok = wigmore_api::security::random_token(48); sqlx::query("UPDATE recipients SET token_hash=$2, token_expires_at=now()+interval '1 day' WHERE document_id=$1::uuid AND signing_order=2").bind(&id).bind(wigmore_api::security::sha256_hex(tok.as_bytes())).execute(&t.st.pool).await.unwrap();
    let (s, v) = t.req("GET", &format!("/api/v1/public/sign/{tok}"), None, None).await; assert_eq!(s, StatusCode::CONFLICT, "{v}"); }
#[tokio::test] async fn parallel_sends_to_all() { let t = setup().await; let (o, _, _) = t.org().await; let (id, links) = send_two(&t, &o, "parallel").await; assert_eq!(links.len(), 2);
    for l in &links { let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{l}/complete"), None, Some(sign_body())).await; assert_eq!(s, StatusCode::OK); }
    let (_, d) = t.get(&format!("/api/v1/documents/{id}"), &o).await; assert_eq!(d["status"], "completed"); }
#[tokio::test] async fn document_locked_after_send() { let t = setup().await; let (o, _, _) = t.org().await; let (id, _) = send_two(&t, &o, "sequential").await;
    let (s, _) = t.put(&format!("/api/v1/documents/{id}"), &o, json!({"content": {"type":"doc","content":[]}})).await; assert_eq!(s, StatusCode::CONFLICT);
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/recipients"), &o, json!({"recipients":[{"name":"x","email":"x@x.dev"}]})).await; assert_eq!(s, StatusCode::CONFLICT);
    let r = sqlx::query("UPDATE document_versions SET content='{}' WHERE document_id=$1::uuid AND immutable").bind(&id).execute(&t.st.pool).await; assert!(r.is_err(), "immutable version must be protected by DB trigger"); }
#[tokio::test] async fn consent_and_signature_required() { let t = setup().await; let (o, _, _) = t.org().await; let (_, links) = send_two(&t, &o, "parallel").await;
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{}/complete", links[0]), None, Some(json!({"signature": {"method":"typed","value":"X Y"}}))).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, v) = t.req("POST", &format!("/api/v1/public/sign/{}/complete", links[0]), None, Some(json!({"consent": true}))).await; assert_eq!(s, StatusCode::BAD_REQUEST); assert!(v["message"].as_str().unwrap().contains("required"));
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{}/complete", links[0]), None, Some(json!({"consent": true, "signature": {"method":"drawn","value":"data:image/svg+xml;base64,PHN2Zz4="}}))).await; assert_eq!(s, StatusCode::BAD_REQUEST); }
#[tokio::test] async fn drawn_signature_and_custom_fields() { let t = setup().await; let (o, _, _) = t.org().await; let id = t.doc(&o).await;
    t.post(&format!("/api/v1/documents/{id}/recipients"), &o, json!({"recipients":[{"name":"C","email":"c@c.dev","fields":[{"kind":"signature"},{"kind":"initials","label":"Initials"},{"kind":"checkbox","label":"I agree to terms"},{"kind":"dropdown","label":"Plan","options":["Gold","Silver"]},{"kind":"text","label":"PO number","required":false}]}]})).await;
    let (_, v) = t.post(&format!("/api/v1/documents/{id}/send"), &o, json!({})).await; let tok = T::token_from(v["links"][0]["url"].as_str().unwrap());
    let (_, view) = t.req("GET", &format!("/api/v1/public/sign/{tok}"), None, None).await; let fields = view["fields"].as_array().unwrap().clone();
    let fid = |k: &str| fields.iter().find(|f| f["kind"] == k).unwrap()["id"].as_str().unwrap().to_string();
    use base64::Engine; let png = base64::engine::general_purpose::STANDARD.encode([0x89u8, b'P', b'N', b'G', 13, 10, 26, 10, 0, 0]);
    let mut body = json!({"consent": true, "initials": "CC", "signature": {"method":"drawn","value": format!("data:image/png;base64,{png}")}, "fields": {}});
    body["fields"][fid("dropdown")] = json!("Platinum"); body["fields"][fid("checkbox")] = json!(true);
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{tok}/complete"), None, Some(body.clone())).await; assert_eq!(s, StatusCode::BAD_REQUEST, "invalid dropdown option");
    body["fields"][fid("dropdown")] = json!("Gold");
    let (s, v) = t.req("POST", &format!("/api/v1/public/sign/{tok}/complete"), None, Some(body)).await; assert_eq!(s, StatusCode::OK, "{v}"); }
#[tokio::test] async fn double_submit_rejected() { let t = setup().await; let (o, _, _) = t.org().await; let (_, links) = send_two(&t, &o, "parallel").await;
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{}/complete", links[0]), None, Some(sign_body())).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{}/complete", links[0]), None, Some(sign_body())).await; assert_eq!(s, StatusCode::UNAUTHORIZED, "token is invalidated after signing"); }
#[tokio::test] async fn concurrent_signing_single_record() { let t = setup().await; let (o, _, _) = t.org().await; let (id, links) = send_two(&t, &o, "parallel").await;
    let path = format!("/api/v1/public/sign/{}/complete", links[0]); let a = t.req("POST", &path, None, Some(sign_body())); let b = t.req("POST", &path, None, Some(sign_body()));
    let ((s1, _), (s2, _)) = tokio::join!(a, b); assert!(s1 == StatusCode::OK || s2 == StatusCode::OK); assert!(!(s1 == StatusCode::OK && s2 == StatusCode::OK), "only one signing succeeds");
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events WHERE document_id=$1::uuid AND action='recipient.signed'").bind(&id).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(n, 1); }
#[tokio::test] async fn decline_with_reason() { let t = setup().await; let (o, _, _) = t.org().await; let (id, links) = send_two(&t, &o, "parallel").await;
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{}/decline", links[0]), None, Some(json!({}))).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{}/decline", links[0]), None, Some(json!({"reason":"Price too high"}))).await; assert_eq!(s, StatusCode::OK);
    let (_, d) = t.get(&format!("/api/v1/documents/{id}"), &o).await; assert_eq!(d["status"], "declined"); assert!(d["recipients"].as_array().unwrap().iter().any(|r| r["decline_reason"] == "Price too high"));
    let (s, _) = t.req("GET", &format!("/api/v1/public/sign/{}", links[1]), None, None).await; assert_eq!(s, StatusCode::UNAUTHORIZED, "other links invalidated after decline"); }
#[tokio::test] async fn email_otp_verification() { let t = setup().await; let (o, _, _) = t.org().await; let id = t.doc(&o).await; let email = format!("otp{}@c.dev", uniq());
    t.post(&format!("/api/v1/documents/{id}/recipients"), &o, json!({"recipients":[{"name":"O","email": email, "auth_method":"email_otp"}]})).await;
    let (_, v) = t.post(&format!("/api/v1/documents/{id}/send"), &o, json!({})).await; let tok = T::token_from(v["links"][0]["url"].as_str().unwrap());
    let (_, view) = t.req("GET", &format!("/api/v1/public/sign/{tok}"), None, None).await; assert_eq!(view["requires_verification"], true); assert!(view.get("html").is_none());
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{tok}/complete"), None, Some(sign_body())).await; assert_eq!(s, StatusCode::FORBIDDEN);
    t.req("POST", &format!("/api/v1/public/sign/{tok}/otp"), None, Some(json!({}))).await;
    let body: String = sqlx::query_scalar("SELECT body FROM outbox_emails WHERE to_email=$1 AND subject LIKE '%verification%' ORDER BY created_at DESC LIMIT 1").bind(&email).fetch_one(&t.st.pool).await.unwrap();
    let code: String = body.chars().filter(|c| c.is_ascii_digit()).take(6).collect();
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{tok}/verify"), None, Some(json!({"code":"000000"}))).await; assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{tok}/verify"), None, Some(json!({"code": code}))).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{tok}/complete"), None, Some(sign_body())).await; assert_eq!(s, StatusCode::OK); }
#[tokio::test] async fn access_code_verification() { let t = setup().await; let (o, _, _) = t.org().await; let id = t.doc(&o).await;
    t.post(&format!("/api/v1/documents/{id}/recipients"), &o, json!({"recipients":[{"name":"A","email":"ac@c.dev","auth_method":"access_code","access_code":"7731"}]})).await;
    let (_, v) = t.post(&format!("/api/v1/documents/{id}/send"), &o, json!({})).await; let tok = T::token_from(v["links"][0]["url"].as_str().unwrap());
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{tok}/verify"), None, Some(json!({"code":"1111"}))).await; assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{tok}/verify"), None, Some(json!({"code":"7731"}))).await; assert_eq!(s, StatusCode::OK); }
#[tokio::test] async fn expired_token_and_document() { let t = setup().await; let (o, _, _) = t.org().await; let (id, links) = send_two(&t, &o, "parallel").await;
    sqlx::query("UPDATE recipients SET token_expires_at=now()-interval '1 minute' WHERE document_id=$1::uuid AND token_hash=encode(sha256(convert_to($2,'UTF8')),'hex')").bind(&id).bind(&links[0]).execute(&t.st.pool).await.unwrap();
    let (s, _) = t.req("GET", &format!("/api/v1/public/sign/{}", links[0]), None, None).await; assert_eq!(s, StatusCode::UNAUTHORIZED);
    sqlx::query("UPDATE documents SET expires_at=now()-interval '1 minute' WHERE id=$1::uuid").bind(&id).execute(&t.st.pool).await.unwrap();
    let (s, _) = t.req("GET", &format!("/api/v1/public/sign/{}", links[1]), None, None).await; assert_eq!(s, StatusCode::CONFLICT);
    let (_, d) = t.get(&format!("/api/v1/documents/{id}"), &o).await; assert_eq!(d["status"], "expired"); }
#[tokio::test] async fn void_invalidates_links() { let t = setup().await; let (o, _, _) = t.org().await; let (id, links) = send_two(&t, &o, "parallel").await;
    t.post(&format!("/api/v1/documents/{id}/transition"), &o, json!({"to":"voided","reason":"wrong terms"})).await;
    let (s, _) = t.req("GET", &format!("/api/v1/public/sign/{}", links[0]), None, None).await; assert_eq!(s, StatusCode::UNAUTHORIZED); }
#[tokio::test] async fn reminders_rotate_tokens() { let t = setup().await; let (o, _, _) = t.org().await; let (id, links) = send_two(&t, &o, "parallel").await;
    let (s, v) = t.post(&format!("/api/v1/documents/{id}/remind"), &o, json!({})).await; assert_eq!(s, StatusCode::OK); assert_eq!(v["reminded"], 2);
    let (s, _) = t.req("GET", &format!("/api/v1/public/sign/{}", links[0]), None, None).await; assert_eq!(s, StatusCode::UNAUTHORIZED, "old link replaced by reminder link");
    let (_, v) = t.post(&format!("/api/v1/documents/{id}/remind"), &o, json!({})).await; assert_eq!(v["reminded"], 0, "throttled within 1 hour"); }
#[tokio::test] async fn qes_requires_qtsp() { let t = setup().await; let (o, _, _) = t.org().await; let id = t.doc(&o).await;
    t.put(&format!("/api/v1/documents/{id}"), &o, json!({"signature_level":"QES"})).await; t.post(&format!("/api/v1/documents/{id}/recipients"), &o, json!({"recipients":[{"name":"Q","email":"q@q.dev"}]})).await;
    let (s, v) = t.post(&format!("/api/v1/documents/{id}/send"), &o, json!({})).await; assert_eq!(s, StatusCode::BAD_REQUEST); assert!(v["message"].as_str().unwrap().contains("Qualified Trust Service Provider")); }
#[tokio::test] async fn send_requires_signer_and_permission() { let t = setup().await; let (o, _, _) = t.org().await; let id = t.doc(&o).await;
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/send"), &o, json!({})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let v = t.member(&o, "viewer").await; let (s, _) = t.post(&format!("/api/v1/documents/{id}/send"), &v, json!({})).await; assert_eq!(s, StatusCode::FORBIDDEN); }
#[tokio::test] async fn template_requiring_approval_blocks_send() { let t = setup().await; let (o, _, _) = t.org().await;
    let (_, tpls) = t.get("/api/v1/templates", &o).await; let tid = tpls.as_array().unwrap().iter().find(|x| x["requires_approval"] == true).unwrap()["id"].as_str().unwrap().to_string();
    let (_, d) = t.post("/api/v1/documents", &o, json!({"template_id": tid})).await; let id = d["id"].as_str().unwrap();
    t.post(&format!("/api/v1/documents/{id}/recipients"), &o, json!({"recipients":[{"name":"A","email":"a@a.dev"}]})).await;
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/send"), &o, json!({})).await; assert_eq!(s, StatusCode::CONFLICT); }
#[tokio::test] async fn audit_chain_detects_tampering() { let t = setup().await; let (o, org, _) = t.org().await; t.doc(&o).await; t.doc(&o).await;
    let (_, v) = t.get("/api/v1/settings/audit-log/verify", &o).await; assert_eq!(v["valid"], true);
    let r = sqlx::query("UPDATE audit_events SET action='forged' WHERE org_id=$1::uuid").bind(&org).execute(&t.st.pool).await; assert!(r.is_err(), "append-only trigger");
    let r = sqlx::query("DELETE FROM audit_events WHERE org_id=$1::uuid").bind(&org).execute(&t.st.pool).await; assert!(r.is_err());
    // simulate a privileged attacker bypassing the trigger
    let mut tx = t.st.pool.begin().await.unwrap();
    sqlx::query("ALTER TABLE audit_events DISABLE TRIGGER audit_events_immutable").execute(&mut *tx).await.unwrap();
    sqlx::query("UPDATE audit_events SET details='{\"title\":\"forged\"}' WHERE id=(SELECT id FROM audit_events WHERE org_id=$1::uuid AND action='document.created' ORDER BY id LIMIT 1)").bind(&org).execute(&mut *tx).await.unwrap();
    sqlx::query("ALTER TABLE audit_events ENABLE TRIGGER audit_events_immutable").execute(&mut *tx).await.unwrap(); tx.commit().await.unwrap();
    let (_, v) = t.get("/api/v1/settings/audit-log/verify", &o).await; assert_eq!(v["valid"], false); assert!(v["first_invalid_event"].is_number()); }
#[tokio::test] async fn completed_download_link() { let t = setup().await; let (o, _, _) = t.org().await; let id = t.doc(&o).await; let email = format!("dl{}@c.dev", uniq());
    t.post(&format!("/api/v1/documents/{id}/recipients"), &o, json!({"recipients":[{"name":"D","email": email}]})).await;
    let (_, v) = t.post(&format!("/api/v1/documents/{id}/send"), &o, json!({})).await; let tok = T::token_from(v["links"][0]["url"].as_str().unwrap());
    t.req("POST", &format!("/api/v1/public/sign/{tok}/complete"), None, Some(sign_body())).await;
    let body: String = sqlx::query_scalar("SELECT body FROM outbox_emails WHERE to_email=$1 AND subject LIKE 'Completed%'").bind(&email).fetch_one(&t.st.pool).await.unwrap();
    let dl = body.split("/public/completed/").nth(1).unwrap().split_whitespace().next().unwrap().to_string();
    let (s, b, _) = t.raw(Request::builder().uri(format!("/api/v1/public/completed/{dl}")).body(Body::empty()).unwrap()).await; assert_eq!(s, StatusCode::OK); assert!(b.starts_with(b"%PDF"));
    let (s, _, _) = t.raw(Request::builder().uri("/api/v1/public/completed/forged-token").body(Body::empty()).unwrap()).await; assert_eq!(s, StatusCode::NOT_FOUND); }

// Regression (found by Playwright 2026-12-03): the automatic reminder sweep re-issued links
// immediately after sending, which invalidated the link the signer had just received.
async fn org_of(t: &T, id: &str) -> uuid::Uuid { sqlx::query_scalar("SELECT org_id FROM documents WHERE id=$1::uuid").bind(id).fetch_one(&t.st.pool).await.unwrap() }
#[tokio::test] async fn auto_reminder_does_not_invalidate_fresh_link() { let t = setup().await; let (o, _, _) = t.org().await; let (id, links) = send_two(&t, &o, "parallel").await;
    let org = org_of(&t, &id).await; let doc: uuid::Uuid = id.parse().unwrap();
    let n = wigmore_api::routes::signing::send_reminders(&t.st, org, Some(doc), false).await.unwrap(); assert_eq!(n, 0, "no automatic reminder within 3 days of sending");
    let (s, v) = t.req("GET", &format!("/api/v1/public/sign/{}", links[0]), None, None).await; assert_eq!(s, StatusCode::OK, "{v}"); }
#[tokio::test] async fn auto_reminder_after_three_days_reissues_link() { let t = setup().await; let (o, _, _) = t.org().await; let (id, links) = send_two(&t, &o, "parallel").await;
    let org = org_of(&t, &id).await; let doc: uuid::Uuid = id.parse().unwrap();
    sqlx::query("UPDATE documents SET sent_at = now() - interval '4 days' WHERE id=$1").bind(doc).execute(&t.st.pool).await.unwrap();
    let n = wigmore_api::routes::signing::send_reminders(&t.st, org, Some(doc), false).await.unwrap(); assert_eq!(n, 2);
    let (s, _) = t.req("GET", &format!("/api/v1/public/sign/{}", links[0]), None, None).await; assert_eq!(s, StatusCode::UNAUTHORIZED, "old link rotated by reminder");
    let fresh = latest_link(&t, "alice").await; let (s, _) = t.req("GET", &format!("/api/v1/public/sign/{fresh}"), None, None).await; assert_eq!(s, StatusCode::OK);
    let n2 = wigmore_api::routes::signing::send_reminders(&t.st, org, Some(doc), false).await.unwrap(); assert_eq!(n2, 0, "not reminded twice in a row"); }
#[tokio::test] async fn manual_reminder_throttled_hourly() { let t = setup().await; let (o, _, _) = t.org().await; let (id, _) = send_two(&t, &o, "parallel").await;
    let (s, v) = t.post(&format!("/api/v1/documents/{id}/remind"), &o, json!({})).await; assert_eq!(s, StatusCode::OK); assert_eq!(v["reminded"], 2);
    let (_, v) = t.post(&format!("/api/v1/documents/{id}/remind"), &o, json!({})).await; assert_eq!(v["reminded"], 0); }
