//! Quick Sign end to end through the API: the three library templates are installed, sent to
//! two parties and signed with every field type, the flattened PDF is downloaded and read back
//! with poppler; custom upload → parties → fields → CSV bulk send (links only) → copy link;
//! validation, permissions and tenant isolation; and repeated sends ("many times").
mod common;
use axum::{body::Body, http::{Request, StatusCode}};
use base64::Engine;
use common::*;
use serde_json::{json, Value};

fn multipart(name: &str, bytes: &[u8]) -> (String, Vec<u8>) {
    let b = "----qsboundary7MA4YWxkTrZu0gW";
    let mut body = format!("--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"{name}\"\r\nContent-Type: application/pdf\r\n\r\n").into_bytes();
    body.extend_from_slice(bytes);
    body.extend_from_slice(format!("\r\n--{b}\r\nContent-Disposition: form-data; name=\"name\"\r\n\r\nStudio agreement\r\n--{b}--\r\n").as_bytes());
    (format!("multipart/form-data; boundary={b}"), body)
}
async fn upload(t: &T, tok: &str, pdf: &[u8]) -> (StatusCode, Value) {
    let (ct, body) = multipart("agreement.pdf", pdf);
    let (s, b, _) = t.raw(Request::builder().method("POST").uri("/api/v1/sign-templates").header("authorization", format!("Bearer {tok}")).header("content-type", ct).body(Body::from(body)).unwrap()).await;
    (s, serde_json::from_slice(&b).unwrap_or(Value::Null))
}
fn png() -> String {
    let mut out = vec![];
    { let mut e = png::Encoder::new(&mut out, 4, 3); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight);
      e.write_header().unwrap().write_image_data(&[200u8; 4 * 3 * 4]).unwrap(); }
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(out))
}
fn tok(url: &str) -> String { url.rsplit('/').next().unwrap().split('?').next().unwrap().to_string() }
fn text_of(pdf: &[u8]) -> String {
    let p = std::env::temp_dir().join(format!("qs-{}.pdf", uniq())); std::fs::write(&p, pdf).unwrap();
    let out = std::process::Command::new("pdftotext").arg("-layout").arg(&p).arg("-").output().expect("pdftotext (poppler-utils)");
    String::from_utf8_lossy(&out.stdout).to_string()
}
/// Fills every field the signer owns with a valid value for its type.
fn fill(fields: &Value, who: &str) -> Value {
    let mut out = serde_json::Map::new();
    for f in fields.as_array().unwrap() {
        let id = f["id"].as_str().unwrap().to_string();
        let v = match f["kind"].as_str().unwrap() {
            "text" => json!(format!("{who} {}", f["label"].as_str().unwrap())),
            "number" => json!("650"), "phone" => json!("+353 1 234 5678"), "checkbox" => json!(true),
            "multiple" => json!([f["options"][0], f["options"][1]]), "image" | "stamp" => json!(png()),
            "file" => json!({"name": "insurance.pdf", "data": format!("data:application/pdf;base64,{}", base64::engine::general_purpose::STANDARD.encode(wigmore_api::pdffields::sample_pdf(&[(595.28, 841.89, 0)])))}),
            "dropdown" => f["options"][0].clone(),
            _ => continue,
        };
        out.insert(id, v);
    }
    Value::Object(out)
}
async fn sign(t: &T, link: &str, who: &str) -> Value {
    let (s, d) = t.req("GET", &format!("/api/v1/public/sign/{link}"), None, None).await; assert_eq!(s, StatusCode::OK, "{d}");
    let body = json!({"consent": true, "initials": "AB", "signature": {"method": "typed", "value": format!("{who} Signer")}, "fields": fill(&d["fields"], who)});
    let (s, v) = t.req("POST", &format!("/api/v1/public/sign/{link}/complete"), None, Some(body)).await; assert_eq!(s, StatusCode::OK, "{v}");
    v
}
async fn outbox_link(t: &T, email: &str) -> String {
    let body: String = sqlx::query_scalar("SELECT body FROM outbox_emails WHERE to_email=$1 AND body LIKE '%/sign/%' ORDER BY created_at DESC LIMIT 1").bind(email).fetch_one(&t.st.pool).await.unwrap();
    body.split("/sign/").nth(1).unwrap().split_whitespace().next().unwrap().trim_end_matches('.').to_string()
}

