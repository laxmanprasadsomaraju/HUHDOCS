//! Email campaigns end to end through the API. Covers:
//! - brand kits: validation, default kit kept in sync with the organisation, logo upload served publicly
//! - every library design and theme previews
//! - audience by tags with consent and suppression
//! - documents as links and as attachments
//! - test sends, sending now and scheduling (with the scheduler picking it up), cancelling
//! - open and click tracking (signed links only), RFC 8058 one-click unsubscribe
//! - reports and CSV export, permissions, tenant isolation
//! - transactional emails carrying the brand kit
mod common;
use axum::{body::Body, http::{Request, StatusCode}};
use common::*;
use serde_json::{json, Value};

async fn contact(t: &T, tok: &str, email: &str, tags: &[&str], consent: bool) -> String {
    let (s, v) = t.post("/api/v1/contacts", tok, json!({"first_name": email.split('@').next().unwrap(), "last_name": "Test", "email": email, "tags": tags, "marketing_consent": consent})).await;
    assert_eq!(s, StatusCode::CREATED, "{v}"); v["id"].as_str().unwrap().to_string()
}
async fn ready_kit(t: &T, tok: &str) -> Value {
    let (s, kits) = t.get("/api/v1/brand-kits", tok).await; assert_eq!(s, StatusCode::OK);
    let id = kits[0]["id"].as_str().unwrap().to_string();
    let (s, k) = t.put(&format!("/api/v1/brand-kits/{id}"), tok, json!({"primary_color": "#0F4C81", "accent_color": "#F2A900", "company_address": "1 Harbour Road\nLimerick V94 X0X0, Ireland", "footer_text": "Thanks for reading.", "email_theme": "modern", "social": {"linkedin": "https://linkedin.com/company/acme"}})).await;
    assert_eq!(s, StatusCode::OK, "{k}"); k
}
async fn outbox(t: &T, campaign: &str) -> Vec<(String, String, String, Value, Value)> {
    sqlx::query_as("SELECT o.to_email, o.subject, o.html, o.headers, o.attachments FROM outbox_emails o JOIN email_campaign_recipients r ON r.id=o.campaign_recipient_id WHERE r.campaign_id=$1::uuid ORDER BY o.to_email")
        .bind(campaign).fetch_all(&t.st.pool).await.unwrap()
}
/// Drains jobs until the campaign leaves "sending" (other tests share the job queue).
async fn settle(t: &T, tok: &str, id: &str) -> Value {
    for _ in 0..100 { t.drain().await; let (_, c) = t.get(&format!("/api/v1/email-campaigns/{id}"), tok).await;
        if c["status"] != "sending" && c["stats"]["queued"] == 0 { return c; } tokio::time::sleep(std::time::Duration::from_millis(100)).await; }
    panic!("campaign {id} did not finish sending");
}
fn find_token(html: &str) -> String { html.split("/public/unsubscribe/").nth(1).unwrap().split('"').next().unwrap().to_string() }

