mod common;
use axum::{body::Body, http::{Request, StatusCode}};
use common::*;
use serde_json::json;

// ───────── Authentication ─────────
#[tokio::test] async fn register_and_me() { let t = setup().await; let (tok, org, email) = t.org().await; let (s, v) = t.get("/api/v1/auth/me", &tok).await; assert_eq!(s, StatusCode::OK); assert_eq!(v["user"]["email"], email); assert_eq!(v["organization"]["id"], org); assert_eq!(v["role"], "owner"); }
#[tokio::test] async fn register_requires_terms() { let t = setup().await; let (s, _) = t.req("POST", "/api/v1/auth/register", None, Some(json!({"email": format!("x{}@t.dev", uniq()), "name":"X","organization":"X","password":"correct-horse-battery"}))).await; assert_eq!(s, StatusCode::BAD_REQUEST); }
#[tokio::test] async fn register_weak_password() { let t = setup().await; let (s, v) = t.req("POST", "/api/v1/auth/register", None, Some(json!({"email": format!("x{}@t.dev", uniq()), "name":"X","organization":"X","password":"short","accept_terms":true}))).await; assert_eq!(s, StatusCode::BAD_REQUEST); assert!(v["message"].as_str().unwrap().contains("10")); }
#[tokio::test] async fn register_duplicate_email() { let t = setup().await; let (_, _, email) = t.org().await; let (s, _) = t.req("POST", "/api/v1/auth/register", None, Some(json!({"email": email, "name":"X","organization":"X","password":"correct-horse-battery","accept_terms":true}))).await; assert_eq!(s, StatusCode::CONFLICT); }
#[tokio::test] async fn register_invalid_region() { let t = setup().await; let (s, _) = t.req("POST", "/api/v1/auth/register", None, Some(json!({"email": format!("x{}@t.dev", uniq()), "name":"X","organization":"X","password":"correct-horse-battery","accept_terms":true,"data_region":"mars"}))).await; assert_eq!(s, StatusCode::BAD_REQUEST); }
#[tokio::test] async fn login_ok_and_wrong_password() { let t = setup().await; let (_, _, email) = t.org().await;
    let (s, v) = t.req("POST", "/api/v1/auth/login", None, Some(json!({"email": email, "password": "correct-horse-battery"}))).await; assert_eq!(s, StatusCode::OK); assert!(v["token"].is_string());
    let (s, _) = t.req("POST", "/api/v1/auth/login", None, Some(json!({"email": email, "password": "nope-nope-nope"}))).await; assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = t.req("POST", "/api/v1/auth/login", None, Some(json!({"email": "ghost@nowhere.dev", "password": "nope-nope-nope"}))).await; assert_eq!(s, StatusCode::UNAUTHORIZED); }
#[tokio::test] async fn account_lockout() { let t = setup().await; let (_, _, email) = t.org().await;
    for _ in 0..8 { t.req("POST", "/api/v1/auth/login", None, Some(json!({"email": email, "password": "bad-password!"}))).await; }
    let (s, _) = t.req("POST", "/api/v1/auth/login", None, Some(json!({"email": email, "password": "correct-horse-battery"}))).await; assert_eq!(s, StatusCode::FORBIDDEN); }
#[tokio::test] async fn unauthenticated_rejected() { let t = setup().await; let (s, _) = t.req("GET", "/api/v1/documents", None, None).await; assert_eq!(s, StatusCode::UNAUTHORIZED); let (s, _) = t.req("GET", "/api/v1/documents", Some("garbage"), None).await; assert_eq!(s, StatusCode::UNAUTHORIZED); }
#[tokio::test] async fn logout_revokes() { let t = setup().await; let (tok, _, _) = t.org().await; t.post("/api/v1/auth/logout", &tok, json!({})).await; let (s, _) = t.get("/api/v1/auth/me", &tok).await; assert_eq!(s, StatusCode::UNAUTHORIZED); }
#[tokio::test] async fn cookie_auth_requires_csrf() { let t = setup().await; let (tok, _, _) = t.org().await;
    let req = |csrf: Option<&str>| { let mut b = Request::builder().method("POST").uri("/api/v1/documents").header("content-type", "application/json").header("cookie", format!("wd_session={tok}; wd_csrf=abc123")); if let Some(c) = csrf { b = b.header("x-csrf-token", c); } b.body(Body::from("{}")).unwrap() };
    let (s, _, _) = t.raw(req(None)).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _, _) = t.raw(req(Some("wrong"))).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _, _) = t.raw(req(Some("abc123"))).await; assert_eq!(s, StatusCode::CREATED);
    let get = Request::builder().uri("/api/v1/auth/me").header("cookie", format!("wd_session={tok}")).body(Body::empty()).unwrap(); let (s, _, _) = t.raw(get).await; assert_eq!(s, StatusCode::OK); }
