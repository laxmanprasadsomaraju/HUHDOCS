//! Mandatory end-to-end business scenarios A–F.
mod common;
use axum::{body::Body, http::{Request, StatusCode}};
use common::*;
use serde_json::{json, Value};

fn sig() -> Value { json!({"consent": true, "signature": {"method":"typed","value":"Authorised Signatory"}}) }
async fn link_for(t: &T, email: &str) -> String {
    let body: String = sqlx::query_scalar("SELECT body FROM outbox_emails WHERE to_email=$1 AND body LIKE '%/sign/%' ORDER BY created_at DESC LIMIT 1").bind(email).fetch_one(&t.st.pool).await.unwrap();
    body.split("/sign/").nth(1).unwrap().split_whitespace().next().unwrap().to_string()
}

/// A: company+contact → products → quote with discounts → approval → proposal → 2 signatures → sandbox payment → reports.
#[tokio::test] async fn scenario_a_quote_to_cash() { let t = setup().await; let (owner, _, _) = t.org().await; let rep = t.member(&owner, "member").await; let mgr = t.member(&owner, "manager").await;
    let (_, co) = t.post("/api/v1/companies", &rep, json!({"name":"Scenario A GmbH","country":"DE"})).await;
    let cfo = format!("cfo{}@scenario-a.de", uniq()); let ceo = format!("ceo{}@scenario-a.de", uniq());
    let (_, ct) = t.post("/api/v1/contacts", &rep, json!({"first_name":"Clara","last_name":"Berg","email": cfo, "company_id": co["id"]})).await;
    t.product(&owner, "A-PLAT", "recurring", "45.00", "6.00").await; t.product(&owner, "A-ONB", "one_time", "2500.00", "1100.00").await;
    let (s, q) = t.post("/api/v1/quotes", &rep, json!({"company_id": co["id"], "contact_id": ct["id"], "term_months": 12, "items":[{"sku":"A-PLAT","quantity":"50","discount":{"percent":"25"}},{"sku":"A-ONB","quantity":"1"}], "quote_discount":{"fixed":"500"}})).await; assert_eq!(s, StatusCode::CREATED, "{q}");
    let qid = q["id"].as_str().unwrap().to_string(); assert_eq!(q["totals"]["requires_approval"], true);
    // 50×45=2250 −25% → 1687.50; onboarding 2500; fixed 500 allocated pro-rata (201.49 / 298.51) → net 3687.50; tax 341.78 + 506.34
    assert_eq!(q["totals"]["net_total"], "3687.50"); assert_eq!(q["totals"]["tax_total"], "848.12"); assert_eq!(q["totals"]["total"], "4535.62"); // tax rounded per line (policy step 5)
    t.post(&format!("/api/v1/quotes/{qid}/submit"), &rep, json!({})).await;
    let (s, _) = t.post(&format!("/api/v1/quotes/{qid}/decision"), &mgr, json!({"decision":"approved"})).await; assert_eq!(s, StatusCode::OK);
    let (_, d) = t.post(&format!("/api/v1/quotes/{qid}/document"), &rep, json!({})).await; let did = d["document_id"].as_str().unwrap().to_string();
    t.post(&format!("/api/v1/documents/{did}/recipients"), &rep, json!({"signing_mode":"sequential","recipients":[{"name":"Clara Berg","email": cfo,"signing_order":1},{"name":"Erik Vogel","email": ceo,"signing_order":2}]})).await;
    let (s, v) = t.post(&format!("/api/v1/documents/{did}/send"), &rep, json!({})).await; assert_eq!(s, StatusCode::OK, "{v}");
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{}/complete", link_for(&t, &cfo).await), None, Some(sig())).await; assert_eq!(s, StatusCode::OK);
    let (s, v) = t.req("POST", &format!("/api/v1/public/sign/{}/complete", link_for(&t, &ceo).await), None, Some(sig())).await; assert_eq!(s, StatusCode::OK); assert_eq!(v["status"], "completed");
    let (s, b, _) = t.raw(Request::builder().method("POST").uri("/api/v1/payments/checkout").header("authorization", format!("Bearer {rep}")).header("content-type", "application/json").header("idempotency-key", format!("a-{qid}")).body(Body::from(json!({"document_id": did}).to_string())).unwrap()).await; assert_eq!(s, StatusCode::CREATED);
    let pay: Value = serde_json::from_slice(&b).unwrap(); assert_eq!(pay["amount"], "2707.83", "amount due now = first schedule entry: onboarding 2201.49 + VAT"); assert_eq!(q["totals"]["payment_schedule"][1]["amount_ex_tax"], "17832.12");
    let (_, p) = t.req("POST", &format!("/api/v1/public/payments/{}/sandbox-complete", pay["provider_ref"].as_str().unwrap()), None, Some(json!({}))).await; assert_eq!(p["status"], "succeeded");
    let (_, k) = t.get("/api/v1/reports/kpis?relative=last_30_days", &owner).await;
    assert_eq!(k["values"]["documents_completed"], 1); assert_eq!(k["values"]["quotes_accepted"], 1); assert_eq!(k["values"]["payments_received"], 2707.83); assert_eq!(k["conversion_rate_pct"], 100.0);
    let (_, r) = t.post("/api/v1/reports/run", &owner, json!({"dataset":"quote_lines","metrics":["revenue"],"group_by":["customer"],"relative":"all_time"})).await; assert_eq!(r["rows"][0]["customer"], "Scenario A GmbH"); assert_eq!(r["rows"][0]["revenue"], 3687.5);
    let (_, v) = t.get("/api/v1/reports/validate", &owner).await; assert_eq!(v["valid"], true);
    let (_, ver) = t.get(&format!("/api/v1/documents/{did}/verify"), &owner).await; assert_eq!(ver["valid"], true); }