#[tokio::test]
async fn library_templates_send_sign_and_download() {
    let t = setup().await; let (o, _, _) = t.org().await;
    let (s, lib) = t.get("/api/v1/sign-templates/library", &o).await; assert_eq!(s, StatusCode::OK);
    let slugs: Vec<String> = lib["items"].as_array().unwrap().iter().map(|x| x["slug"].as_str().unwrap().to_string()).collect();
    assert_eq!(slugs, ["mutual-nda", "services-agreement", "media-release"]);
    for slug in &slugs {
        let (s, tpl) = t.post(&format!("/api/v1/sign-templates/library/{slug}"), &o, json!({})).await; assert_eq!(s, StatusCode::CREATED, "{tpl}");
        let id = tpl["id"].as_str().unwrap(); let roles: Vec<String> = serde_json::from_value(tpl["roles"].clone()).unwrap(); assert_eq!(roles.len(), 2);
        let (a, b) = (format!("a-{}@qs.dev", uniq()), format!("b-{}@qs.dev", uniq()));
        let (s, sent) = t.post(&format!("/api/v1/sign-templates/{id}/send"), &o, json!({"recipients": [{"role": roles[0], "email": a, "name": "Ann First"}, {"role": roles[1], "email": b, "name": "Bob Second"}], "preserve_order": true})).await;
        assert_eq!(s, StatusCode::CREATED, "{slug}: {sent}");
        let sub = &sent["submissions"][0]; assert_eq!(sub["delivery"], "email");
        let links = sub["links"].as_array().unwrap(); assert_eq!(links.len(), 1, "sequential: only the first party gets a link"); assert_eq!(links[0]["role"], json!(roles[0]));
        assert_eq!(tok(links[0]["url"].as_str().unwrap()), outbox_link(&t, &a).await, "first party was emailed the same link");
        let v = sign(&t, &tok(links[0]["url"].as_str().unwrap()), "Ann").await; assert_eq!(v["status"], "partially_signed", "{slug}");
        let v = sign(&t, &outbox_link(&t, &b).await, "Bob").await; assert_eq!(v["status"], "completed", "{slug}: {v}");
        let dl = v["download_token"].as_str().expect("signer gets a download link");
        let (s, pdf, h) = t.raw(Request::builder().uri(format!("/api/v1/public/completed/{dl}")).body(Body::empty()).unwrap()).await;
        assert_eq!(s, StatusCode::OK); assert_eq!(h["content-type"], "application/pdf");
        let text = text_of(&pdf);
        assert!(text.contains("Ann Signer") && text.contains("Bob Signer"), "{slug}: signatures flattened\n{text}");
        if slug == "services-agreement" { assert!(text.contains("650") && text.contains("Attached: insurance.pdf") && text.contains("+353 1 234 5678"), "{text}"); }
        if slug == "media-release" { assert!(text.contains("Website, Social media"), "multiple choice flattened\n{text}"); }
        if slug == "mutual-nda" { assert!(text.contains("Ann Company legal name"), "{text}"); }
        // emailed copy and on-screen download coexist; "send copy via email"
        let (s, m) = t.req("POST", &format!("/api/v1/public/completed/{dl}/email"), None, Some(json!({}))).await; assert_eq!(s, StatusCode::OK, "{m}"); assert_eq!(m["sent_to"], json!(b));
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM outbox_emails WHERE to_email=$1 AND subject LIKE 'Your signed copy%'").bind(&b).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(n, 1);
        let (_, subs) = t.get(&format!("/api/v1/sign-templates/{id}/submissions"), &o).await;
        assert_eq!(subs["items"][0]["status"], "completed"); assert_eq!(subs["items"][0]["recipients"][1]["role"], json!(roles[1]));
        let (_, tp) = t.get(&format!("/api/v1/sign-templates/{id}"), &o).await; assert_eq!((tp["submissions"].as_i64(), tp["completed"].as_i64()), (Some(1), Some(1)));
    }
    let (_, list) = t.get("/api/v1/sign-templates", &o).await; assert_eq!(list["items"].as_array().unwrap().len(), 3);
}