#[tokio::test] async fn session_cookie_flags() { let t = setup().await; let (s, _, h) = t.raw(Request::builder().method("POST").uri("/api/v1/auth/register").header("content-type", "application/json").body(Body::from(json!({"email": format!("c{}@t.dev", uniq()), "name":"C","organization":"C","password":"correct-horse-battery","accept_terms":true}).to_string())).unwrap()).await;
    assert_eq!(s, StatusCode::CREATED); let c: Vec<_> = h.get_all("set-cookie").iter().map(|v| v.to_str().unwrap().to_string()).collect(); assert!(c.iter().any(|x| x.starts_with("wd_session=") && x.contains("HttpOnly") && x.contains("SameSite=Lax"))); }
#[tokio::test] async fn security_headers_present() { let t = setup().await; let (_, _, h) = t.raw(Request::builder().uri("/health").body(Body::empty()).unwrap()).await; assert_eq!(h["x-content-type-options"], "nosniff"); assert_eq!(h["x-frame-options"], "DENY"); assert!(h.contains_key("strict-transport-security")); }
#[tokio::test] async fn mfa_flow() { let t = setup().await; let (tok, _, email) = t.org().await;
    let (_, v) = t.post("/api/v1/auth/mfa/setup", &tok, json!({})).await; let secret = v["secret"].as_str().unwrap().to_string();
    let totp = wigmore_api::security::new_totp(&secret, &email).unwrap();
    let (s, _) = t.post("/api/v1/auth/mfa/enable", &tok, json!({"code": "000000"})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.post("/api/v1/auth/mfa/enable", &tok, json!({"code": totp.generate_current().unwrap()})).await; assert_eq!(s, StatusCode::OK);
    let (_, v) = t.req("POST", "/api/v1/auth/login", None, Some(json!({"email": email, "password": "correct-horse-battery"}))).await; assert_eq!(v["mfa_required"], true); let t2 = v["token"].as_str().unwrap();
    let (s, _) = t.get("/api/v1/documents", t2).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = t.post("/api/v1/auth/mfa/verify", t2, json!({"code": "123456"})).await; assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, _) = t.post("/api/v1/auth/mfa/verify", t2, json!({"code": totp.generate_current().unwrap()})).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.get("/api/v1/documents", t2).await; assert_eq!(s, StatusCode::OK); }
#[tokio::test] async fn multi_org_switch() { let t = setup().await; let (a, _, _) = t.org().await; let (b, org_b, _) = t.org().await;
    let email = format!("multi-{}@test.dev", uniq());
    let (_, v) = t.post("/api/v1/invitations", &a, json!({"email": email, "role": "member"})).await; let tok = v["invite_url"].as_str().unwrap().split("token=").nth(1).unwrap().to_string();
    let (_, v) = t.req("POST", "/api/v1/invitations/accept", None, Some(json!({"token": tok, "name": "M", "password": "multi-org-password"}))).await; let ut = v["token"].as_str().unwrap().to_string();
    let (_, v) = t.post("/api/v1/invitations", &b, json!({"email": email, "role": "viewer"})).await; let tok = v["invite_url"].as_str().unwrap().split("token=").nth(1).unwrap().to_string();
    let (s, _) = t.req("POST", "/api/v1/invitations/accept", None, Some(json!({"token": tok, "password": "multi-org-password"}))).await; assert_eq!(s, StatusCode::OK);
    let (s, v) = t.post("/api/v1/auth/switch", &ut, json!({"org_id": org_b})).await; assert_eq!(s, StatusCode::OK); let bt = v["token"].as_str().unwrap();
    let (_, me) = t.get("/api/v1/auth/me", bt).await; assert_eq!(me["role"], "viewer"); assert_eq!(me["organizations"].as_array().unwrap().len(), 2);
    let (s, _) = t.post("/api/v1/auth/switch", &a, json!({"org_id": org_b})).await; assert_eq!(s, StatusCode::NOT_FOUND); }