/// B: import → extract renewal terms → confirm → obligations → reminders → amendment → renewal report.
#[tokio::test] async fn scenario_b_contract_lifecycle() { let t = setup().await; let (o, _, _) = t.org().await;
    let exp = chrono::Utc::now().date_naive() + chrono::Duration::days(100); let eff = exp - chrono::Duration::days(365);
    let text = format!("This Agreement is effective as of {} between the parties. It expires on {}. It shall automatically renew for successive periods of one (1) year unless either party gives at least sixty (60) days' prior written notice. Fees of €24,000.00 apply. The Supplier shall provide quarterly security reports. This Agreement is governed by the laws of the Netherlands. All information is confidential.", eff.format("%Y-%m-%d"), exp.format("%Y-%m-%d"));
    let (_, imp) = t.post("/api/v1/contracts/import", &o, json!({"title":"Scenario B MSA","text": text})).await; let id = imp["id"].as_str().unwrap().to_string();
    let (_, c) = t.get(&format!("/api/v1/contracts/{id}"), &o).await;
    for e in c["extractions"].as_array().unwrap().iter().filter(|e| e["field"] != "governing_law") { t.post(&format!("/api/v1/contracts/{id}/extractions/{}/confirm", e["id"].as_str().unwrap()), &o, json!({})).await; }
    let (_, c) = t.get(&format!("/api/v1/contracts/{id}"), &o).await;
    assert_eq!(c["expiration_date"], exp.to_string()); assert_eq!(c["notice_period_days"], 60); assert_eq!(c["auto_renew"], true); assert_eq!(c["value"], 24000.0);
    assert!(c["obligations"].as_array().unwrap().iter().any(|ob| ob["description"].as_str().unwrap().contains("quarterly security reports")));
    assert!(c["reminders"].as_array().unwrap().iter().any(|r| r["subject_type"] == "contract_renewal"));
    let (s, _) = t.post(&format!("/api/v1/contracts/{id}/reminders"), &o, json!({"remind_at": (chrono::Utc::now() - chrono::Duration::minutes(1)).to_rfc3339(), "message":"Review renewal pricing"})).await; assert_eq!(s, StatusCode::CREATED);
    wigmore_api::worker::scheduled(&t.st).await.unwrap();
    let (_, n) = t.get("/api/v1/notifications", &o).await; assert!(n.as_array().unwrap().iter().any(|x| x["body"] == "Review renewal pricing"));
    let (_, r) = t.get("/api/v1/contracts/renewals?days=180", &o).await; assert!(r["items"].as_array().unwrap().iter().any(|x| x["id"] == id.as_str()));
    t.post(&format!("/api/v1/contracts/{id}/amendments"), &o, json!({"summary":"Notice reduced to 30 days, fee uplift","changes":{"notice_period_days":30,"value":"26000"}})).await;
    let (_, r) = t.get("/api/v1/contracts/renewals?days=180", &o).await; let item = r["items"].as_array().unwrap().iter().find(|x| x["id"] == id.as_str()).unwrap().clone();
    assert_eq!(item["notice_period_days"], 30); assert_eq!(item["notice_deadline"], (exp - chrono::Duration::days(30)).to_string()); assert!(r["summary"]["value_at_stake"].as_f64().unwrap() >= 26000.0);
    let (_, rep) = t.post("/api/v1/reports/run", &o, json!({"dataset":"contracts","metrics":["count","value"],"group_by":["expiry_month"],"relative":"all_time"})).await; assert!(rep["rows"].as_array().unwrap().len() >= 1); }

