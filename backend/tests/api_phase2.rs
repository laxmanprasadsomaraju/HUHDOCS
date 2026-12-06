//! Phase 2 (recovery) API integration tests: idempotency, report filter trees + calculated fields
//! (cross-checked with independent SQL), dashboards + sharing, workflow versions/cancel/validation,
//! collaboration ticket + internal endpoints, image assets, rich print HTML, email queue,
//! PandaDoc migration centre.
mod common;
use axum::{body::Body, http::{Request, StatusCode}};
use serde_json::{json, Value};

async fn post_idem(t: &common::T, path: &str, token: &str, key: &str, body: Value) -> (StatusCode, Value, bool) {
    let req = Request::builder().method("POST").uri(path).header("content-type", "application/json").header("authorization", format!("Bearer {token}")).header("idempotency-key", key).body(Body::from(body.to_string())).unwrap();
    let (s, b, h) = t.raw(req).await;
    (s, serde_json::from_slice(&b).unwrap_or(Value::Null), h.get("idempotent-replayed").is_some())
}
fn items(v: &Value) -> Vec<Value> { v.as_array().cloned().or_else(|| v["items"].as_array().cloned()).unwrap_or_default() }

#[tokio::test]
async fn idempotency_key_prevents_duplicates() {
    let t = common::setup().await; let (tok, org, _) = t.org().await;
    let key = format!("k-{}", common::uniq());
    let body = json!({"title": "Idempotent doc"});
    let (s1, v1, r1) = post_idem(&t, "/api/v1/documents", &tok, &key, body.clone()).await;
    let (s2, v2, r2) = post_idem(&t, "/api/v1/documents", &tok, &key, body.clone()).await;
    assert_eq!(s1, StatusCode::CREATED, "{v1}"); assert_eq!(s2, StatusCode::CREATED); assert!(!r1); assert!(r2, "second call is a replay");
    assert_eq!(v1["id"], v2["id"]);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM documents WHERE org_id=$1::uuid AND title='Idempotent doc'").bind(&org).fetch_one(&t.st.pool).await.unwrap();
    assert_eq!(n, 1, "exactly one document created");
    let (s3, v3, _) = post_idem(&t, "/api/v1/documents", &tok, &key, json!({"title": "Different"})).await;
    assert_eq!(s3, StatusCode::UNPROCESSABLE_ENTITY, "{v3}");
    // another tenant using the same key is unaffected
    let (tok2, _, _) = t.org().await;
    let (s4, v4, r4) = post_idem(&t, "/api/v1/documents", &tok2, &key, body).await;
    assert_eq!(s4, StatusCode::CREATED); assert!(!r4); assert_ne!(v4["id"], v1["id"]);
}