#[tokio::test] async fn invitation_single_use() { let t = setup().await; let (a, _, _) = t.org().await;
    let (_, v) = t.post("/api/v1/invitations", &a, json!({"email": format!("i{}@t.dev", uniq()), "role": "member"})).await; let tok = v["invite_url"].as_str().unwrap().split("token=").nth(1).unwrap().to_string();
    let (s, _) = t.req("POST", "/api/v1/invitations/accept", None, Some(json!({"token": tok, "name": "I", "password": "invitee-password"}))).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.req("POST", "/api/v1/invitations/accept", None, Some(json!({"token": tok, "name": "I", "password": "invitee-password"}))).await; assert_eq!(s, StatusCode::BAD_REQUEST); }

// ───────── Permissions ─────────
#[tokio::test] async fn viewer_cannot_write() { let t = setup().await; let (o, _, _) = t.org().await; let v = t.member(&o, "viewer").await; let (s, _) = t.post("/api/v1/documents", &v, json!({"title":"x"})).await; assert_eq!(s, StatusCode::FORBIDDEN); let (s, _) = t.get("/api/v1/documents", &v).await; assert_eq!(s, StatusCode::OK); }
#[tokio::test] async fn member_cannot_invite_or_change_settings() { let t = setup().await; let (o, _, _) = t.org().await; let m = t.member(&o, "member").await;
    let (s, _) = t.post("/api/v1/invitations", &m, json!({"email":"z@z.dev","role":"member"})).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = t.put("/api/v1/settings/organization", &m, json!({"name":"hijack"})).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = t.get("/api/v1/settings/audit-log", &m).await; assert_eq!(s, StatusCode::FORBIDDEN); }
#[tokio::test] async fn admin_cannot_grant_owner() { let t = setup().await; let (o, _, _) = t.org().await; let ad = t.member(&o, "admin").await; let (s, _) = t.post("/api/v1/invitations", &ad, json!({"email": format!("o{}@t.dev", uniq()), "role":"owner"})).await; assert_eq!(s, StatusCode::FORBIDDEN); }
#[tokio::test] async fn last_owner_protected() { let t = setup().await; let (o, _, _) = t.org().await; let (_, me) = t.get("/api/v1/auth/me", &o).await; let uid = me["user"]["id"].as_str().unwrap();
    let (s, _) = t.put(&format!("/api/v1/members/{uid}"), &o, json!({"role":"admin"})).await; assert_eq!(s, StatusCode::CONFLICT);
    let (s, _) = t.delete(&format!("/api/v1/members/{uid}"), &o).await; assert_eq!(s, StatusCode::CONFLICT); }
#[tokio::test] async fn custom_permission_grant() { let t = setup().await; let (o, _, _) = t.org().await; let m = t.member(&o, "member").await; let (_, me) = t.get("/api/v1/auth/me", &m).await; let uid = me["user"]["id"].as_str().unwrap().to_string();
    assert!(!me["permissions"].as_array().unwrap().contains(&json!("reports")));
    t.put(&format!("/api/v1/members/{uid}"), &o, json!({"role":"member","permissions":["reports"]})).await;
    let (s, _) = t.get("/api/v1/reports/kpis", &m).await; assert_eq!(s, StatusCode::OK); }
#[tokio::test] async fn removed_member_loses_access() { let t = setup().await; let (o, _, _) = t.org().await; let m = t.member(&o, "member").await; let (_, me) = t.get("/api/v1/auth/me", &m).await; let uid = me["user"]["id"].as_str().unwrap().to_string();
    let (s, _) = t.delete(&format!("/api/v1/members/{uid}"), &o).await; assert_eq!(s, StatusCode::OK); let (s, _) = t.get("/api/v1/documents", &m).await; assert_eq!(s, StatusCode::UNAUTHORIZED); }