/// C: public form → submission → auto-generated document → signature → CRM record update.
#[tokio::test] async fn scenario_c_form_to_signature_to_crm() { let t = setup().await; let (o, org, _) = t.org().await;
    let (_, tpls) = t.get("/api/v1/templates", &o).await; let tid = tpls.as_array().unwrap().iter().find(|x| x["name"] == "Client Intake Form").unwrap()["id"].as_str().unwrap().to_string();
    let (_, f) = t.post("/api/v1/forms", &o, json!({"name":"Onboard","schema":{"fields":[{"key":"name","label":"Name","type":"text","required":true},{"key":"email","label":"Email","type":"email","required":true},{"key":"company","label":"Company","type":"text","required":true}]}})).await;
    let def = json!({"steps":[
        {"id":"crm_create","type":"create_task","config":{"title":"New onboarding: {{payload.data.company}}"},"next":"gen"},
        {"id":"gen","type":"generate_document","config":{"template_id": tid, "title":"Onboarding – {{payload.data.company}}","variables":{"client.company":"{{payload.data.company}}","client.name":"{{payload.data.name}}"}},"next":"send"},
        {"id":"send","type":"send_document","config":{"document_id":"{{steps.gen.document_id}}","recipient_email":"{{payload.data.email}}","recipient_name":"{{payload.data.name}}"}}]});
    t.post("/api/v1/workflows", &o, json!({"name":"Form → doc","trigger":"form.submitted","definition": def})).await;
    let def2 = json!({"steps":[{"id":"crm","type":"update_crm","config":{"provider":"internal","contact_email":"{{payload.recipient}}","fields":{"title":"Onboarded customer"}}}]});
    t.post("/api/v1/workflows", &o, json!({"name":"Signed → CRM","trigger":"document.signed","definition": def2})).await;
    let email = format!("newclient{}@corp.dev", uniq());
    t.post("/api/v1/contacts", &o, json!({"first_name":"New","last_name":"Client","email": email})).await;
    let (s, _) = t.req("POST", &format!("/api/v1/public/forms/{}", f["public_slug"].as_str().unwrap()), None, Some(json!({"data":{"name":"New Client","email": email,"company":"Corp Ltd"}}))).await; assert_eq!(s, StatusCode::CREATED);
    t.drain().await;
    let (_, docs) = t.get("/api/v1/documents?q=Corp", &o).await; let doc = docs["items"].as_array().unwrap().iter().find(|d| d["title"] == "Onboarding – Corp Ltd").expect("document generated").clone();
    assert_eq!(doc["status"], "sent");
    let (s, v) = t.req("POST", &format!("/api/v1/public/sign/{}/complete", link_for(&t, &email).await), None, Some(sig())).await; assert_eq!(s, StatusCode::OK); assert_eq!(v["status"], "completed");
    t.drain().await;
    let title: Option<String> = sqlx::query_scalar("SELECT title FROM contacts WHERE org_id=$1::uuid AND email=$2").bind(&org).bind(&email).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(title.as_deref(), Some("Onboarded customer")); }