#[tokio::test]
async fn report_filter_tree_and_calculated_fields_match_independent_sql() {
    let t = common::setup().await; let (tok, org, _) = t.org().await;
    for (title, n) in [("Alpha", 3), ("Beta", 2)] { for _ in 0..n { let (s, _) = t.post("/api/v1/documents", &tok, json!({"title": title})).await; assert_eq!(s, StatusCode::CREATED); } }
    let def = json!({"dataset":"documents","metrics":["count","completed"],"group_by":["status"],"relative":"all_time",
        "filter":{"op":"or","conditions":[{"field":"status","op":"eq","value":"draft"},{"op":"and","conditions":[{"field":"kind","op":"eq","value":"none"},{"field":"owner","op":"not_empty"}]}]},
        "calculated":[{"name":"completion_pct","formula":"completed / count * 100"}]});
    let (s, v) = t.post("/api/v1/reports/run", &tok, def).await; assert_eq!(s, StatusCode::OK, "{v}");
    let row = &v["rows"][0]; assert_eq!(row["status"], "draft");
    let independent: i64 = sqlx::query_scalar("SELECT count(*) FROM documents WHERE org_id=$1::uuid AND status='draft' AND deleted_at IS NULL").bind(&org).fetch_one(&t.st.pool).await.unwrap();
    assert_eq!(row["count"].as_i64().unwrap(), independent);
    let pct = row["completion_pct"].as_str().map(|x| x.parse::<f64>().unwrap()).or(row["completion_pct"].as_f64()).unwrap();
    assert_eq!(pct, 0.0, "{row}");
    assert!(v["totals"].get("completion_pct").is_none(), "ratios are not summed");
    let (s, _) = t.post("/api/v1/reports/run", &tok, json!({"dataset":"documents","calculated":[{"name":"x","formula":"count; DROP TABLE users"}]})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.post("/api/v1/reports/run", &tok, json!({"dataset":"documents","filter":{"field":"password_hash","op":"eq","value":"x"}})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn dashboards_crud_and_role_visibility() {
    let t = common::setup().await; let (owner, _, _) = t.org().await; let manager = t.member(&owner, "manager").await; let member = t.member(&owner, "manager").await; // a second manager
    let w = json!([{"title":"Docs by status","chart":"bar","definition":{"dataset":"documents","metrics":["count"],"group_by":["status"],"relative":"all_time"}}]);
    let (s, v) = t.post("/api/v1/dashboards", &manager, json!({"name":"Mgr private","widgets": w, "visibility":"private"})).await; assert_eq!(s, StatusCode::CREATED, "{v}");
    let id = v["id"].as_str().unwrap().to_string();
    let (s, d) = t.get(&format!("/api/v1/dashboards/{id}/data"), &manager).await; assert_eq!(s, StatusCode::OK); assert_eq!(d["widgets"][0]["title"], "Docs by status");
    let (s, _) = t.get(&format!("/api/v1/dashboards/{id}"), &owner).await; assert_eq!(s, StatusCode::OK, "admins see everything");
    let (s, _) = t.get(&format!("/api/v1/dashboards/{id}"), &member).await; assert_eq!(s, StatusCode::NOT_FOUND, "private to the manager");
    let (s, _) = t.put(&format!("/api/v1/dashboards/{id}"), &manager, json!({"visibility":"roles","shared_roles":["manager"]})).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.get(&format!("/api/v1/dashboards/{id}"), &member).await; assert_eq!(s, StatusCode::OK, "shared with the manager role");
    let (s, _) = t.put(&format!("/api/v1/dashboards/{id}"), &member, json!({"name":"hijack"})).await; assert_eq!(s, StatusCode::FORBIDDEN, "only creator/admin may edit");
    let (s, bad) = t.post("/api/v1/dashboards", &manager, json!({"name":"bad","widgets":[{"chart":"pie3d","definition":{"dataset":"documents"}}]})).await; assert_eq!(s, StatusCode::BAD_REQUEST, "{bad}");
    let (s, _) = t.delete(&format!("/api/v1/dashboards/{id}"), &owner).await; assert_eq!(s, StatusCode::NO_CONTENT);
}

#[tokio::test]
async fn workflow_versions_validation_and_cancel() {
    let t = common::setup().await; let (tok, _, _) = t.org().await;
    let loopdef = json!({"start":"a","steps":[{"id":"a","type":"create_task","config":{"title":"x"},"next":"b"},{"id":"b","type":"condition","config":{"field":"payload.x","op":"eq","value":"1"},"on_true":"a"}]});
    let (s, v) = t.post("/api/v1/workflows", &tok, json!({"name":"loop","trigger":"document.completed","definition": loopdef})).await; assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    let def = json!({"start":"w","steps":[{"id":"w","type":"delay","config":{"seconds":3600},"next":"t"},{"id":"t","type":"create_task","config":{"title":"after delay"}}]});
    let (s, v) = t.post("/api/v1/workflows", &tok, json!({"name":"delayed","trigger":"document.completed","definition": def})).await; assert_eq!(s, StatusCode::CREATED, "{v}");
    let id = v["id"].as_str().unwrap().to_string();
    let (s, _) = t.put(&format!("/api/v1/workflows/{id}"), &tok, json!({"definition": def})).await; assert_eq!(s, StatusCode::OK);
    let (_, vers) = t.get(&format!("/api/v1/workflows/{id}/versions"), &tok).await; assert_eq!(items(&vers).len(), 2);
    let org: uuid::Uuid = sqlx::query_scalar("SELECT org_id FROM workflows WHERE id=$1::uuid").bind(&id).fetch_one(&t.st.pool).await.unwrap();
    wigmore_api::worker::run_workflow(&t.st, org, &json!({"workflow_id": id, "idempotency_key": "cancel-me", "payload": {}})).await.unwrap();
    let run: uuid::Uuid = sqlx::query_scalar("SELECT id FROM workflow_runs WHERE workflow_id=$1::uuid").bind(&id).fetch_one(&t.st.pool).await.unwrap();
    let (s, b) = t.post(&format!("/api/v1/workflow-runs/{run}/cancel"), &tok, json!({})).await; assert_eq!(s, StatusCode::OK, "{b}");
    // the delayed resume job finds the run cancelled and does nothing
    wigmore_api::worker::run_workflow(&t.st, org, &json!({"workflow_id": id, "run_id": run, "resume_step": "t", "idempotency_key": "cancel-me", "payload": {}})).await.unwrap();
    let status: String = sqlx::query_scalar("SELECT status FROM workflow_runs WHERE id=$1").bind(run).fetch_one(&t.st.pool).await.unwrap();
    let tasks: i64 = sqlx::query_scalar("SELECT count(*) FROM tasks WHERE org_id=$1 AND title='after delay'").bind(org).fetch_one(&t.st.pool).await.unwrap();
    assert_eq!(status, "cancelled"); assert_eq!(tasks, 0);
}

#[tokio::test]
async fn collaboration_ticket_and_internal_endpoints() {
    unsafe { std::env::set_var("COLLAB_SECRET", "integration-test-collab-secret-123"); }
    let t = common::setup().await; let (tok, _, _) = t.org().await; let viewer = t.member(&tok, "viewer").await; let d = t.doc(&tok).await;
    let (s, tk) = t.post(&format!("/api/v1/documents/{d}/collab-ticket"), &tok, json!({})).await;
    assert_eq!(s, StatusCode::OK, "{tk}"); assert_eq!(tk["write"], true);
    let call = |body: Value, secret: &str| Request::builder().method("POST").uri("/api/v1/internal/collab/authorize").header("content-type", "application/json").header("x-collab-secret", secret).body(Body::from(body.to_string())).unwrap();
    let (s, _, _) = t.raw(call(json!({"ticket": tk["ticket"]}), "wrong-secret-wrong-secret")).await; assert_eq!(s, StatusCode::UNAUTHORIZED);
    let (s, b, _) = t.raw(call(json!({"ticket": tk["ticket"], "document_name": d}), "integration-test-collab-secret-123")).await; assert_eq!(s, StatusCode::OK);
    let r: Value = serde_json::from_slice(&b).unwrap(); assert_eq!(r["write"], true);
    let (_, vt) = t.post(&format!("/api/v1/documents/{d}/collab-ticket"), &viewer, json!({})).await;
    let (_, b, _) = t.raw(call(json!({"ticket": vt["ticket"]}), "integration-test-collab-secret-123")).await;
    let rv: Value = serde_json::from_slice(&b).unwrap(); assert_eq!(rv["read"], true); assert_eq!(rv["write"], false, "viewer is read-only");
    // store is refused once the document leaves draft
    let (s, _) = t.post(&format!("/api/v1/documents/{d}/request-approval"), &tok, json!({})).await; assert_eq!(s, StatusCode::OK);
    let org = r["org_id"].as_str().unwrap();
    let put = Request::builder().method("PUT").uri(format!("/api/v1/internal/collab/documents/{d}")).header("content-type", "application/json").header("x-collab-secret", "integration-test-collab-secret-123")
        .body(Body::from(json!({"org_id": org, "content": {"type":"doc","content":[]}, "ydoc": "AAA=", "editors": []}).to_string())).unwrap();
    let (s, _, _) = t.raw(put).await; assert_eq!(s, StatusCode::CONFLICT);
}

#[tokio::test]
async fn image_asset_upload_and_print_html_inlines_it() {
    let t = common::setup().await; let (tok, _, _) = t.org().await;
    let png: &[u8] = &[0x89, b'P', b'N', b'G', 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 13, b'I', b'H', b'D', b'R'];
    let bnd = "XBOUNDARYX";
    let mut body = format!("--{bnd}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.png\"\r\nContent-Type: image/png\r\n\r\n").into_bytes(); body.extend_from_slice(png); body.extend_from_slice(format!("\r\n--{bnd}--\r\n").as_bytes());
    let req = Request::builder().method("POST").uri("/api/v1/assets").header("authorization", format!("Bearer {tok}")).header("content-type", format!("multipart/form-data; boundary={bnd}")).body(Body::from(body)).unwrap();
    let (s, b, _) = t.raw(req).await; assert_eq!(s, StatusCode::CREATED, "{}", String::from_utf8_lossy(&b));
    let a: Value = serde_json::from_slice(&b).unwrap(); let url = a["url"].as_str().unwrap();
    let (s, v) = t.post("/api/v1/documents", &tok, json!({"title":"img","content":{"type":"doc","content":[{"type":"image","attrs":{"src": url, "caption":"Cap"}}]}})).await; assert_eq!(s, StatusCode::CREATED);
    let req = Request::builder().uri(format!("/api/v1/documents/{}/export.html", v["id"].as_str().unwrap())).header("authorization", format!("Bearer {tok}")).body(Body::empty()).unwrap();
    let (s, html, _) = t.raw(req).await; assert_eq!(s, StatusCode::OK);
    let html = String::from_utf8_lossy(&html); assert!(html.contains("data:image/png;base64,")); assert!(html.contains("<figcaption>Cap</figcaption>"));
    let (tok2, _, _) = t.org().await;
    let req = Request::builder().uri(url).header("authorization", format!("Bearer {tok2}")).body(Body::empty()).unwrap();
    let (s, _, _) = t.raw(req).await; assert_eq!(s, StatusCode::NOT_FOUND, "another tenant cannot read the asset");
    let mut body = format!("--{bnd}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"a.pdf\"\r\n\r\n").into_bytes(); body.extend_from_slice(b"%PDF-1.4 x"); body.extend_from_slice(format!("\r\n--{bnd}--\r\n").as_bytes());
    let req = Request::builder().method("POST").uri("/api/v1/assets").header("authorization", format!("Bearer {tok}")).header("content-type", format!("multipart/form-data; boundary={bnd}")).body(Body::from(body)).unwrap();
    let (s, _, _) = t.raw(req).await; assert_eq!(s, StatusCode::BAD_REQUEST, "non-images refused");
}

#[tokio::test]
async fn emails_are_queued_with_branding_and_header_injection_is_refused() {
    let t = common::setup().await;
    let to = format!("cap-{}@test.dev", common::uniq());
    let id = wigmore_api::mailer::queue(&t.st.pool, None, &to, "Please sign: X", "Open https://x.test/sign/1").await.unwrap();
    let (status, html, kind): (String, Option<String>, String) = sqlx::query_as("SELECT status, html, kind FROM outbox_emails WHERE id=$1").bind(id).fetch_one(&t.st.pool).await.unwrap();
    assert_eq!(status, "queued"); assert!(html.unwrap().contains("href=\"https://x.test/sign/1\"")); assert_eq!(kind, "signature_request");
    assert!(wigmore_api::mailer::queue(&t.st.pool, None, "bad\r\nBcc: x@y", "s", "b").await.is_err(), "header injection refused");
}

#[tokio::test]
async fn pandadoc_migration_preview_execute_resume_and_dedupe() {
    let t = common::setup().await; let (tok, org, _) = t.org().await;
    let data: Value = serde_json::from_str(include_str!("fixtures/pandadoc/export.json")).unwrap();
    // 1. dry run: nothing written, per-item outcome reported
    let (s, v) = t.post("/api/v1/migration/runs", &tok, json!({"data": data, "dry_run": true})).await; assert_eq!(s, StatusCode::CREATED, "{v}");
    assert_eq!(v["status"], "previewed"); assert_eq!(v["summary"]["contacts"]["would_create"], 2, "{v}"); assert_eq!(v["summary"]["contacts"]["invalid"], 1); assert_eq!(v["summary"]["contacts"]["duplicate"], 1);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM contacts WHERE org_id=$1::uuid AND email ILIKE '%contoso.example'").bind(&org).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(n, 0, "dry run writes nothing");
    // 2. execute the previewed run (resume with dry_run=false)
    let run = v["id"].as_str().unwrap().to_string();
    let (s, v) = t.post(&format!("/api/v1/migration/runs/{run}/resume"), &tok, json!({"dry_run": false})).await; assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["summary"]["contacts"]["created"], 2, "{v}"); assert_eq!(v["summary"]["contacts"]["duplicate"], 1, "case-insensitive email duplicate inside the batch");
    assert_eq!(v["summary"]["products"]["created"], 1); assert_eq!(v["summary"]["products"]["invalid"], 1);
    assert_eq!(v["summary"]["documents"]["created"], 3);
    // 3. signed PDF archived byte-for-byte with its hash and completed status
    let (st_, hash): (String, String) = sqlx::query_as("SELECT status, frozen_hash FROM documents WHERE org_id=$1::uuid AND external_ref->>'pandadoc_id'='pdd_1'").bind(&org).fetch_one(&t.st.pool).await.unwrap();
    assert_eq!(st_, "completed"); assert_eq!(hash.len(), 64);
    // 4. second run of the same export creates nothing new
    let (_, v2) = t.post("/api/v1/migration/runs", &tok, json!({"data": data, "dry_run": false})).await;
    assert!(v2["summary"]["contacts"].get("created").is_none(), "{v2}"); assert_eq!(v2["summary"]["documents"]["duplicate"], 3);
    let (_, hist) = t.get("/api/v1/migration/runs", &tok).await; assert!(items(&hist).len() >= 2);
    let (s, detail) = t.get(&format!("/api/v1/migration/runs/{run}"), &tok).await; assert_eq!(s, StatusCode::OK); assert!(detail["items"].as_array().unwrap().iter().any(|i| i["message"].as_str().unwrap_or("").contains("invalid email")));
}