#[tokio::test] async fn api_key_scopes() { let t = setup().await; let (o, _, _) = t.org().await;
    let (s, v) = t.post("/api/v1/api-keys", &o, json!({"name":"ro","scopes":["read"]})).await; assert_eq!(s, StatusCode::CREATED); let ro = v["key"].as_str().unwrap().to_string(); assert!(ro.starts_with("wd_live_"));
    let (s, _) = t.get("/api/v1/documents", &ro).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.post("/api/v1/documents", &ro, json!({"title":"x"})).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (_, v) = t.post("/api/v1/api-keys", &o, json!({"name":"rw"})).await; let rw = v["key"].as_str().unwrap().to_string();
    let (s, _) = t.post("/api/v1/documents", &rw, json!({"title":"x"})).await; assert_eq!(s, StatusCode::CREATED);
    let (s, _) = t.post("/api/v1/api-keys", &rw, json!({"name":"nested"})).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let id = v["id"].as_str().unwrap(); t.delete(&format!("/api/v1/api-keys/{id}"), &o).await; let (s, _) = t.get("/api/v1/documents", &rw).await; assert_eq!(s, StatusCode::UNAUTHORIZED); }
#[tokio::test] async fn seat_limit_enforced() { let t = setup().await; let (o, org, _) = t.org().await; sqlx::query("UPDATE organizations SET plan_id='free' WHERE id=$1::uuid").bind(&org).execute(&t.st.pool).await.unwrap();
    t.member(&o, "member").await; let (s, _) = t.post("/api/v1/invitations", &o, json!({"email": format!("z{}@t.dev", uniq()), "role":"member"})).await; assert_eq!(s, StatusCode::PAYMENT_REQUIRED); }
#[tokio::test] async fn document_limit_enforced() { let t = setup().await; let (o, org, _) = t.org().await; sqlx::query("UPDATE plans SET max_documents_per_month=25 WHERE id='free'").execute(&t.st.pool).await.unwrap(); sqlx::query("UPDATE organizations SET plan_id='free' WHERE id=$1::uuid").bind(&org).execute(&t.st.pool).await.unwrap();
    for _ in 0..25 { t.doc(&o).await; } let (s, v) = t.post("/api/v1/documents", &o, json!({"title":"over"})).await; assert_eq!(s, StatusCode::PAYMENT_REQUIRED, "{v}"); }
#[tokio::test] async fn feature_gating() { let t = setup().await; let (o, org, _) = t.org().await; sqlx::query("UPDATE organizations SET plan_id='free' WHERE id=$1::uuid").bind(&org).execute(&t.st.pool).await.unwrap();
    let (s, _) = t.post("/api/v1/deal-rooms", &o, json!({"name":"x"})).await; assert_eq!(s, StatusCode::PAYMENT_REQUIRED);
    t.put("/api/v1/settings/organization", &o, json!({"feature_flags": {"deal_rooms": true}})).await; let (s, _) = t.post("/api/v1/deal-rooms", &o, json!({"name":"x"})).await; assert_eq!(s, StatusCode::CREATED); }

// ───────── Documents ─────────
#[tokio::test] async fn create_from_template_with_contact_merge() { let t = setup().await; let (o, _, _) = t.org().await;
    let (_, c) = t.post("/api/v1/companies", &o, json!({"name":"Merge Co"})).await; let (_, ct) = t.post("/api/v1/contacts", &o, json!({"first_name":"Mia","last_name":"Kerr","email":"mia@merge.co","company_id": c["id"]})).await;
    let (_, tpls) = t.get("/api/v1/templates", &o).await; assert!(tpls.as_array().unwrap().len() >= 30);
    let tid = tpls.as_array().unwrap().iter().find(|x| x["name"] == "Mutual NDA").unwrap()["id"].as_str().unwrap().to_string();
    let (s, v) = t.post("/api/v1/documents", &o, json!({"template_id": tid, "contact_id": ct["id"]})).await; assert_eq!(s, StatusCode::CREATED);
    let (_, d) = t.get(&format!("/api/v1/documents/{}", v["id"].as_str().unwrap()), &o).await; assert_eq!(d["variables"]["client.company"], "Merge Co"); assert_eq!(d["variables"]["client.name"], "Mia Kerr"); assert_eq!(d["kind"], "contract"); }