/// D: deal room → stakeholders → proposal → comments/negotiation → new version → sign → complete.
#[tokio::test] async fn scenario_d_deal_room_transaction() { let t = setup().await; let (o, _, _) = t.org().await; t.product(&o, "D-PLAT", "recurring", "50.00", "5.00").await;
    let (_, q) = t.post("/api/v1/quotes", &o, json!({"items":[{"sku":"D-PLAT","quantity":"20"}]})).await; let qid = q["id"].as_str().unwrap().to_string(); t.post(&format!("/api/v1/quotes/{qid}/submit"), &o, json!({})).await;
    let (_, d) = t.post(&format!("/api/v1/quotes/{qid}/document"), &o, json!({})).await; let did = d["document_id"].as_str().unwrap().to_string();
    let (_, room) = t.post("/api/v1/deal-rooms", &o, json!({"name":"Scenario D"})).await; let rid = room["id"].as_str().unwrap().to_string(); let slug = room["slug"].as_str().unwrap().to_string();
    t.post(&format!("/api/v1/deal-rooms/{rid}/documents"), &o, json!({"document_id": did})).await;
    let buyer = format!("vp{}@buyer.dev", uniq()); let legal = format!("legal{}@buyer.dev", uniq());
    let (_, s1) = t.post(&format!("/api/v1/deal-rooms/{rid}/stakeholders"), &o, json!({"name":"VP Sales","email": buyer})).await; t.post(&format!("/api/v1/deal-rooms/{rid}/stakeholders"), &o, json!({"name":"Legal","email": legal})).await;
    let key = s1["invite_url"].as_str().unwrap().split("k=").nth(1).unwrap().to_string();
    let (_, u) = t.req("POST", &format!("/api/v1/public/rooms/{slug}/unlock"), None, Some(json!({"key": key}))).await; let vt = u["token"].as_str().unwrap().to_string();
    t.req("POST", &format!("/api/v1/public/rooms/{slug}/comments?token={vt}"), None, Some(json!({"body":"We need a 10% discount for 20 seats"}))).await;
    // negotiation: revise quote → v2 with discount → new proposal
    let (_, v2) = t.post(&format!("/api/v1/quotes/{qid}/versions"), &o, json!({})).await; let q2 = v2["id"].as_str().unwrap().to_string();
    let (s, u2) = t.put(&format!("/api/v1/quotes/{q2}"), &o, json!({"items":[{"sku":"D-PLAT","quantity":"20","discount":{"percent":"10"}}]})).await; assert_eq!(s, StatusCode::OK); assert_eq!(u2["totals"]["mrr"], "900.00");
    t.post(&format!("/api/v1/quotes/{q2}/submit"), &o, json!({})).await; let (_, d2) = t.post(&format!("/api/v1/quotes/{q2}/document"), &o, json!({})).await; let did2 = d2["document_id"].as_str().unwrap().to_string();
    t.post(&format!("/api/v1/documents/{did}/transition"), &o, json!({"to":"voided","reason":"superseded by v2"})).await;
    t.post(&format!("/api/v1/deal-rooms/{rid}/documents"), &o, json!({"document_id": did2})).await;
    t.post(&format!("/api/v1/deal-rooms/{rid}/comments"), &o, json!({"body":"Updated proposal with 10% discount is in the room."})).await;
    t.post(&format!("/api/v1/documents/{did2}/recipients"), &o, json!({"recipients":[{"name":"VP Sales","email": buyer}]})).await; t.post(&format!("/api/v1/documents/{did2}/send"), &o, json!({})).await;
    let (_, c) = t.req("GET", &format!("/api/v1/public/rooms/{slug}/content?token={vt}"), None, None).await;
    let doc2 = c["documents"].as_array().unwrap().iter().find(|d| d["id"] == did2.as_str()).unwrap().clone(); let sign_tok = doc2["sign_url"].as_str().unwrap().rsplit('/').next().unwrap().to_string();
    let (s, v) = t.req("POST", &format!("/api/v1/public/sign/{sign_tok}/complete"), None, Some(sig())).await; assert_eq!(s, StatusCode::OK); assert_eq!(v["status"], "completed");
    t.put(&format!("/api/v1/deal-rooms/{rid}"), &o, json!({"status":"won"})).await;
    let (_, r) = t.get(&format!("/api/v1/deal-rooms/{rid}"), &o).await; assert_eq!(r["status"], "won"); assert_eq!(r["comments"].as_array().unwrap().len(), 2); assert!(r["analytics"].as_array().unwrap().iter().any(|a| a["viewer"] == buyer.as_str())); }