#[tokio::test]
async fn upload_parties_fields_bulk_csv_links_only_and_copy_link() {
    let t = setup().await; let (o, _, _) = t.org().await;
    let (s, tpl) = upload(&t, &o, &wigmore_api::pdffields::sample_pdf(&[(595.28, 841.89, 0), (595.28, 841.89, 0)])).await; assert_eq!(s, StatusCode::CREATED, "{tpl}");
    let id = tpl["id"].as_str().unwrap().to_string(); assert_eq!(tpl["name"], "Studio agreement"); assert_eq!(tpl["roles"], json!(["First party"]));
    // rename the party, add a second, place fields (two pages)
    let fields = json!([
        {"role": "Client", "kind": "text", "label": "Full name", "page": 1, "x": 0.1, "y": 0.70, "w": 0.3, "h": 0.03},
        {"role": "Client", "kind": "signature", "label": "Signature", "page": 1, "x": 0.1, "y": 0.75, "w": 0.3, "h": 0.06},
        {"role": "Studio", "kind": "signature", "label": "Signature", "page": 2, "x": 0.55, "y": 0.75, "w": 0.3, "h": 0.06},
        {"role": "Studio", "kind": "multiple", "label": "Scope", "options": ["Design", "Build"], "page": 2, "x": 0.55, "y": 0.6, "w": 0.3, "h": 0.03}]);
    let (s, v) = t.put(&format!("/api/v1/sign-templates/{id}"), &o, json!({"roles": ["Client", "Studio"], "fields": fields})).await; assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["fields"].as_array().unwrap().len(), 4);
    let (s, e) = t.put(&format!("/api/v1/sign-templates/{id}"), &o, json!({"roles": ["Client"], "fields": fields})).await; assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
    // bulk CSV, links only (no email): three submissions
    let tag = uniq();
    let csv = format!("Client email,Client name,Studio email\nc1-{tag}@qs.dev,Cara One,s-{tag}@qs.dev\nc2-{tag}@qs.dev,\"Cole, Two\",s-{tag}@qs.dev\nc3-{tag}@qs.dev,,s-{tag}@qs.dev\n");
    let (s, r) = t.post(&format!("/api/v1/sign-templates/{id}/bulk-send"), &o, json!({"csv": csv, "send_email": false, "preserve_order": false})).await; assert_eq!(s, StatusCode::CREATED, "{r}");
    assert_eq!(r["count"], 3);
    for sub in r["submissions"].as_array().unwrap() { assert_eq!(sub["delivery"], "none"); assert_eq!(sub["links"].as_array().unwrap().len(), 2, "parallel: both parties get links"); }
    let mailed: i64 = sqlx::query_scalar("SELECT count(*) FROM outbox_emails WHERE to_email LIKE $1").bind(format!("%{tag}@qs.dev")).fetch_one(&t.st.pool).await.unwrap();
    assert_eq!(mailed, 0, "Send email unticked: nothing emailed");
    let (_, subs) = t.get(&format!("/api/v1/sign-templates/{id}/submissions"), &o).await; assert_eq!(subs["items"].as_array().unwrap().len(), 3);
    let names: Vec<&str> = subs["items"].as_array().unwrap().iter().map(|d| d["recipients"][0]["name"].as_str().unwrap()).collect();
    assert!(names.contains(&"Cole, Two") && names.contains(&format!("c3-{tag}").as_str()), "{names:?}");
    let (s, csvout, _) = t.raw(Request::builder().uri(format!("/api/v1/sign-templates/{id}/submissions.csv")).header("authorization", format!("Bearer {o}")).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::OK); assert_eq!(String::from_utf8(csvout).unwrap().lines().count(), 7, "header + 3 submissions × 2 parties");
    // copy link: a new link works, the old one stops
    let first = &r["submissions"][0]; let doc = first["document_id"].as_str().unwrap(); let old = tok(first["links"][0]["url"].as_str().unwrap());
    let (_, d) = t.get(&format!("/api/v1/documents/{doc}"), &o).await; let rid = d["recipients"][0]["id"].as_str().unwrap().to_string();
    let (s, c) = t.post(&format!("/api/v1/documents/{doc}/recipients/{rid}/link"), &o, json!({})).await; assert_eq!(s, StatusCode::OK, "{c}");
    let (s, _) = t.req("GET", &format!("/api/v1/public/sign/{old}"), None, None).await; assert_eq!(s, StatusCode::UNAUTHORIZED, "old link revoked");
    let fresh = tok(c["url"].as_str().unwrap()); sign(&t, &fresh, "Cara").await;
    let (s, _) = t.post(&format!("/api/v1/documents/{doc}/recipients/{rid}/link"), &o, json!({})).await; assert_eq!(s, StatusCode::CONFLICT, "signed: no new link");
    let viewer = t.member(&o, "viewer").await;
    let rid2 = d["recipients"][1]["id"].as_str().unwrap();
    let (s, _) = t.post(&format!("/api/v1/documents/{doc}/recipients/{rid2}/link"), &viewer, json!({})).await; assert_eq!(s, StatusCode::FORBIDDEN);
    // clone + archive + restore
    let (s, cl) = t.post(&format!("/api/v1/sign-templates/{id}/clone"), &o, json!({})).await; assert_eq!(s, StatusCode::CREATED); assert_eq!(cl["fields"].as_array().unwrap().len(), 4); assert_eq!(cl["submissions"], 0);
    let cid = cl["id"].as_str().unwrap();
    let (s, _) = t.delete(&format!("/api/v1/sign-templates/{cid}"), &o).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.post(&format!("/api/v1/sign-templates/{cid}/send"), &o, json!({"recipients": [{"role": "Client", "email": "x@qs.dev"}, {"role": "Studio", "email": "y@qs.dev"}]})).await; assert_eq!(s, StatusCode::CONFLICT);
    let (_, arch) = t.get("/api/v1/sign-templates?archived=1", &o).await; assert!(arch["items"].as_array().unwrap().iter().any(|x| x["id"] == json!(cid)));
    let (s, _) = t.delete(&format!("/api/v1/sign-templates/{cid}?restore=1"), &o).await; assert_eq!(s, StatusCode::OK);
}