#[tokio::test] async fn save_and_versions() { let t = setup().await; let (o, _, _) = t.org().await; let id = t.doc(&o).await;
    let (s, v) = t.put(&format!("/api/v1/documents/{id}"), &o, json!({"content": {"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"v2"}]}]}, "base_revision": 1})).await; assert_eq!(s, StatusCode::OK); assert_eq!(v["revision"], 2);
    let (_, vs) = t.get(&format!("/api/v1/documents/{id}/versions"), &o).await; assert_eq!(vs.as_array().unwrap().len(), 2);
    let (_, d) = t.get(&format!("/api/v1/documents/{id}/diff?from=1"), &o).await; assert!(d["added"].as_u64().unwrap() >= 1);
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/versions/1/restore"), &o, json!({})).await; assert_eq!(s, StatusCode::OK);
    let (_, doc) = t.get(&format!("/api/v1/documents/{id}"), &o).await; assert_eq!(doc["revision"], 3); assert!(doc["content"].to_string().contains("Body text")); }
#[tokio::test] async fn stale_revision_conflict() { let t = setup().await; let (o, _, _) = t.org().await; let id = t.doc(&o).await;
    t.put(&format!("/api/v1/documents/{id}"), &o, json!({"content": {"type":"doc","content":[]}, "base_revision": 1})).await;
    let (s, _) = t.put(&format!("/api/v1/documents/{id}"), &o, json!({"content": {"type":"doc","content":[]}, "base_revision": 1})).await; assert_eq!(s, StatusCode::CONFLICT); }
#[tokio::test] async fn duplicate_document() { let t = setup().await; let (o, _, _) = t.org().await; let id = t.doc(&o).await; let (s, v) = t.post(&format!("/api/v1/documents/{id}/duplicate"), &o, json!({})).await; assert_eq!(s, StatusCode::CREATED); let (_, d) = t.get(&format!("/api/v1/documents/{}", v["id"].as_str().unwrap()), &o).await; assert!(d["title"].as_str().unwrap().ends_with("(copy)")); }
#[tokio::test] async fn trash_restore_purge() { let t = setup().await; let (o, _, _) = t.org().await; let id = t.doc(&o).await;
    t.delete(&format!("/api/v1/documents/{id}"), &o).await; let (_, l) = t.get("/api/v1/documents?view=trash", &o).await; assert!(l["items"].as_array().unwrap().iter().any(|d| d["id"] == id.as_str()));
    t.post(&format!("/api/v1/documents/{id}/restore"), &o, json!({})).await; let (_, l) = t.get("/api/v1/documents", &o).await; assert!(l["items"].as_array().unwrap().iter().any(|d| d["id"] == id.as_str()));
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/purge"), &o, json!({})).await; assert_eq!(s, StatusCode::CONFLICT);
    t.delete(&format!("/api/v1/documents/{id}"), &o).await; let (s, _) = t.post(&format!("/api/v1/documents/{id}/purge"), &o, json!({})).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.get(&format!("/api/v1/documents/{id}"), &o).await; assert_eq!(s, StatusCode::NOT_FOUND); }
#[tokio::test] async fn bulk_tag_archive_and_filters() { let t = setup().await; let (o, _, _) = t.org().await; let a = t.doc(&o).await; let b = t.doc(&o).await;
    let (_, f) = t.post("/api/v1/folders", &o, json!({"name":"Q4"})).await;
    let (_, r) = t.post("/api/v1/documents/bulk", &o, json!({"ids":[a,b],"action":"tag","tag":"Priority"})).await; assert_eq!(r["affected"], 2);
    t.post("/api/v1/documents/bulk", &o, json!({"ids":[a],"action":"move","folder_id": f["id"]})).await;
    let (_, l) = t.get("/api/v1/documents?tag=priority", &o).await; assert_eq!(l["total"], 2);
    let (_, l) = t.get(&format!("/api/v1/documents?folder_id={}", f["id"].as_str().unwrap()), &o).await; assert_eq!(l["total"], 1);
    t.post("/api/v1/documents/bulk", &o, json!({"ids":[b],"action":"archive"})).await; let (_, l) = t.get("/api/v1/documents?view=archived", &o).await; assert_eq!(l["total"], 1);
    let (s, _) = t.post("/api/v1/documents/bulk", &o, json!({"ids":[a],"action":"explode"})).await; assert_eq!(s, StatusCode::BAD_REQUEST); }