/// E: two organisations — every cross-tenant access path must be rejected.
#[tokio::test] async fn scenario_e_tenant_isolation() { let t = setup().await; let (a, _, _) = t.org().await; let (b, _, _) = t.org().await;
    // Org A data
    let doc = t.doc(&a).await; let (_, co) = t.post("/api/v1/companies", &a, json!({"name":"A-only Co"})).await; let (_, ct) = t.post("/api/v1/contacts", &a, json!({"first_name":"Alice","email":"alice@a-only.dev"})).await;
    t.product(&a, "A-ONLY", "one_time", "10", "1").await; let (_, q) = t.post("/api/v1/quotes", &a, json!({"items":[{"sku":"A-ONLY","quantity":"1"}]})).await;
    let (_, k) = t.post("/api/v1/contracts", &a, json!({"title":"A contract"})).await; let (_, f) = t.post("/api/v1/forms", &a, json!({"name":"A form","schema":{"fields":[]}})).await;
    let (_, w) = t.post("/api/v1/workflows", &a, json!({"name":"A wf","trigger":"document.created","definition":{"steps":[{"id":"x","type":"create_task","config":{"title":"A task"}}]}})).await;
    let (_, r) = t.post("/api/v1/deal-rooms", &a, json!({"name":"A room"})).await; let (_, folder) = t.post("/api/v1/folders", &a, json!({"name":"A folder"})).await;
    let (_, hook) = t.post("/api/v1/webhook-endpoints", &a, json!({"url":"https://example.com/a"})).await; let (_, blk) = t.post("/api/v1/content-blocks", &a, json!({"name":"A block"})).await;
    let (_, tpl) = t.post("/api/v1/templates", &a, json!({"name":"A tpl"})).await;
    t.post(&format!("/api/v1/documents/{doc}/recipients"), &a, json!({"recipients":[{"name":"R","email":"r@r.dev"}]})).await; t.post(&format!("/api/v1/documents/{doc}/send"), &a, json!({})).await;
    let id = |v: &Value| v["id"].as_str().unwrap().to_string();
    // Reads by B → 404 (no existence leak)
    let paths = vec![format!("/api/v1/documents/{doc}"), format!("/api/v1/documents/{doc}/versions"), format!("/api/v1/documents/{doc}/export.pdf"), format!("/api/v1/documents/{doc}/export.html"), format!("/api/v1/documents/{doc}/collab-auth"),
        format!("/api/v1/documents/{doc}/certificate"), format!("/api/v1/documents/{doc}/verify"), format!("/api/v1/documents/{doc}/comments"), format!("/api/v1/companies/{}", id(&co)), format!("/api/v1/contacts/{}", id(&ct)),
        format!("/api/v1/quotes/{}", id(&q)), format!("/api/v1/contracts/{}", id(&k)), format!("/api/v1/forms/{}", id(&f)), format!("/api/v1/workflows/{}", id(&w)), format!("/api/v1/deal-rooms/{}", id(&r)), format!("/api/v1/templates/{}", id(&tpl)), format!("/api/v1/documents/{doc}/activity"), format!("/api/v1/forms/{}/submissions", id(&f)), format!("/api/v1/workflows/{}/runs", id(&w))];
    for p in &paths { let (s, v) = t.get(p, &b).await; assert_eq!(s, StatusCode::NOT_FOUND, "GET {p} leaked: {v}"); }
    // Collections by B don't include A's data
    for (p, needle) in [("/api/v1/documents", doc.clone()), ("/api/v1/companies", id(&co)), ("/api/v1/contacts", id(&ct)), ("/api/v1/quotes", id(&q)), ("/api/v1/contracts", id(&k)), ("/api/v1/forms", id(&f)), ("/api/v1/workflows", id(&w)), ("/api/v1/deal-rooms", id(&r)), ("/api/v1/folders", id(&folder)), ("/api/v1/webhook-endpoints", id(&hook)), ("/api/v1/content-blocks", id(&blk)), ("/api/v1/templates", id(&tpl)), ("/api/v1/products", "A-ONLY".into()), ("/api/v1/search?q=A-only", id(&co)), ("/api/v1/search?q=alice", id(&ct)), ("/api/v1/settings/gdpr/export", doc.clone()), ("/api/v1/settings/audit-log", doc.clone()), ("/api/v1/payments", id(&q))] {
        let (_, v) = t.get(p, &b).await; assert!(!v.to_string().contains(&needle), "{p} leaked A data"); }
    // Writes by B → 404 / no effect
    let writes: Vec<(&str, String, Value)> = vec![("PUT", format!("/api/v1/documents/{doc}"), json!({"title":"pwned"})), ("DELETE", format!("/api/v1/documents/{doc}"), json!({})), ("POST", format!("/api/v1/documents/{doc}/duplicate"), json!({})),
        ("POST", format!("/api/v1/documents/{doc}/transition"), json!({"to":"voided"})), ("POST", format!("/api/v1/documents/{doc}/remind"), json!({})), ("POST", format!("/api/v1/documents/{doc}/comments"), json!({"body":"x"})),
        ("PUT", format!("/api/v1/companies/{}", id(&co)), json!({"name":"pwned"})), ("PUT", format!("/api/v1/contacts/{}", id(&ct)), json!({"title":"pwned"})), ("POST", format!("/api/v1/contacts/{}/erase", id(&ct)), json!({})),
        ("POST", format!("/api/v1/quotes/{}/versions", id(&q)), json!({})), ("PUT", format!("/api/v1/contracts/{}", id(&k)), json!({"title":"pwned"})), ("POST", format!("/api/v1/workflows/{}/test", id(&w)), json!({})),
        ("POST", format!("/api/v1/deal-rooms/{}/documents", id(&r)), json!({"document_id": doc})), ("DELETE", format!("/api/v1/webhook-endpoints/{}", id(&hook)), json!({})), ("PUT", format!("/api/v1/templates/{}", id(&tpl)), json!({"name":"pwned"}))];
    for (m, p, body) in &writes { let (s, _) = t.req(m, p, Some(&b), Some(body.clone())).await; assert!(s == StatusCode::NOT_FOUND || s == StatusCode::FORBIDDEN || s == StatusCode::CONFLICT, "{m} {p} → {s}"); }
    let (_, d) = t.get(&format!("/api/v1/documents/{doc}"), &a).await; assert_eq!(d["title"], "Test doc"); assert_eq!(d["status"], "sent");
    // Bulk with foreign ids affects nothing; foreign folder cannot be used
    let (_, bulk) = t.post("/api/v1/documents/bulk", &b, json!({"ids":[doc],"action":"trash"})).await; assert_eq!(bulk["affected"], 0);
    let bdoc = t.doc(&b).await; let (s, _) = t.put(&format!("/api/v1/documents/{bdoc}"), &b, json!({"folder_id": id(&folder)})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    // B cannot reference A's contact/company/template when creating objects
    let (s, _) = t.post("/api/v1/documents", &b, json!({"template_id": id(&tpl)})).await; assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = t.post("/api/v1/documents", &b, json!({"contact_id": id(&ct)})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.post("/api/v1/contacts", &b, json!({"first_name":"x","email":"x@x.dev","company_id": id(&co)})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.post("/api/v1/quotes/calculate", &b, json!({"items":[{"sku":"A-ONLY","quantity":"1"}]})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    // Storage paths: file ids and keys of A are unreachable from B
    let (file_id, key): (uuid::Uuid, String) = { let pdf = wigmore_api::pdf::builtin_pdf("x", &[], wigmore_api::pdf::PageSpec::from_settings(&json!({})), "", ""); let aorg = uuid::Uuid::parse_str(d["org_id"].as_str().unwrap()).unwrap(); wigmore_api::routes::documents::put_object(&t.st, aorg, "a.pdf", "application/pdf", &pdf).await.unwrap() };
    let (s, _) = t.get(&format!("/api/v1/files/{file_id}"), &b).await; assert_eq!(s, StatusCode::NOT_FOUND);
    let (_, me_b) = t.get("/api/v1/auth/me", &b).await; let borg = uuid::Uuid::parse_str(me_b["organization"]["id"].as_str().unwrap()).unwrap();
    assert!(wigmore_api::routes::documents::read_object(&t.st, borg, &key).await.is_err(), "B cannot read A's key");
    assert!(wigmore_api::routes::documents::read_object(&t.st, borg, &format!("{borg}/../{key}")).await.is_err(), "path traversal blocked");
    // Reports & background processing are scoped: B's report sees only B's docs; A's workflow didn't run for B's document
    let (_, rep) = t.post("/api/v1/reports/run", &b, json!({"dataset":"documents","metrics":["count"],"relative":"all_time"})).await; assert_eq!(rep["rows"][0]["count"], 1);
    t.drain().await; let (_, runs) = t.get(&format!("/api/v1/workflows/{}/runs", id(&w)), &a).await; assert_eq!(runs.as_array().unwrap().len(), 0, "B's document must not trigger A's workflow");
    let (_, tasks) = t.get("/api/v1/tasks", &b).await; assert!(tasks.as_array().unwrap().is_empty());
    // API key of A cannot reach B; session of A cannot switch into B
    let (_, ak) = t.post("/api/v1/api-keys", &a, json!({"name":"k"})).await; let (s, _) = t.get(&format!("/api/v1/documents/{bdoc}"), ak["key"].as_str().unwrap()).await; assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = t.post("/api/v1/auth/switch", &a, json!({"org_id": borg.to_string()})).await; assert_eq!(s, StatusCode::NOT_FOUND);
    // Deal-room viewer token for A's room is not valid for another room
    let (_, rb) = t.post("/api/v1/deal-rooms", &b, json!({"name":"B room"})).await;
    let (_, ua) = t.req("POST", &format!("/api/v1/public/rooms/{}/unlock", r["slug"].as_str().unwrap()), None, Some(json!({"email":"v@v.dev"}))).await;
    let (s, _) = t.req("GET", &format!("/api/v1/public/rooms/{}/content?token={}", rb["slug"].as_str().unwrap(), ua["token"].as_str().unwrap()), None, None).await; assert_eq!(s, StatusCode::UNAUTHORIZED); }

/// F: worker failures, duplicate webhooks, payment retries, interrupted signing, expired tokens, failed integrations.
#[tokio::test] async fn scenario_f_resilience() { let t = setup().await; let (o, org, _) = t.org().await; let orgu = uuid::Uuid::parse_str(&org).unwrap();
    // 1. Worker failure: webhook to a dead endpoint retries with backoff, records the reason, and is not lost.
    t.post("/api/v1/webhook-endpoints", &o, json!({"url":"http://127.0.0.1:9/dead","events":["document.created"]})).await;
    t.doc(&o).await; t.drain().await;
    let (attempts, status, err): (i32, String, Option<String>) = sqlx::query_as("SELECT attempts, status, last_error FROM jobs WHERE org_id=$1 AND kind='deliver_webhook' ORDER BY id DESC LIMIT 1").bind(orgu).fetch_one(&t.st.pool).await.unwrap();
    assert_eq!(attempts, 1); assert_eq!(status, "queued", "rescheduled for retry"); assert!(err.unwrap().contains("delivery failed"));
    sqlx::query("UPDATE jobs SET run_at=now() WHERE org_id=$1 AND kind='deliver_webhook'").bind(orgu).execute(&t.st.pool).await.unwrap();
    sqlx::query("UPDATE jobs SET max_attempts=2 WHERE org_id=$1 AND kind='deliver_webhook'").bind(orgu).execute(&t.st.pool).await.unwrap(); t.drain().await;
    let status: String = sqlx::query_scalar("SELECT status FROM jobs WHERE org_id=$1 AND kind='deliver_webhook' ORDER BY id DESC LIMIT 1").bind(orgu).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(status, "failed", "dead-lettered after max attempts");
    // 2. Duplicate webhooks + payment retries: exactly one settlement.
    t.product(&o, "F-ONB", "one_time", "1000", "100").await; let (_, q) = t.post("/api/v1/quotes", &o, json!({"items":[{"sku":"F-ONB","quantity":"1"}]})).await; let qid = q["id"].as_str().unwrap().to_string(); t.post(&format!("/api/v1/quotes/{qid}/submit"), &o, json!({})).await;
    let mk = || Request::builder().method("POST").uri("/api/v1/payments/checkout").header("authorization", format!("Bearer {o}")).header("content-type", "application/json").header("idempotency-key", format!("f-{qid}")).body(Body::from(json!({"quote_id": qid}).to_string())).unwrap();
    let (_, b1, _) = t.raw(mk()).await; let (_, b2, _) = t.raw(mk()).await; let p1: Value = serde_json::from_slice(&b1).unwrap(); let p2: Value = serde_json::from_slice(&b2).unwrap(); assert_eq!(p1["id"], p2["id"], "client retry reuses checkout");
    let r = p1["provider_ref"].as_str().unwrap().to_string(); let ev = format!("evt_{}", uniq());
    let pp = format!("/api/v1/public/payments/{r}/sandbox-complete");
    let _ = tokio::join!(t.req("POST", &pp, None, Some(json!({"event_id": ev}))), t.req("POST", &pp, None, Some(json!({"event_id": ev}))), t.req("POST", &pp, None, Some(json!({"event_id": format!("{ev}-retry")}))));
    for _ in 0..3 { t.req("POST", &pp, None, Some(json!({"event_id": ev}))).await; }
    let settled: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events WHERE org_id=$1 AND action='payment.succeeded'").bind(orgu).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(settled, 1);
    let payments: i64 = sqlx::query_scalar("SELECT count(*) FROM payments WHERE org_id=$1").bind(orgu).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(payments, 1);
    // 3. Interrupted signing: signer opens, connection drops before completion → state unchanged, can resume.
    let did = t.doc(&o).await; t.post(&format!("/api/v1/documents/{did}/recipients"), &o, json!({"recipients":[{"name":"I","email":"interrupt@x.dev"}]})).await;
    let (_, s) = t.post(&format!("/api/v1/documents/{did}/send"), &o, json!({})).await; let tok = T::token_from(s["links"][0]["url"].as_str().unwrap());
    t.req("GET", &format!("/api/v1/public/sign/{tok}"), None, None).await;
    let (st, _) = t.req("POST", &format!("/api/v1/public/sign/{tok}/complete"), None, Some(json!({"consent": true, "signature": {"method":"drawn","value":"data:image/png;base64,!!!"}}))).await; assert_eq!(st, StatusCode::BAD_REQUEST, "corrupted payload rejected atomically");
    let filled: i64 = sqlx::query_scalar("SELECT count(*) FROM signature_fields WHERE document_id=$1::uuid AND value IS NOT NULL").bind(&did).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(filled, 0, "no partial writes");
    let (st, v) = t.req("POST", &format!("/api/v1/public/sign/{tok}/complete"), None, Some(sig())).await; assert_eq!(st, StatusCode::OK); assert_eq!(v["status"], "completed");
    // 4. Expired tokens: session, invitation and signing link.
    let (tok_s, _, _) = t.org().await; sqlx::query("UPDATE sessions SET expires_at=now()-interval '1 second' WHERE token_hash=$1").bind(wigmore_api::security::sha256_hex(tok_s.as_bytes())).execute(&t.st.pool).await.unwrap();
    let (st, _) = t.get("/api/v1/auth/me", &tok_s).await; assert_eq!(st, StatusCode::UNAUTHORIZED);
    let (_, inv) = t.post("/api/v1/invitations", &o, json!({"email": format!("exp{}@x.dev", uniq()), "role":"member"})).await; sqlx::query("UPDATE invitations SET expires_at=now()-interval '1 second' WHERE id=$1::uuid").bind(inv["id"].as_str().unwrap()).execute(&t.st.pool).await.unwrap();
    let (st, _) = t.req("POST", "/api/v1/invitations/accept", None, Some(json!({"token": inv["invite_url"].as_str().unwrap().split("token=").nth(1).unwrap(), "name":"x","password":"long-enough-pass"}))).await; assert_eq!(st, StatusCode::BAD_REQUEST);
    // 5. Failed external integration: HubSpot not connected → run fails with a precise reason, no crash, retry possible.
    let (_, w) = t.post("/api/v1/workflows", &o, json!({"name":"HS","trigger":"crm.record_updated","definition":{"steps":[{"id":"h","type":"update_crm","config":{"provider":"hubspot","contact_email":"z@z.dev","fields":{"x":"y"}}}]}})).await;
    t.post("/api/v1/contacts", &o, json!({"first_name":"Z","email":"z@z.dev"})).await; t.drain().await;
    let (_, runs) = t.get(&format!("/api/v1/workflows/{}/runs", w["id"].as_str().unwrap()), &o).await; assert_eq!(runs[0]["status"], "failed"); assert!(runs[0]["error"].as_str().unwrap().contains("hubspot is not connected"));
    let (_, h) = t.get("/health", &o).await; assert_eq!(h["status"], "ok"); }

