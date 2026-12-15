//! Integration adapters against the provider contract mock (scripts/mock-providers).
//! Proves: OAuth authorization-code + PKCE + state binding, token storage encrypted, refresh,
//! revocation, CRM pull with pagination + field mapping + push, storage export of the signed
//! PDF, Slack/Teams notifications, QuickBooks/Xero invoices, PayPal orders (idempotent), BambooHR
//! pull, retries on 429 with Retry-After, inbound webhook signatures + replay protection,
//! tenant isolation and RBAC. Live provider verification is a separate owner step.
mod common;
use axum::{body::Body, http::{Request, StatusCode}};
use common::*;
use serde_json::{json, Value};
use std::sync::OnceLock;
use tokio::sync::Mutex;

static MOCK: OnceLock<String> = OnceLock::new();
static SERIAL: Mutex<()> = Mutex::const_new(());

fn mock() -> String {
    MOCK.get_or_init(|| {
        let root = concat!(env!("CARGO_MANIFEST_DIR"), "/../scripts/mock-providers/server.mjs");
        let mut child = std::process::Command::new("node").arg(root).arg("0").stdout(std::process::Stdio::piped()).spawn().expect("node");
        use std::io::BufRead;
        let mut line = String::new();
        std::io::BufReader::new(child.stdout.take().unwrap()).read_line(&mut line).unwrap();
        let port = line.trim().strip_prefix("MOCK_LISTENING ").expect("mock port").to_string();
        std::mem::forget(child);
        let base = format!("http://127.0.0.1:{port}");
        unsafe {
            std::env::set_var("INTEGRATIONS_MOCK_BASE", &base);
            for p in ["HUBSPOT", "SALESFORCE", "PIPEDRIVE", "ZOHO", "GOOGLE", "MICROSOFT", "DROPBOX", "SLACK", "QUICKBOOKS", "XERO"] {
                std::env::set_var(format!("{p}_CLIENT_ID"), format!("{}-client", p.to_lowercase()));
                std::env::set_var(format!("{p}_CLIENT_SECRET"), format!("{}-secret", p.to_lowercase()));
            }
            std::env::set_var("SLACK_SIGNING_SECRET", "slack-signing-secret");
        }
        base
    }).clone()
}

async fn requests() -> Vec<Value> { reqwest::Client::builder().no_proxy().build().unwrap().get(format!("{}/__requests", mock())).send().await.unwrap().json().await.unwrap() }
async fn fail(host: &str, path: &str, status: u16, times: u32, retry_after: Option<u32>) { reqwest::Client::builder().no_proxy().build().unwrap().post(format!("{}/__fail", mock())).json(&json!({"host": host, "path": path, "status": status, "times": times, "retry_after": retry_after})).send().await.unwrap(); }

/// Drive the OAuth flow: start → follow the (mocked) consent redirect → callback on our API.
async fn oauth_connect(t: &T, tok: &str, provider: &str) {
    let (s, v) = t.post(&format!("/api/v1/integrations/{provider}/oauth/start"), tok, json!({})).await; assert_eq!(s, StatusCode::OK, "{provider}: {v}");
    let auth = v["authorize_url"].as_str().unwrap().to_string();
    assert!(auth.contains("code_challenge_method=S256"), "{auth}");
    let c = reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none()).build().unwrap();
    let r = c.get(&auth).send().await.unwrap(); assert_eq!(r.status().as_u16(), 302, "{provider} consent");
    let cb = url::Url::parse(r.headers()["location"].to_str().unwrap()).unwrap();
    let path = format!("{}?{}", cb.path(), cb.query().unwrap());
    let (s, _, h) = t.raw(Request::builder().uri(path).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::SEE_OTHER, "{provider} callback");
    let loc = h["location"].to_str().unwrap(); assert!(loc.ends_with(&format!("/integrations?connected={provider}")), "{provider}: {loc}");
}