#[tokio::test] async fn search_and_sort() { let t = setup().await; let (o, _, _) = t.org().await; let unique = format!("Zebra{}", uniq()); t.post("/api/v1/documents", &o, json!({"title": unique})).await; t.doc(&o).await;
    let (_, l) = t.get(&format!("/api/v1/documents?q={unique}"), &o).await; assert_eq!(l["total"], 1);
    let (_, g) = t.get(&format!("/api/v1/search?q={unique}"), &o).await; assert_eq!(g[0]["type"], "document");
    let (_, l) = t.get("/api/v1/documents?sort=title", &o).await; let titles: Vec<String> = l["items"].as_array().unwrap().iter().map(|d| d["title"].as_str().unwrap().to_string()).collect(); let mut sorted = titles.clone(); sorted.sort(); assert_eq!(titles, sorted); }
#[tokio::test] async fn illegal_transitions_rejected() { let t = setup().await; let (o, _, _) = t.org().await; let id = t.doc(&o).await;
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/transition"), &o, json!({"to":"completed"})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/transition"), &o, json!({"to":"expired"})).await; assert_eq!(s, StatusCode::CONFLICT);
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/transition"), &o, json!({"to":"voided"})).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/transition"), &o, json!({"to":"draft"})).await; assert_eq!(s, StatusCode::CONFLICT); }
#[tokio::test] async fn approval_workflow_with_sod() { let t = setup().await; let (o, _, _) = t.org().await; let mgr = t.member(&o, "manager").await; let rep = t.member(&o, "member").await; let id = t.doc(&rep).await;
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/request-approval"), &rep, json!({})).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/approval-decision"), &rep, json!({"decision":"approved"})).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = t.post(&format!("/api/v1/documents/{id}/approval-decision"), &mgr, json!({"decision":"approved"})).await; assert_eq!(s, StatusCode::OK);
    let (_, d) = t.get(&format!("/api/v1/documents/{id}"), &o).await; assert_eq!(d["status"], "approved"); }
#[tokio::test] async fn export_pdf_and_html() { let t = setup().await; let (o, _, _) = t.org().await; let id = t.doc(&o).await;
    let (s, b, h) = t.raw(Request::builder().uri(format!("/api/v1/documents/{id}/export.pdf")).header("authorization", format!("Bearer {o}")).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::OK); assert!(b.starts_with(b"%PDF-")); assert_eq!(h["content-type"], "application/pdf"); assert!(wigmore_api::pdf::page_count(&b) >= 1);
    let (s, b, _) = t.raw(Request::builder().uri(format!("/api/v1/documents/{id}/export.html")).header("authorization", format!("Bearer {o}")).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::OK); assert!(String::from_utf8_lossy(&b).contains("Hello Acme")); }
#[tokio::test] async fn stored_xss_is_escaped() { let t = setup().await; let (o, _, _) = t.org().await;
    let (_, v) = t.post("/api/v1/documents", &o, json!({"title":"<img src=x onerror=alert(1)>","content":{"type":"doc","content":[{"type":"paragraph","content":[{"type":"text","text":"<script>steal()</script>"}]}]}})).await;
    let (_, b, _) = t.raw(Request::builder().uri(format!("/api/v1/documents/{}/export.html", v["id"].as_str().unwrap())).header("authorization", format!("Bearer {o}")).body(Body::empty()).unwrap()).await;
    let html = String::from_utf8_lossy(&b); assert!(!html.contains("<script>steal")); assert!(!html.contains("<img src=x")); }