#[tokio::test]
async fn brand_kit_validation_default_sync_and_logo() {
    let t = setup().await; let (tok, org, _) = t.org().await;
    let (s, kits) = t.get("/api/v1/brand-kits", &tok).await; assert_eq!(s, StatusCode::OK);
    assert_eq!(kits.as_array().unwrap().len(), 1); assert_eq!(kits[0]["is_default"], true);
    let id = kits[0]["id"].as_str().unwrap();
    for bad in [json!({"primary_color": "red;}"}), json!({"logo_url": "http://insecure.example/logo.png"}), json!({"font_family": "x;}</style>"}), json!({"email_theme": "nope"}), json!({"social": {"x": "javascript:alert(1)"}})] {
        let (s, _) = t.put(&format!("/api/v1/brand-kits/{id}"), &tok, bad.clone()).await; assert_eq!(s, StatusCode::BAD_REQUEST, "{bad}");
    }
    ready_kit(&t, &tok).await;
    let brand: String = sqlx::query_scalar("SELECT brand_color FROM organizations WHERE id=$1::uuid").bind(&org).fetch_one(&t.st.pool).await.unwrap();
    assert_eq!(brand, "#0f4c81", "default kit colour flows to the organisation (signing pages, PDFs)");
    // second kit, switch default, cannot delete the default
    let (s, k2) = t.post("/api/v1/brand-kits", &tok, json!({"name": "Sub-brand", "primary_color": "#7A1F5C"})).await; assert_eq!(s, StatusCode::CREATED, "{k2}");
    let k2id = k2["id"].as_str().unwrap();
    let (s, _) = t.post(&format!("/api/v1/brand-kits/{k2id}/default"), &tok, json!({})).await; assert_eq!(s, StatusCode::OK);
    let brand: String = sqlx::query_scalar("SELECT brand_color FROM organizations WHERE id=$1::uuid").bind(&org).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(brand, "#7a1f5c");
    let (s, _) = t.delete(&format!("/api/v1/brand-kits/{k2id}"), &tok).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.post(&format!("/api/v1/brand-kits/{id}/default"), &tok, json!({})).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.delete(&format!("/api/v1/brand-kits/{k2id}"), &tok).await; assert_eq!(s, StatusCode::NO_CONTENT);
    // logo upload: PNG accepted and served publicly; SVG/text refused
    let mut png = vec![]; { let mut e = png::Encoder::new(&mut png, 8, 4); e.set_color(png::ColorType::Rgba); e.set_depth(png::BitDepth::Eight); e.write_header().unwrap().write_image_data(&[90u8; 8 * 4 * 4]).unwrap(); }
    let up = |bytes: Vec<u8>| { let b = "----logoBoundary"; let mut body = format!("--{b}\r\nContent-Disposition: form-data; name=\"file\"; filename=\"logo.png\"\r\nContent-Type: image/png\r\n\r\n").into_bytes(); body.extend(bytes); body.extend(format!("\r\n--{b}--\r\n").as_bytes());
        Request::builder().method("POST").uri(format!("/api/v1/brand-kits/{id}/logo")).header("authorization", format!("Bearer {tok}")).header("content-type", format!("multipart/form-data; boundary={b}")).body(Body::from(body)).unwrap() };
    let (s, b, _) = t.raw(up(png.clone())).await; assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let k: Value = serde_json::from_slice(&b).unwrap(); let url = k["logo_url"].as_str().unwrap();
    assert!(url.contains(&format!("/api/v1/public/brand-logo/{id}")));
    let (s, bytes, h) = t.raw(Request::builder().uri(format!("/api/v1/public/brand-logo/{id}")).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::OK); assert_eq!(bytes, png); assert_eq!(h["content-type"], "image/png");
    let (s, _, _) = t.raw(up(b"<svg xmlns='http://www.w3.org/2000/svg'/>".to_vec())).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    // viewers cannot change branding
    let viewer = t.member(&tok, "viewer").await;
    let (s, _) = t.put(&format!("/api/v1/brand-kits/{id}"), &viewer, json!({"primary_color": "#000000"})).await; assert_eq!(s, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn library_designs_preview_in_every_theme() {
    let t = setup().await; let (tok, _, _) = t.org().await; ready_kit(&t, &tok).await;
    let (s, lib) = t.get("/api/v1/email-templates/library", &tok).await; assert_eq!(s, StatusCode::OK); assert_eq!(lib.as_array().unwrap().len(), 6);
    let (_, th) = t.get("/api/v1/email-themes", &tok).await; assert_eq!(th["themes"].as_array().unwrap().len(), 6);
    for d in lib.as_array().unwrap() { for theme in th["themes"].as_array().unwrap() {
        let (s, p) = t.post("/api/v1/email-campaigns/preview", &tok, json!({"design": d["design"], "theme": theme["id"], "subject": d["subject"], "preheader": d["preheader"]})).await;
        assert_eq!(s, StatusCode::OK, "{p}"); let h = p["html"].as_str().unwrap();
        assert!(h.contains("#0f4c81") && h.contains("1 Harbour Road") && h.contains("Unsubscribe"), "{} / {}", d["slug"], theme["id"]);
        assert!(!h.contains("{{"), "merge tags resolved: {}", d["slug"]);
    } }
    let (s, _) = t.post("/api/v1/email-campaigns/preview", &tok, json!({"design": {"blocks": [{"type": "script", "props": {}}]}})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    // save as template and start a campaign from it
    let (s, tpl) = t.post("/api/v1/email-templates", &tok, json!({"name": "Our newsletter", "subject": "News", "theme": "newsletter", "design": lib[0]["design"]})).await; assert_eq!(s, StatusCode::CREATED);
    let (s, c) = t.post("/api/v1/email-campaigns", &tok, json!({"template_id": tpl["id"], "name": "From template"})).await; assert_eq!(s, StatusCode::CREATED, "{c}");
    assert_eq!(c["theme"], "newsletter"); assert_eq!(c["subject"], "News");
}

#[tokio::test]
async fn audience_send_track_unsubscribe_and_report() {
    let t = setup().await; let (tok, org, _) = t.org().await; ready_kit(&t, &tok).await;
    let u = uniq();
    let a = contact(&t, &tok, &format!("ana-{u}@client.example"), &["customer", "ireland"], true).await;
    contact(&t, &tok, &format!("ben-{u}@client.example"), &["Customer"], true).await;
    contact(&t, &tok, &format!("cat-{u}@client.example"), &["customer"], false).await;   // no consent → skipped
    contact(&t, &tok, &format!("dan-{u}@client.example"), &["prospect"], true).await;    // other tag → not matched
    let sup = format!("eve-{u}@client.example"); contact(&t, &tok, &sup, &["customer"], true).await;
    let (s, _) = t.post("/api/v1/email-suppressions", &tok, json!({"email": sup})).await; assert_eq!(s, StatusCode::CREATED);
    let (_, tags) = t.get("/api/v1/email-tags", &tok).await; assert!(tags.as_array().unwrap().iter().any(|x| x["tag"] == "customer" && x["contacts"] == 4));
    let (s, p) = t.post("/api/v1/email-campaigns/audience/preview", &tok, json!({"audience": {"tags": ["customer"]}})).await; assert_eq!(s, StatusCode::OK);
    assert_eq!(p["matched"], 4); assert_eq!(p["eligible"], 2); assert_eq!(p["skipped"]["no_marketing_consent"], 1); assert_eq!(p["skipped"]["unsubscribed"], 1);
    let (_, p) = t.post("/api/v1/email-campaigns/audience/preview", &tok, json!({"audience": {"tags": ["customer", "ireland"], "match": "all"}})).await; assert_eq!(p["eligible"], 1);

    // campaign from the proposal follow-up design with a real document, attached as PDF too
    let doc = t.doc(&tok).await;
    let (s, c) = t.post("/api/v1/email-campaigns", &tok, json!({"library_slug": "proposal-follow-up", "document_ids": [doc], "tags": ["Q1", "proposals"]})).await; assert_eq!(s, StatusCode::CREATED, "{c}");
    let id = c["id"].as_str().unwrap().to_string();
    assert_eq!(c["design"]["blocks"][2]["props"]["document_id"], json!(doc));
    let (s, _) = t.post(&format!("/api/v1/email-campaigns/{id}/send"), &tok, json!({})).await; assert_eq!(s, StatusCode::BAD_REQUEST, "empty audience refused");
    let (s, c) = t.put(&format!("/api/v1/email-campaigns/{id}"), &tok, json!({"audience": {"tags": ["customer"]}, "attach_documents": true, "reply_to": "sales@client-co.example", "from_name": "Acme Sales",
        "design": {"blocks": [{"id": "h", "type": "heading", "props": {"text": "Hi {{first_name}}"}}, {"id": "t", "type": "text", "props": {"content": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Read our ", "marks": []}, {"type": "text", "text": "pricing", "marks": [{"type": "link", "attrs": {"href": "https://acme.example/pricing"}}]}]}]}}},
            {"id": "d", "type": "document", "props": {"document_id": doc, "label": "Open the proposal"}}, {"id": "b", "type": "button", "props": {"label": "Book a call", "url": "https://acme.example/call"}}]}})).await;
    assert_eq!(s, StatusCode::OK, "{c}");
    // test send goes to the tester only, never with tracking
    let (s, v) = t.post(&format!("/api/v1/email-campaigns/{id}/test"), &tok, json!({"emails": ["qa@acme.example"]})).await; assert_eq!(s, StatusCode::OK, "{v}");
    let test_html: String = sqlx::query_scalar("SELECT html FROM outbox_emails WHERE to_email='qa@acme.example' AND subject LIKE '[Test]%' ORDER BY created_at DESC LIMIT 1").fetch_one(&t.st.pool).await.unwrap();
    assert!(!test_html.contains("/public/t/o/"));
    // send now
    let (s, c) = t.post(&format!("/api/v1/email-campaigns/{id}/send"), &tok, json!({})).await; assert_eq!(s, StatusCode::OK, "{c}");
    assert_eq!(c["status"], "sending");
    let (s, _) = t.put(&format!("/api/v1/email-campaigns/{id}"), &tok, json!({"subject": "changed"})).await; assert_eq!(s, StatusCode::CONFLICT);
    let c = settle(&t, &tok, &id).await;
    assert_eq!(c["status"], "sent"); assert_eq!(c["stats"]["sent"], 2); assert_eq!(c["stats"]["skipped"], 2);
    let mails = outbox(&t, &id).await; assert_eq!(mails.len(), 2);
    let (to, subject, html, headers, atts) = &mails[0];
    assert!(to.starts_with("ana-")); assert!(subject.starts_with("Your proposal from Org "), "{subject}");
    assert!(html.contains("Hi ana") && html.contains("#0f4c81") && html.contains("Limerick"), "personalised and branded");
    assert!(html.contains("/public/t/o/") && html.contains("/public/t/c/") && html.contains("/public/campaign-doc/"));
    assert!(!html.contains("href=\"https://acme.example/pricing\""), "outbound links are tracked");
    assert!(headers.as_array().unwrap().iter().any(|h| h["name"] == "List-Unsubscribe-Post" && h["value"] == "List-Unsubscribe=One-Click"));
    assert_eq!(atts.as_array().unwrap().len(), 1); assert_eq!(atts[0]["content_type"], "application/pdf");
    let (from_name, reply_to): (Option<String>, Option<String>) = sqlx::query_as("SELECT from_name, reply_to FROM outbox_emails WHERE to_email=$1 AND kind='campaign'").bind(to).fetch_one(&t.st.pool).await.unwrap();
    assert_eq!(from_name.as_deref(), Some("Acme Sales")); assert_eq!(reply_to.as_deref(), Some("sales@client-co.example"));

    // open pixel, click (signed) and tampered click
    let token = find_token(html);
    let (s, gif, h) = t.raw(Request::builder().uri(format!("/api/v1/public/t/o/{token}.gif")).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::OK); assert_eq!(h["content-type"], "image/gif"); assert!(gif.starts_with(b"GIF89a"));
    let click = html.split("/api/v1/public/t/c/").nth(1).unwrap().split('"').next().unwrap().replace("&amp;", "&");
    let (s, _, h) = t.raw(Request::builder().uri(format!("/api/v1/public/t/c/{click}")).body(Body::empty()).unwrap()).await;
    assert!(s.is_redirection()); assert_eq!(h["location"], "https://acme.example/pricing");
    let evil = click.replace("pricing", "evil");
    let (s, _, _) = t.raw(Request::builder().uri(format!("/api/v1/public/t/c/{evil}")).body(Body::empty()).unwrap()).await; assert_eq!(s, StatusCode::BAD_REQUEST, "no open redirect");
    // the document link opens the PDF; another document id does not
    let dl = html.split("/api/v1/public/campaign-doc/").nth(1).unwrap().split('"').next().unwrap();
    let (s, pdf, _) = t.raw(Request::builder().uri(format!("/api/v1/public/campaign-doc/{dl}")).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::OK); assert!(pdf.starts_with(b"%PDF-"));
    let other = t.doc(&tok).await;
    let (s, _, _) = t.raw(Request::builder().uri(format!("/api/v1/public/campaign-doc/{token}/{other}")).body(Body::empty()).unwrap()).await; assert_eq!(s, StatusCode::NOT_FOUND);

    // unsubscribe: GET only shows the form; RFC 8058 POST unsubscribes, suppresses and clears consent
    let (s, page, _) = t.raw(Request::builder().uri(format!("/api/v1/public/unsubscribe/{token}")).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::OK); assert!(String::from_utf8_lossy(&page).contains("<form method=\"post\""));
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM email_suppressions WHERE org_id=$1::uuid AND email=$2").bind(&org).bind(to).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(n, 0);
    let (s, _, _) = t.raw(Request::builder().method("POST").uri(format!("/api/v1/public/unsubscribe/{token}")).header("content-type", "application/x-www-form-urlencoded").body(Body::from("List-Unsubscribe=One-Click")).unwrap()).await;
    assert_eq!(s, StatusCode::OK);
    let consent: bool = sqlx::query_scalar("SELECT marketing_consent FROM contacts WHERE id=$1::uuid").bind(&a).fetch_one(&t.st.pool).await.unwrap(); assert!(!consent);
    let (s, _) = t.delete(&format!("/api/v1/email-suppressions/{to}"), &tok).await; assert_eq!(s, StatusCode::BAD_REQUEST, "an unsubscribe cannot be lifted by the sender");

    // report + CSV
    let (s, r) = t.get(&format!("/api/v1/email-campaigns/{id}/report"), &tok).await; assert_eq!(s, StatusCode::OK, "{r}");
    assert_eq!(r["campaign"]["stats"]["opened"], 1); assert_eq!(r["campaign"]["stats"]["clicked"], 1); assert_eq!(r["campaign"]["stats"]["unsubscribed"], 1);
    assert_eq!(r["open_rate"], 50.0); assert!(r["top_links"].as_array().unwrap().iter().any(|l| l["url"] == "https://acme.example/pricing"));
    let (s, b, _) = t.raw(Request::builder().uri(format!("/api/v1/email-campaigns/{id}/recipients.csv")).header("authorization", format!("Bearer {tok}")).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::OK); let csv = String::from_utf8(b).unwrap(); assert_eq!(csv.lines().count(), 5); assert!(csv.contains("no_marketing_consent"));
    let (_, list) = t.get("/api/v1/email-campaigns?tag=proposals", &tok).await; assert_eq!(list["items"].as_array().unwrap().len(), 1);
    let (_, used) = t.get(&format!("/api/v1/documents/{doc}/campaigns"), &tok).await; assert_eq!(used.as_array().unwrap().len(), 1);

    // a second campaign skips the person who unsubscribed
    let (_, c2) = t.post(&format!("/api/v1/email-campaigns/{id}/duplicate"), &tok, json!({})).await; let id2 = c2["id"].as_str().unwrap();
    let (_, p) = t.post("/api/v1/email-campaigns/audience/preview", &tok, json!({"audience": c2["audience"]})).await; assert_eq!(p["eligible"], 1);

    // tenant isolation
    let (other_tok, _, _) = t.org().await;
    for path in [format!("/api/v1/email-campaigns/{id}"), format!("/api/v1/email-campaigns/{id}/report"), format!("/api/v1/email-campaigns/{id2}")] { let (s, _) = t.get(&path, &other_tok).await; assert_eq!(s, StatusCode::NOT_FOUND, "{path}"); }
    let (s, _) = t.post(&format!("/api/v1/email-campaigns/{id2}/send"), &other_tok, json!({})).await; assert_eq!(s, StatusCode::NOT_FOUND);
    // a viewer cannot send
    let viewer = t.member(&tok, "viewer").await;
    let (s, _) = t.post(&format!("/api/v1/email-campaigns/{id2}/send"), &viewer, json!({})).await; assert_eq!(s, StatusCode::FORBIDDEN);
}

#[tokio::test]
async fn scheduling_cancel_and_consent_rules() {
    let t = setup().await; let (tok, _, _) = t.org().await;
    let u = uniq();
    contact(&t, &tok, &format!("opt-{u}@client.example"), &["vip"], true).await;
    contact(&t, &tok, &format!("noopt-{u}@client.example"), &["vip"], false).await;
    let (_, c) = t.post("/api/v1/email-campaigns", &tok, json!({"library_slug": "announcement"})).await; let id = c["id"].as_str().unwrap().to_string();
    t.put(&format!("/api/v1/email-campaigns/{id}"), &tok, json!({"audience": {"tags": ["vip"]}})).await;
    let soon = (chrono::Utc::now() + chrono::Duration::hours(2)).to_rfc3339();
    // no postal address in the brand kit yet → refused
    let (s, v) = t.post(&format!("/api/v1/email-campaigns/{id}/schedule"), &tok, json!({"send_at": soon})).await; assert_eq!(s, StatusCode::BAD_REQUEST); assert!(v.to_string().contains("postal address"));
    ready_kit(&t, &tok).await;
    let (s, _) = t.post(&format!("/api/v1/email-campaigns/{id}/schedule"), &tok, json!({"send_at": "2020-01-01T00:00:00Z"})).await; assert_eq!(s, StatusCode::BAD_REQUEST, "past time");
    let (s, c) = t.post(&format!("/api/v1/email-campaigns/{id}/schedule"), &tok, json!({"send_at": soon, "timezone": "Europe/Dublin"})).await; assert_eq!(s, StatusCode::OK, "{c}");
    assert_eq!(c["status"], "scheduled"); assert_eq!(c["schedule_tz"], "Europe/Dublin");
    wigmore_api::worker::scheduled(&t.st).await.unwrap(); t.drain().await;
    let (_, c) = t.get(&format!("/api/v1/email-campaigns/{id}"), &tok).await; assert_eq!(c["status"], "scheduled", "not before its time");
    // cancel → draft, edit, reschedule, then the time arrives
    let (s, c) = t.post(&format!("/api/v1/email-campaigns/{id}/cancel"), &tok, json!({})).await; assert_eq!(s, StatusCode::OK); assert_eq!(c["status"], "draft");
    let (s, _) = t.put(&format!("/api/v1/email-campaigns/{id}"), &tok, json!({"audience": {"tags": ["vip"], "consent": "all"}})).await; assert_eq!(s, StatusCode::OK);
    let (s, v) = t.post(&format!("/api/v1/email-campaigns/{id}/schedule"), &tok, json!({"send_at": soon})).await; assert_eq!(s, StatusCode::BAD_REQUEST, "{v}"); // lawful basis not confirmed
    t.put(&format!("/api/v1/email-campaigns/{id}"), &tok, json!({"audience": {"tags": ["vip"], "consent": "all", "lawful_basis_confirmed": true}})).await;
    let (s, _) = t.post(&format!("/api/v1/email-campaigns/{id}/schedule"), &tok, json!({"send_at": soon})).await; assert_eq!(s, StatusCode::OK);
    sqlx::query("UPDATE email_campaigns SET scheduled_at=now() - interval '1 minute' WHERE id=$1::uuid").bind(&id).execute(&t.st.pool).await.unwrap();
    wigmore_api::worker::scheduled(&t.st).await.unwrap();
    let c = settle(&t, &tok, &id).await;
    assert_eq!(c["status"], "sent"); assert_eq!(c["stats"]["sent"], 2, "consent 'all' with a confirmed lawful basis reaches both");
    let (s, _) = t.post(&format!("/api/v1/email-campaigns/{id}/cancel"), &tok, json!({})).await; assert_eq!(s, StatusCode::CONFLICT);
}

#[tokio::test]
async fn transactional_emails_carry_the_brand_kit() {
    let t = setup().await; let (tok, org, _) = t.org().await; ready_kit(&t, &tok).await;
    wigmore_api::mailer::queue(&t.st.pool, Some(uuid::Uuid::parse_str(&org).unwrap()), "client@client.example", "Please sign: Test", "Hello\n\nOpen https://app.example/sign/x").await.unwrap();
    let html: String = sqlx::query_scalar("SELECT html FROM outbox_emails WHERE org_id=$1::uuid AND to_email='client@client.example' ORDER BY created_at DESC LIMIT 1").bind(&org).fetch_one(&t.st.pool).await.unwrap();
    assert!(html.contains("#0f4c81") && html.contains("1 Harbour Road"), "{html}");
}