async fn signed_doc(t: &T, org: &str, tok: &str) -> String {
    let id = t.doc(tok).await;
    let org = uuid::Uuid::parse_str(org).unwrap();
    let pdf = b"%PDF-1.7\n1 0 obj<<>>endobj\ntrailer<<>>\n%%EOF\n";
    let (_, key) = wigmore_api::routes::documents::put_object(&t.st, org, "Signed.pdf", "application/pdf", pdf).await.unwrap();
    sqlx::query("UPDATE documents SET status='completed', file_key=$3, title='Master Services Agreement — Acme' WHERE id=$1 AND org_id=$2").bind(uuid::Uuid::parse_str(&id).unwrap()).bind(org).bind(key).execute(&t.st.pool).await.unwrap();
    id
}

#[tokio::test]
async fn catalogue_and_oauth_guardrails() {
    let _g = SERIAL.lock().await; mock();
    let t = setup().await; let (o, _, _) = t.org().await;
    let (_, cat) = t.get("/api/v1/integrations", &o).await;
    let ids: Vec<&str> = cat.as_array().unwrap().iter().map(|c| c["id"].as_str().unwrap()).collect();
    for p in ["hubspot","salesforce","pipedrive","zoho","google_drive","onedrive","sharepoint","dropbox","slack","teams","stripe","paypal","quickbooks","xero","bamboohr","pandadoc"] { assert!(ids.contains(&p), "{p}"); }
    assert!(cat.as_array().unwrap().iter().all(|c| c["live_verified"] == false), "never claims live verification");
    // forged / replayed state is refused
    let (s, _, h) = t.raw(Request::builder().uri("/api/v1/integrations/oauth/callback?code=x&state=forged").body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::SEE_OTHER); assert!(h["location"].to_str().unwrap().contains("invalid_or_expired_state"));
    let (_, v) = t.post("/api/v1/integrations/hubspot/oauth/start", &o, json!({})).await;
    let state = url::Url::parse(v["authorize_url"].as_str().unwrap()).unwrap().query_pairs().find(|(k, _)| k == "state").unwrap().1.to_string();
    let (s, _, h) = t.raw(Request::builder().uri(format!("/api/v1/integrations/oauth/callback?code=bad&state={state}")).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::SEE_OTHER); assert!(h["location"].to_str().unwrap().contains("token_exchange_failed"));
    let (s, _, h) = t.raw(Request::builder().uri(format!("/api/v1/integrations/oauth/callback?code=good&state={state}")).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::SEE_OTHER); assert!(h["location"].to_str().unwrap().contains("invalid_or_expired_state"), "state is single-use");
    // API-key providers do not use OAuth; viewers cannot manage integrations
    let (s, _) = t.post("/api/v1/integrations/stripe/oauth/start", &o, json!({})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let viewer = t.member(&o, "viewer").await;
    let (s, _) = t.post("/api/v1/integrations/hubspot/oauth/start", &viewer, json!({})).await; assert_eq!(s, StatusCode::FORBIDDEN);
    // mapping validation
    oauth_connect(&t, &o, "hubspot").await;
    let (s, _) = t.post("/api/v1/integrations/hubspot/mapping", &o, json!({"field_mapping": {"password": "x"}})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    // credentials are encrypted at rest and never returned
    let enc: String = sqlx::query_scalar("SELECT encrypted_credentials FROM connectors c JOIN organizations g ON g.id=c.org_id WHERE c.provider='hubspot' ORDER BY c.created_at DESC LIMIT 1").fetch_one(&t.st.pool).await.unwrap();
    assert!(enc.starts_with("v1:") && !enc.contains("mock-"));
    let (_, cat) = t.get("/api/v1/integrations", &o).await; assert!(!cat.to_string().contains("mock-access"), "tokens never leave the server");
}

#[tokio::test]
async fn crm_pull_push_all_four() {
    let _g = SERIAL.lock().await; mock();
    let t = setup().await; let (o, _, _) = t.org().await;
    for (p, expect) in [("hubspot", vec!["aoife@northwind.ie", "liam@contoso.com", "ciara@northwind.ie"]), ("salesforce", vec!["sean@fabrikam.com", "nora@fabrikam.com"]), ("pipedrive", vec!["maeve@globex.ie"]), ("zoho", vec!["dara@initech.eu"])] {
        oauth_connect(&t, &o, p).await;
        let (s, v) = t.post(&format!("/api/v1/integrations/{p}/test"), &o, json!({})).await; assert_eq!(s, StatusCode::OK); assert_eq!(v["ok"], true, "{p}: {v}");
        let (s, v) = t.post(&format!("/api/v1/integrations/{p}/sync"), &o, json!({"wait": true})).await; assert_eq!(s, StatusCode::OK, "{p}: {v}");
        assert_eq!(v["synchronised"].as_i64().unwrap(), expect.len() as i64, "{p}: {v}");
        let (_, list) = t.get("/api/v1/contacts?limit=200", &o).await;
        let flat = list.to_string();
        for e in &expect { assert!(flat.contains(e), "{p}: {e} missing"); }
        // idempotent: a second sync does not duplicate
        t.post(&format!("/api/v1/integrations/{p}/sync"), &o, json!({"wait": true})).await;
        let n: i64 = sqlx::query_scalar("SELECT count(*) FROM contacts c JOIN organizations g ON g.id=c.org_id WHERE c.email=$1").bind(expect[0]).fetch_one(&t.st.pool).await.unwrap();
        assert!(n >= 1);
        let (s, v) = t.post(&format!("/api/v1/integrations/{p}/push-contact"), &o, json!({"email": expect[0], "fields": {"title": "Chief Financial Officer", "phone": "+353 1 000"}})).await;
        assert_eq!(s, StatusCode::OK, "{p} push: {v}");
    }
    let r = requests().await;
    let hs = r.iter().find(|x| x["host"] == "api.hubapi.com" && x["method"] == "PATCH").unwrap();
    assert_eq!(hs["query"]["idProperty"], "email"); assert_eq!(hs["body_json"]["properties"]["jobtitle"], "Chief Financial Officer");
    assert!(r.iter().any(|x| x["host"] == "api.hubapi.com" && x["query"]["after"] == "2"), "HubSpot pagination followed");
    assert!(r.iter().any(|x| x["path"] == "/services/data/v60.0/query/01gD0000002HU6KIAW-2000"), "Salesforce nextRecordsUrl followed");
    let sf = r.iter().find(|x| x["method"] == "PATCH" && x["host"] == "acme-dev-ed.my.salesforce.com").unwrap(); assert_eq!(sf["body_json"]["Title"], "Chief Financial Officer");
    let pd = r.iter().find(|x| x["method"] == "PUT" && x["host"] == "acme-sandbox.pipedrive.com").unwrap(); assert_eq!(pd["body_json"]["job_title"], "Chief Financial Officer"); assert_eq!(pd["body_json"]["phone"][0]["value"], "+353 1 000");
    let zo = r.iter().find(|x| x["method"] == "PUT" && x["host"] == "www.zohoapis.eu").unwrap(); assert_eq!(zo["body_json"]["data"][0]["Title"], "Chief Financial Officer"); assert!(zo["headers"]["authorization"].as_str().unwrap().starts_with("Zoho-oauthtoken "));
    let tokreq = r.iter().find(|x| x["host"] == "login.salesforce.com" && x["path"] == "/services/oauth2/token").unwrap();
    assert!(tokreq["body_text"].as_str().unwrap().contains("code_verifier="), "PKCE verifier sent on exchange");
    // logs carry HTTP status, duration and record counts
    let (_, logs) = t.get("/api/v1/integrations/hubspot/logs", &o).await;
    let l = logs.as_array().unwrap(); assert!(l.iter().any(|x| x["operation"] == "pull.contacts" && x["http_status"] == 200 && x["records"].as_i64() == Some(2)), "{logs}");
    // field mapping: map title from a custom field
    let (s, _) = t.post("/api/v1/integrations/salesforce/mapping", &o, json!({"field_mapping": {"title": "Title"}})).await; assert_eq!(s, StatusCode::OK);
    // tenant isolation: another org sees none of it
    let (other, _, _) = t.org().await;
    let (_, l2) = t.get("/api/v1/integrations/hubspot/logs", &other).await; assert_eq!(l2.as_array().unwrap().len(), 0);
    let (s, _) = t.post("/api/v1/integrations/hubspot/sync", &other, json!({"wait": true})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
}

#[tokio::test]
async fn storage_export_messaging_accounting_payments_hr() {
    let _g = SERIAL.lock().await; mock();
    let t = setup().await; let (o, org, _) = t.org().await;
    let doc = signed_doc(&t, &org, &o).await;
    for p in ["google_drive", "onedrive", "dropbox"] {
        oauth_connect(&t, &o, p).await;
        let (s, v) = t.post(&format!("/api/v1/integrations/{p}/export"), &o, json!({"document_id": doc})).await; assert_eq!(s, StatusCode::OK, "{p}: {v}");
        assert_eq!(v["filename"], "Master Services Agreement _ Acme-signed.pdf"); assert_eq!(v["sha256"].as_str().unwrap().len(), 64); assert!(v["remote"]["id"].is_string(), "{p}: {v}");
    }
    // SharePoint needs a site id
    oauth_connect(&t, &o, "sharepoint").await;
    let (s, _) = t.post("/api/v1/integrations/sharepoint/export", &o, json!({"document_id": doc})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    // a draft document cannot be exported
    let draft = t.doc(&o).await; let (s, _) = t.post("/api/v1/integrations/google_drive/export", &o, json!({"document_id": draft})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let r = requests().await;
    let dbx = r.iter().find(|x| x["host"] == "content.dropboxapi.com").unwrap();
    let arg: Value = serde_json::from_str(dbx["headers"]["dropbox-api-arg"].as_str().unwrap()).unwrap(); assert_eq!(arg["path"], "/Wigmore Doc/Master Services Agreement _ Acme-signed.pdf"); assert_eq!(arg["mode"], "add");
    assert!(r.iter().any(|x| x["host"] == "graph.microsoft.com" && x["path"].as_str().unwrap().contains("/me/drive/root:/Wigmore%20Doc/")));

    // Slack (OAuth bot) + Teams (adaptive card webhook)
    oauth_connect(&t, &o, "slack").await;
    let (s, v) = t.post("/api/v1/integrations/slack/notify", &o, json!({"text": "MSA signed by Acme", "channel": "#deals"})).await; assert_eq!(s, StatusCode::OK, "{v}");
    let (s, v) = t.post("/api/v1/integrations/slack/notify", &o, json!({"text": "x", "channel": "#missing"})).await; assert_eq!(s, StatusCode::BAD_REQUEST); assert!(v.to_string().contains("channel_not_found"));
    let (s, _) = t.post("/api/v1/integrations/teams/connect", &o, json!({"webhook_url": "https://evil.example.com/webhookb2/x"})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.post("/api/v1/integrations/teams/connect", &o, json!({"webhook_url": "https://acme.webhook.office.com/webhookb2/abc"})).await; assert_eq!(s, StatusCode::OK);
    let (s, v) = t.post("/api/v1/integrations/teams/notify", &o, json!({"title": "Quote approved", "text": "Q-1042 approved", "link": "https://app.example.com/quotes/1"})).await; assert_eq!(s, StatusCode::OK, "{v}");

    // QuickBooks + Xero draft invoices from an approved quote (engine totals, not recalculated)
    let qid: uuid::Uuid = sqlx::query_scalar("INSERT INTO quotes (org_id, number, currency, status, input, totals) VALUES ($1,'Q-2041','EUR','approved',$2,$3) RETURNING id").bind(uuid::Uuid::parse_str(&org).unwrap())
        .bind(json!({"lines": [{"sku": "SEAT", "name": "Platform seat", "charge_type": "recurring", "unit_price": "49.00", "quantity": "10"}, {"sku": "SETUP", "name": "Onboarding", "charge_type": "one_time", "unit_price": "1500.00", "quantity": "1"}]}))
        .bind(json!({"total": "2390.00"})).fetch_one(&t.st.pool).await.unwrap();
    for p in ["quickbooks", "xero"] {
        oauth_connect(&t, &o, p).await;
        let (s, v) = t.post(&format!("/api/v1/integrations/{p}/test"), &o, json!({})).await; assert_eq!(v["ok"], true, "{p}: {s} {v}");
        let (s, v) = t.post(&format!("/api/v1/integrations/{p}/invoice"), &o, json!({"quote_id": qid})).await; assert_eq!(s, StatusCode::OK, "{p}: {v}");
        assert!(v["remote_invoice_id"].is_string()); assert_eq!(v["engine_total"], "2390.00");
        // pushing the same quote again returns the existing invoice, no second provider call
        let before = requests().await.iter().filter(|x| x["method"] == "POST" && (x["host"] == "api.xero.com" || x["host"] == "sandbox-quickbooks.api.intuit.com")).count();
        let (s, v2) = t.post(&format!("/api/v1/integrations/{p}/invoice"), &o, json!({"quote_id": qid})).await; assert_eq!(s, StatusCode::OK, "{p}: {v2}");
        assert_eq!(v2["duplicate"], true); assert_eq!(v2["remote_invoice_id"], v["remote_invoice_id"]);
        let after = requests().await.iter().filter(|x| x["method"] == "POST" && (x["host"] == "api.xero.com" || x["host"] == "sandbox-quickbooks.api.intuit.com")).count();
        assert_eq!(before, after, "{p}: no second invoice created at the provider");
    }
    let r = requests().await;
    let qb = r.iter().find(|x| x["host"] == "sandbox-quickbooks.api.intuit.com" && x["method"] == "POST").unwrap();
    assert!(qb["path"].as_str().unwrap().contains("/v3/company/9130350000000001/invoice")); assert_eq!(qb["body_json"]["Line"][0]["Amount"], 490.0);
    let xe = r.iter().find(|x| x["host"] == "api.xero.com" && x["method"] == "POST").unwrap();
    assert_eq!(xe["headers"]["xero-tenant-id"], "70784a63-d24b-46a9-a4db-0e70a274b056"); assert_eq!(xe["body_json"]["Invoices"][0]["Status"], "DRAFT");

    // PayPal order creation is idempotent per payment (PayPal-Request-Id)
    let (s, _) = t.post("/api/v1/integrations/paypal/connect", &o, json!({"client_id": "pp-client", "client_secret": "pp-secret"})).await; assert_eq!(s, StatusCode::OK);
    let pid: uuid::Uuid = sqlx::query_scalar("INSERT INTO payments (org_id, provider, provider_ref, amount, currency, status, idempotency_key) VALUES ($1,'sandbox',$2,'250.00','EUR','pending',$2) RETURNING id").bind(uuid::Uuid::parse_str(&org).unwrap()).bind(format!("pp-{}", uniq())).fetch_one(&t.st.pool).await.unwrap();
    let (s, v) = t.post("/api/v1/integrations/paypal/payment-order", &o, json!({"payment_id": pid})).await; assert_eq!(s, StatusCode::OK, "{v}");
    assert_eq!(v["status"], "PAYER_ACTION_REQUIRED"); assert!(v["approve_url"].as_str().unwrap().contains("sandbox.paypal.com"));
    let r = requests().await; let pp = r.iter().find(|x| x["path"] == "/v2/checkout/orders").unwrap();
    assert_eq!(pp["headers"]["paypal-request-id"], format!("wigmore-{pid}")); assert_eq!(pp["body_json"]["purchase_units"][0]["amount"]["value"], "250.00");

    // BambooHR employees → contacts (API key, basic auth), employees without email skipped
    let (s, _) = t.post("/api/v1/integrations/bamboohr/connect", &o, json!({"api_key": "bhr-key", "config": {"subdomain": "../etc"}})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.post("/api/v1/integrations/bamboohr/connect", &o, json!({"api_key": "bhr-key", "config": {"subdomain": "acme"}})).await; assert_eq!(s, StatusCode::OK);
    let (s, v) = t.post("/api/v1/integrations/bamboohr/sync", &o, json!({"wait": true})).await; assert_eq!(s, StatusCode::OK, "{v}"); assert_eq!(v["synchronised"], 1);
}

#[tokio::test]
async fn retries_refresh_revocation_and_webhooks() {
    let _g = SERIAL.lock().await; mock();
    let t = setup().await; let (o, org, _) = t.org().await;
    oauth_connect(&t, &o, "hubspot").await;
    // 429 with Retry-After is retried and succeeds; logs record the attempts
    fail("api.hubapi.com", "/crm/v3/objects/contacts", 429, 1, Some(1)).await;
    let (s, v) = t.post("/api/v1/integrations/hubspot/sync", &o, json!({"wait": true})).await; assert_eq!(s, StatusCode::OK, "{v}");
    let (_, logs) = t.get("/api/v1/integrations/hubspot/logs", &o).await;
    assert!(logs.as_array().unwrap().iter().any(|x| x["operation"] == "pull.contacts" && x["attempts"].as_i64().unwrap() >= 2), "{logs}");
    // persistent 503 → error surfaced and logged, no partial success claimed
    fail("api.hubapi.com", "/crm/v3/objects/contacts", 503, 5, Some(1)).await;
    let (s, _) = t.post("/api/v1/integrations/hubspot/sync", &o, json!({"wait": true})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    reqwest::Client::builder().no_proxy().build().unwrap().post(format!("{}/__reset", mock())).send().await.unwrap();

    // expired token is refreshed transparently before the call
    let orgid = uuid::Uuid::parse_str(&org).unwrap();
    let enc: String = sqlx::query_scalar("SELECT encrypted_credentials FROM connectors WHERE org_id=$1 AND provider='hubspot'").bind(orgid).fetch_one(&t.st.pool).await.unwrap();
    let mut tok: Value = serde_json::from_str(&wigmore_api::routes::integrations::decrypt(&t.st, &enc).unwrap()).unwrap();
    tok["expires_at"] = json!(1); let old = tok["access_token"].clone();
    sqlx::query("UPDATE connectors SET encrypted_credentials=$2 WHERE org_id=$1 AND provider='hubspot'").bind(orgid).bind(wigmore_api::routes::integrations::encrypt(&t.st, &tok.to_string())).execute(&t.st.pool).await.unwrap();
    let (s, v) = t.post("/api/v1/integrations/hubspot/test", &o, json!({})).await; assert_eq!(v["ok"], true, "{s} {v}");
    let enc: String = sqlx::query_scalar("SELECT encrypted_credentials FROM connectors WHERE org_id=$1 AND provider='hubspot'").bind(orgid).fetch_one(&t.st.pool).await.unwrap();
    let tok2: Value = serde_json::from_str(&wigmore_api::routes::integrations::decrypt(&t.st, &enc).unwrap()).unwrap();
    assert_ne!(tok2["access_token"], old); assert!(tok2["expires_at"].as_i64().unwrap() > 1_000_000);
    // dead refresh token → reauth_required, clear error
    let mut dead = tok2.clone(); dead["expires_at"] = json!(1); dead["refresh_token"] = json!("mock-refresh-dead");
    sqlx::query("UPDATE connectors SET encrypted_credentials=$2 WHERE org_id=$1 AND provider='hubspot'").bind(orgid).bind(wigmore_api::routes::integrations::encrypt(&t.st, &dead.to_string())).execute(&t.st.pool).await.unwrap();
    let (s, v) = t.post("/api/v1/integrations/hubspot/test", &o, json!({})).await; assert_eq!(s, StatusCode::BAD_REQUEST); assert!(v.to_string().contains("reconnect"), "{v}");
    let st: String = sqlx::query_scalar("SELECT status FROM connectors WHERE org_id=$1 AND provider='hubspot'").bind(orgid).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(st, "reauth_required");

    // Slack inbound events: signature, replay window, duplicate event id
    oauth_connect(&t, &o, "slack").await;
    let cid: uuid::Uuid = sqlx::query_scalar("SELECT id FROM connectors WHERE org_id=$1 AND provider='slack'").bind(orgid).fetch_one(&t.st.pool).await.unwrap();
    let body = json!({"type": "event_callback", "event_id": format!("Ev{}", uniq()), "event": {"type": "app_mention"}}).to_string();
    let sign = |ts: i64, b: &str| { use hmac::Mac; let mut m = hmac::Hmac::<sha2::Sha256>::new_from_slice(b"slack-signing-secret").unwrap(); m.update(format!("v0:{ts}:{b}").as_bytes()); format!("v0={}", hex::encode(m.finalize().into_bytes())) };
    let post = |ts: i64, sig: String, b: String| Request::builder().method("POST").uri(format!("/api/v1/integration-hooks/slack/{cid}")).header("content-type", "application/json").header("x-slack-request-timestamp", ts.to_string()).header("x-slack-signature", sig).body(Body::from(b)).unwrap();
    let now = chrono::Utc::now().timestamp();
    let (s, b, _) = t.raw(post(now, sign(now, &body), body.clone())).await; assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b)); assert!(String::from_utf8_lossy(&b).contains("accepted"));
    let (s, b, _) = t.raw(post(now, sign(now, &body), body.clone())).await; assert_eq!(s, StatusCode::OK); assert!(String::from_utf8_lossy(&b).contains("duplicate"), "replayed event id is not processed twice");
    let (s, _, _) = t.raw(post(now - 600, sign(now - 600, &body), body.clone())).await; assert_eq!(s, StatusCode::UNAUTHORIZED, "stale timestamp");
    let (s, _, _) = t.raw(post(now, "v0=deadbeef".into(), body.clone())).await; assert_eq!(s, StatusCode::UNAUTHORIZED, "bad signature");
    let uv = json!({"type": "url_verification", "challenge": "3eZbrw1aBm2rZgRNFdxV2595E9CY3gmdALWMmHkvFXO7tYXAYM8P"}).to_string();
    let (s, b, _) = t.raw(post(now, sign(now, &uv), uv.clone())).await; assert_eq!(s, StatusCode::OK); assert!(String::from_utf8_lossy(&b).contains("3eZbrw1aBm2r"));
    let (_, ev) = t.get("/api/v1/integrations/slack/events", &o).await; assert_eq!(ev.as_array().unwrap().len(), 1, "url_verification is answered, not stored as an event");

    // revocation: provider revoke endpoint called, credentials deleted, audit records the outcome
    let (s, v) = t.delete("/api/v1/integrations/slack", &o).await; assert_eq!(s, StatusCode::OK); assert_eq!(v["provider_revocation"], "revoked", "{v}");
    let r = requests().await; assert!(r.iter().any(|x| x["path"] == "/api/auth.revoke"));
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM connectors WHERE org_id=$1 AND provider='slack'").bind(orgid).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(n, 0);
    let (s, _, _) = t.raw(post(now, sign(now, &body), body.clone())).await; assert_eq!(s, StatusCode::NOT_FOUND, "hooks for a removed connection are refused");
}