fn multipart(name: &str, bytes: &[u8]) -> (String, Vec<u8>) { let b = "XBOUNDARYX"; let mut body = format!("--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/octet-stream\r\n\r\n").into_bytes(); body.extend_from_slice(bytes); body.extend_from_slice(format!("\r\n--{b}--\r\n").as_bytes()); (format!("multipart/form-data; boundary={b}"), body) }
#[tokio::test] async fn upload_pdf_docx_and_rejections() { let t = setup().await; let (o, _, _) = t.org().await;
    let up = |name: &str, bytes: Vec<u8>| { let (ct, body) = multipart(name, &bytes); Request::builder().method("POST").uri("/api/v1/documents/upload").header("authorization", format!("Bearer {o}")).header("content-type", ct).body(Body::from(body)).unwrap() };
    let pdf = wigmore_api::pdf::builtin_pdf("x", &[wigmore_api::render::Block::Paragraph("hi".into())], wigmore_api::pdf::PageSpec::from_settings(&json!({})), "", "");
    let (s, b, _) = t.raw(up("contract.pdf", pdf)).await; assert_eq!(s, StatusCode::CREATED, "{}", String::from_utf8_lossy(&b));
    let (s, _, _) = t.raw(up("evil.pdf", b"%PDF-1.4 /JavaScript (app.alert(1))".to_vec())).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _, _) = t.raw(up("virus.pdf", b"%PDF-1.4 X5O!P%@AP[4\\PZX54(P^)7CC)7}$EICAR-STANDARD-ANTIVIRUS-TEST-FILE!$H+H*".to_vec())).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _, _) = t.raw(up("prog.exe", b"MZ\x90\x00binary".to_vec())).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    use std::io::Write; let mut buf = std::io::Cursor::new(Vec::new()); { let mut z = zip::ZipWriter::new(&mut buf); z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap(); z.write_all(br#"<w:document><w:body><w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Imported</w:t></w:r></w:p></w:body></w:document>"#).unwrap(); z.finish().unwrap(); }
    let (s, b, _) = t.raw(up("letter.docx", buf.into_inner())).await; assert_eq!(s, StatusCode::CREATED); let v: serde_json::Value = serde_json::from_slice(&b).unwrap(); assert_eq!(v["type"], "docx"); }
#[tokio::test] async fn comments_mentions_and_threads() { let t = setup().await; let (o, _, _) = t.org().await; let id = t.doc(&o).await; let m = t.member(&o, "member").await; let (_, me) = t.get("/api/v1/auth/me", &m).await; let memail = me["user"]["email"].as_str().unwrap().to_string();
    let (s, c) = t.post(&format!("/api/v1/documents/{id}/comments"), &o, json!({"body": format!("Please check @{memail}"), "anchor":"p-2"})).await; assert_eq!(s, StatusCode::CREATED); assert_eq!(c["mentions"][0], memail);
    t.post(&format!("/api/v1/documents/{id}/comments"), &m, json!({"body":"Done","parent_id": c["id"]})).await;
    let (_, list) = t.get(&format!("/api/v1/documents/{id}/comments"), &o).await; assert_eq!(list.as_array().unwrap().len(), 2);
    let (_, n) = t.get("/api/v1/notifications", &m).await; assert!(n.as_array().unwrap().iter().any(|x| x["title"].as_str().unwrap().contains("mentioned"))); }
#[tokio::test] async fn collab_auth_respects_lock() { let t = setup().await; let (o, _, _) = t.org().await; let id = t.doc(&o).await; let v = t.member(&o, "viewer").await;
    let (_, a) = t.get(&format!("/api/v1/documents/{id}/collab-auth"), &o).await; assert_eq!(a["write"], true);
    let (_, a) = t.get(&format!("/api/v1/documents/{id}/collab-auth"), &v).await; assert_eq!(a["write"], false);
    t.post(&format!("/api/v1/documents/{id}/transition"), &o, json!({"to":"voided"})).await; let (_, a) = t.get(&format!("/api/v1/documents/{id}/collab-auth"), &o).await; assert_eq!(a["write"], false); }
#[tokio::test] async fn templates_custom_and_versioned() { let t = setup().await; let (o, _, _) = t.org().await; let id = t.doc(&o).await;
    let (s, v) = t.post("/api/v1/templates", &o, json!({"name":"My template","from_document_id": id})).await; assert_eq!(s, StatusCode::CREATED); let tid = v["id"].as_str().unwrap();
    let (_, tv) = t.get(&format!("/api/v1/templates/{tid}"), &o).await; assert_eq!(tv["variables"][0], "client.company");
    let (_, u) = t.put(&format!("/api/v1/templates/{tid}"), &o, json!({"name":"My template v2"})).await; assert_eq!(u["version"], 2);
    let (_, tpls) = t.get("/api/v1/templates", &o).await; let starter = tpls.as_array().unwrap().iter().find(|x| x["starter"] == true).unwrap()["id"].as_str().unwrap().to_string();
    let (s, _) = t.put(&format!("/api/v1/templates/{starter}"), &o, json!({"name":"hijack"})).await; assert_eq!(s, StatusCode::FORBIDDEN); }