#[tokio::test]
async fn validation_permissions_and_isolation() {
    let t = setup().await; let (o, _, _) = t.org().await; let (other, _, _) = t.org().await;
    let (_, tpl) = upload(&t, &o, &wigmore_api::pdffields::sample_pdf(&[(595.28, 841.89, 0)])).await; let id = tpl["id"].as_str().unwrap();
    let (s, e) = t.post(&format!("/api/v1/sign-templates/{id}/send"), &o, json!({"recipients": [{"role": "First party", "email": "a@qs.dev"}]})).await;
    assert_eq!(s, StatusCode::BAD_REQUEST); assert!(e.to_string().contains("place a signature field"), "{e}");
    for bad in [json!({"roles": []}), json!({"roles": ["A", "a"]}), json!({"fields": [{"role": "Ghost", "kind": "text", "page": 1, "x": 0.1, "y": 0.1, "w": 0.2, "h": 0.03}]}),
                json!({"fields": [{"role": "First party", "kind": "script", "page": 1, "x": 0.1, "y": 0.1, "w": 0.2, "h": 0.03}]}),
                json!({"fields": [{"role": "First party", "kind": "text", "page": 2, "x": 0.1, "y": 0.1, "w": 0.2, "h": 0.03}]})] {
        let (s, e) = t.put(&format!("/api/v1/sign-templates/{id}"), &o, bad.clone()).await; assert_eq!(s, StatusCode::BAD_REQUEST, "{bad} → {e}");
    }
    t.put(&format!("/api/v1/sign-templates/{id}"), &o, json!({"fields": [{"role": "First party", "kind": "signature", "page": 1, "x": 0.1, "y": 0.8, "w": 0.3, "h": 0.06},
        {"role": "First party", "kind": "number", "label": "Amount", "page": 1, "x": 0.1, "y": 0.7, "w": 0.2, "h": 0.03}]})).await;
    let (s, e) = t.post(&format!("/api/v1/sign-templates/{id}/send"), &o, json!({"recipients": [{"role": "First party", "email": "not-an-email"}]})).await; assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
    let (s, e) = t.post(&format!("/api/v1/sign-templates/{id}/send"), &o, json!({"via": "sms", "recipients": [{"role": "First party", "email": "a@qs.dev", "phone": "+353861234567"}]})).await;
    if !wigmore_api::sms::available() { assert_eq!(s, StatusCode::BAD_REQUEST); assert!(e.to_string().contains("SMS"), "{e}"); }
    let (s, e) = t.post(&format!("/api/v1/sign-templates/{id}/bulk-send"), &o, json!({"csv": "Signer\nx@qs.dev\n"})).await; assert_eq!(s, StatusCode::BAD_REQUEST, "{e}");
    let viewer = t.member(&o, "viewer").await;
    let (s, _) = t.post(&format!("/api/v1/sign-templates/{id}/send"), &viewer, json!({"recipients": [{"role": "First party", "email": "a@qs.dev"}]})).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, _) = t.put(&format!("/api/v1/sign-templates/{id}"), &viewer, json!({"name": "x"})).await; assert_eq!(s, StatusCode::FORBIDDEN);
    for path in [format!("/api/v1/sign-templates/{id}"), format!("/api/v1/sign-templates/{id}/submissions")] { let (s, _) = t.get(&path, &other).await; assert_eq!(s, StatusCode::NOT_FOUND, "{path}"); }
    let (s, _, _) = t.raw(Request::builder().uri(format!("/api/v1/sign-templates/{id}/source.pdf")).header("authorization", format!("Bearer {other}")).body(Body::empty()).unwrap()).await; assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = t.post(&format!("/api/v1/sign-templates/{id}/send"), &other, json!({"recipients": [{"role": "First party", "email": "a@qs.dev"}]})).await; assert_eq!(s, StatusCode::NOT_FOUND);
    let (_, list) = t.get("/api/v1/sign-templates", &other).await; assert_eq!(list["items"], json!([]));
    // a signer's typed values are checked server-side
    let (_, r) = t.post(&format!("/api/v1/sign-templates/{id}/send"), &o, json!({"recipients": [{"role": "First party", "email": "n@qs.dev"}], "send_email": false})).await;
    let link = tok(r["submissions"][0]["links"][0]["url"].as_str().unwrap());
    let (_, d) = t.req("GET", &format!("/api/v1/public/sign/{link}"), None, None).await;
    let num = d["fields"].as_array().unwrap().iter().find(|f| f["kind"] == "number").unwrap()["id"].as_str().unwrap().to_string();
    let (s, e) = t.req("POST", &format!("/api/v1/public/sign/{link}/complete"), None, Some(json!({"consent": true, "signature": {"method": "typed", "value": "Nia N"}, "fields": {num.clone(): "twelve"}}))).await;
    assert_eq!(s, StatusCode::BAD_REQUEST); assert!(e.to_string().contains("must be a number"), "{e}");
    let (s, _) = t.req("POST", &format!("/api/v1/public/sign/{link}/complete"), None, Some(json!({"consent": true, "signature": {"method": "typed", "value": "Nia N"}, "fields": {num: "1,250.50"}}))).await;
    assert_eq!(s, StatusCode::OK);
}