#[tokio::test] async fn content_blocks_approval_requires_permission() { let t = setup().await; let (o, _, _) = t.org().await; let m = t.member(&o, "member").await;
    let (_, b) = t.post("/api/v1/content-blocks", &m, json!({"name":"Clause","kind":"clause","approved":true})).await; let (_, list) = t.get("/api/v1/content-blocks", &o).await;
    assert_eq!(list.as_array().unwrap().iter().find(|x| x["id"] == b["id"]).unwrap()["approved"], false);
    let (s, _) = t.put(&format!("/api/v1/content-blocks/{}", b["id"].as_str().unwrap()), &m, json!({"approved":true})).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = t.put(&format!("/api/v1/content-blocks/{}", b["id"].as_str().unwrap()), &o, json!({"approved":true})).await; assert_eq!(s, StatusCode::OK); }
#[tokio::test] async fn crm_crud_and_validation() { let t = setup().await; let (o, _, _) = t.org().await;
    let (s, _) = t.post("/api/v1/contacts", &o, json!({"first_name":"A","email":"not-an-email"})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (_, c) = t.post("/api/v1/companies", &o, json!({"name":"CRM Co","country":"IE"})).await; let cid = c["id"].as_str().unwrap();
    let (_, p) = t.post("/api/v1/contacts", &o, json!({"first_name":"Ann","last_name":"Lee","email":"ann@crm.co","company_id": cid})).await;
    let (_, co) = t.get(&format!("/api/v1/companies/{cid}"), &o).await; assert_eq!(co["contacts"].as_array().unwrap().len(), 1);
    t.put(&format!("/api/v1/contacts/{}", p["id"].as_str().unwrap()), &o, json!({"title":"CFO"})).await; let (_, ct) = t.get(&format!("/api/v1/contacts/{}", p["id"].as_str().unwrap()), &o).await; assert_eq!(ct["title"], "CFO");
    let (_, l) = t.get("/api/v1/contacts?q=ann", &o).await; assert_eq!(l["total"], 1); }
#[tokio::test] async fn gdpr_contact_erasure_and_export() { let t = setup().await; let (o, _, _) = t.org().await; let (_, p) = t.post("/api/v1/contacts", &o, json!({"first_name":"Erase","last_name":"Me","email":"erase@me.dev","phone":"+353"})).await; let pid = p["id"].as_str().unwrap();
    let (s, ex) = t.get(&format!("/api/v1/contacts/{pid}/export"), &o).await; assert_eq!(s, StatusCode::OK); assert_eq!(ex["subject"]["email"], "erase@me.dev");
    let (s, _) = t.post(&format!("/api/v1/contacts/{pid}/erase"), &o, json!({})).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.get(&format!("/api/v1/contacts/{pid}"), &o).await; assert_eq!(s, StatusCode::NOT_FOUND);
    let row: (String, Option<String>) = sqlx::query_as("SELECT email, phone FROM contacts WHERE id=$1::uuid").bind(pid).fetch_one(&t.st.pool).await.unwrap(); assert!(row.0.ends_with("@invalid")); assert!(row.1.is_none()); }
#[tokio::test] async fn rate_limiter_blocks_bruteforce() { let mut t = setup().await; t.st.login_limiter = std::sync::Arc::new(wigmore_api::security::RateLimiter::new(3, std::time::Duration::from_secs(60))); t.app = wigmore_api::app(t.st.clone());
    let email = format!("rl{}@t.dev", uniq()); let mut last = StatusCode::OK;
    for _ in 0..5 { let (s, _) = t.req("POST", "/api/v1/auth/login", None, Some(json!({"email": email, "password":"whatever-pass"}))).await; last = s; } assert_eq!(last, StatusCode::TOO_MANY_REQUESTS); }