#[tokio::test]
async fn one_template_many_sends() {
    let t = setup().await; let (o, _, _) = t.org().await;
    let (_, tpl) = t.post("/api/v1/sign-templates/library/mutual-nda", &o, json!({})).await; let id = tpl["id"].as_str().unwrap();
    let tag = uniq();
    let subs: Vec<Value> = (0..5).map(|i| json!({"recipients": [{"role": "Company", "email": format!("co{i}-{tag}@qs.dev")}, {"role": "Counterparty", "email": format!("cp{i}-{tag}@qs.dev")}]})).collect();
    let (s, r) = t.post(&format!("/api/v1/sign-templates/{id}/send"), &o, json!({"submissions": subs, "preserve_order": false, "send_email": false})).await; assert_eq!(s, StatusCode::CREATED, "{r}");
    assert_eq!(r["count"], 5);
    for sub in r["submissions"].as_array().unwrap() {
        let mut last = json!(null);
        for l in sub["links"].as_array().unwrap() { last = sign(&t, &tok(l["url"].as_str().unwrap()), "Rep").await; }
        assert_eq!(last["status"], "completed", "{last}");
    }
    let (_, tp) = t.get(&format!("/api/v1/sign-templates/{id}"), &o).await; assert_eq!((tp["submissions"].as_i64(), tp["completed"].as_i64()), (Some(5), Some(5)));
    let (_, a) = t.get("/api/v1/signing/capabilities", &o).await; assert_eq!(a["bulk_send"], true);
}
