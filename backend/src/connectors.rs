//! Integration adapters: provider specifications, OAuth 2.0 (authorization code + PKCE),
//! token refresh, retries with Retry-After, per-connection rate limiting, inbound webhook
//! signature verification and per-provider API calls.
//!
//! Every provider URL passes through [`provider_url`]. When `INTEGRATIONS_MOCK_BASE` is set
//! (tests and local demos only, refused by the production preflight) the URL is rewritten to
//! `{mock}/{original-host}{path}` so one mock server can impersonate every provider and the
//! tests can assert the exact host, path, headers and body each adapter sends.
//!
//! Nothing in this module claims a provider integration is *verified live*; that requires the
//! owner's sandbox credentials (see docs/INTEGRATIONS_SETUP.md).
use base64::Engine;
use hmac::{Hmac, Mac};
use serde_json::{json, Value};
use sha2::{Digest, Sha256};
use std::{collections::HashMap, sync::Mutex, time::{Duration, Instant}};

pub type HmacSha256 = Hmac<Sha256>;

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum AuthKind { OAuth2, ApiKey, Webhook, ClientCredentials }

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Capability { PullContacts, PushContact, ExportFile, Notify, PushInvoice, PullEmployees, CreatePayment }

pub struct Spec {
    pub id: &'static str,
    pub name: &'static str,
    pub category: &'static str,
    pub auth: AuthKind,
    pub authorize_url: &'static str,
    pub token_url: &'static str,
    pub revoke_url: &'static str,
    pub scopes: &'static [&'static str],
    pub api_base: &'static str,
    pub caps: &'static [Capability],
    /// env var prefix for the owner's OAuth app (`{P}_CLIENT_ID`, `{P}_CLIENT_SECRET`).
    pub env: &'static str,
    pub docs: &'static str,
}

use AuthKind::*;
use Capability::*;

pub const SPECS: &[Spec] = &[
    Spec { id: "hubspot", name: "HubSpot", category: "CRM", auth: OAuth2, authorize_url: "https://app.hubspot.com/oauth/authorize", token_url: "https://api.hubapi.com/oauth/v1/token", revoke_url: "https://api.hubapi.com/oauth/v1/refresh-tokens/{refresh_token}", scopes: &["crm.objects.contacts.read", "crm.objects.contacts.write", "oauth"], api_base: "https://api.hubapi.com", caps: &[PullContacts, PushContact], env: "HUBSPOT", docs: "https://developers.hubspot.com/docs/api/oauth-quickstart-guide" },
    Spec { id: "salesforce", name: "Salesforce", category: "CRM", auth: OAuth2, authorize_url: "https://login.salesforce.com/services/oauth2/authorize", token_url: "https://login.salesforce.com/services/oauth2/token", revoke_url: "https://login.salesforce.com/services/oauth2/revoke", scopes: &["api", "refresh_token"], api_base: "{instance_url}", caps: &[PullContacts, PushContact], env: "SALESFORCE", docs: "https://help.salesforce.com/s/articleView?id=sf.remoteaccess_oauth_web_server_flow.htm" },
    Spec { id: "pipedrive", name: "Pipedrive", category: "CRM", auth: OAuth2, authorize_url: "https://oauth.pipedrive.com/oauth/authorize", token_url: "https://oauth.pipedrive.com/oauth/token", revoke_url: "https://oauth.pipedrive.com/oauth/revoke", scopes: &["contacts:full"], api_base: "{api_domain}", caps: &[PullContacts, PushContact], env: "PIPEDRIVE", docs: "https://pipedrive.readme.io/docs/marketplace-oauth-authorization" },
    Spec { id: "zoho", name: "Zoho CRM", category: "CRM", auth: OAuth2, authorize_url: "https://accounts.zoho.com/oauth/v2/auth", token_url: "https://accounts.zoho.com/oauth/v2/token", revoke_url: "https://accounts.zoho.com/oauth/v2/token/revoke", scopes: &["ZohoCRM.modules.contacts.ALL"], api_base: "{api_domain}", caps: &[PullContacts, PushContact], env: "ZOHO", docs: "https://www.zoho.com/crm/developer/docs/api/v6/oauth-overview.html" },
    Spec { id: "google_drive", name: "Google Drive", category: "Storage", auth: OAuth2, authorize_url: "https://accounts.google.com/o/oauth2/v2/auth", token_url: "https://oauth2.googleapis.com/token", revoke_url: "https://oauth2.googleapis.com/revoke", scopes: &["https://www.googleapis.com/auth/drive.file"], api_base: "https://www.googleapis.com", caps: &[ExportFile], env: "GOOGLE", docs: "https://developers.google.com/drive/api/guides/manage-uploads" },
    Spec { id: "onedrive", name: "Microsoft OneDrive", category: "Storage", auth: OAuth2, authorize_url: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize", token_url: "https://login.microsoftonline.com/common/oauth2/v2.0/token", revoke_url: "", scopes: &["Files.ReadWrite", "offline_access", "User.Read"], api_base: "https://graph.microsoft.com", caps: &[ExportFile], env: "MICROSOFT", docs: "https://learn.microsoft.com/graph/api/driveitem-put-content" },
    Spec { id: "sharepoint", name: "SharePoint", category: "Storage", auth: OAuth2, authorize_url: "https://login.microsoftonline.com/common/oauth2/v2.0/authorize", token_url: "https://login.microsoftonline.com/common/oauth2/v2.0/token", revoke_url: "", scopes: &["Sites.ReadWrite.All", "offline_access"], api_base: "https://graph.microsoft.com", caps: &[ExportFile], env: "MICROSOFT", docs: "https://learn.microsoft.com/graph/api/driveitem-put-content" },
    Spec { id: "dropbox", name: "Dropbox", category: "Storage", auth: OAuth2, authorize_url: "https://www.dropbox.com/oauth2/authorize", token_url: "https://api.dropboxapi.com/oauth2/token", revoke_url: "https://api.dropboxapi.com/2/auth/token/revoke", scopes: &["files.content.write"], api_base: "https://content.dropboxapi.com", caps: &[ExportFile], env: "DROPBOX", docs: "https://www.dropbox.com/developers/documentation/http/documentation#files-upload" },
    Spec { id: "slack", name: "Slack", category: "Messaging", auth: OAuth2, authorize_url: "https://slack.com/oauth/v2/authorize", token_url: "https://slack.com/api/oauth.v2.access", revoke_url: "https://slack.com/api/auth.revoke", scopes: &["chat:write", "channels:read"], api_base: "https://slack.com", caps: &[Notify], env: "SLACK", docs: "https://api.slack.com/authentication/oauth-v2" },
    Spec { id: "teams", name: "Microsoft Teams", category: "Messaging", auth: Webhook, authorize_url: "", token_url: "", revoke_url: "", scopes: &[], api_base: "", caps: &[Notify], env: "TEAMS", docs: "https://learn.microsoft.com/microsoftteams/platform/webhooks-and-connectors/how-to/add-incoming-webhook" },
    Spec { id: "stripe", name: "Stripe", category: "Payments", auth: ApiKey, authorize_url: "", token_url: "", revoke_url: "", scopes: &[], api_base: "https://api.stripe.com", caps: &[CreatePayment], env: "STRIPE", docs: "https://docs.stripe.com/keys" },
    Spec { id: "paypal", name: "PayPal", category: "Payments", auth: ClientCredentials, authorize_url: "", token_url: "https://api-m.sandbox.paypal.com/v1/oauth2/token", revoke_url: "", scopes: &[], api_base: "https://api-m.sandbox.paypal.com", caps: &[CreatePayment], env: "PAYPAL", docs: "https://developer.paypal.com/api/rest/" },
    Spec { id: "quickbooks", name: "QuickBooks Online", category: "Accounting", auth: OAuth2, authorize_url: "https://appcenter.intuit.com/connect/oauth2", token_url: "https://oauth.platform.intuit.com/oauth2/v1/tokens/bearer", revoke_url: "https://developer.api.intuit.com/v2/oauth2/tokens/revoke", scopes: &["com.intuit.quickbooks.accounting"], api_base: "https://sandbox-quickbooks.api.intuit.com", caps: &[PushInvoice], env: "QUICKBOOKS", docs: "https://developer.intuit.com/app/developer/qbo/docs/develop/authentication-and-authorization/oauth-2.0" },
    Spec { id: "xero", name: "Xero", category: "Accounting", auth: OAuth2, authorize_url: "https://login.xero.com/identity/connect/authorize", token_url: "https://identity.xero.com/connect/token", revoke_url: "https://identity.xero.com/connect/revocation", scopes: &["openid", "offline_access", "accounting.transactions", "accounting.contacts"], api_base: "https://api.xero.com", caps: &[PushInvoice], env: "XERO", docs: "https://developer.xero.com/documentation/guides/oauth2/auth-flow" },
    Spec { id: "bamboohr", name: "BambooHR", category: "HR", auth: ApiKey, authorize_url: "", token_url: "", revoke_url: "", scopes: &[], api_base: "https://api.bamboohr.com", caps: &[PullEmployees], env: "BAMBOOHR", docs: "https://documentation.bamboohr.com/docs/getting-started" },
    Spec { id: "zapier", name: "Zapier", category: "Automation", auth: Webhook, authorize_url: "", token_url: "", revoke_url: "", scopes: &[], api_base: "", caps: &[Notify], env: "ZAPIER", docs: "https://zapier.com/apps/webhook/integrations" },
    Spec { id: "make", name: "Make", category: "Automation", auth: Webhook, authorize_url: "", token_url: "", revoke_url: "", scopes: &[], api_base: "", caps: &[Notify], env: "MAKE", docs: "https://www.make.com/en/help/tools/webhooks" },
];

pub fn spec(id: &str) -> Option<&'static Spec> { SPECS.iter().find(|s| s.id == id) }

pub fn mock_base() -> Option<String> { std::env::var("INTEGRATIONS_MOCK_BASE").ok().filter(|s| !s.is_empty()) }

/// Rewrite a provider URL to the mock server when `INTEGRATIONS_MOCK_BASE` is set.
pub fn provider_url(url: &str) -> String { rewrite(url, mock_base().as_deref()) }
pub fn rewrite(url: &str, mock: Option<&str>) -> String {
    let Some(m) = mock else { return url.to_string() };
    match url::Url::parse(url) {
        Ok(u) if u.host_str().is_some() => {
            let host = u.host_str().unwrap();
            if m.contains(host) { return url.to_string(); }
            let q = u.query().map(|q| format!("?{q}")).unwrap_or_default();
            format!("{}/{}{}{}", m.trim_end_matches('/'), host, u.path(), q)
        }
        _ => url.to_string(),
    }
}

/// Replace `{instance_url}` / `{api_domain}` placeholders with values the token endpoint returned.
pub fn api_base(spec: &Spec, token: &Value) -> String {
    let mut b = spec.api_base.to_string();
    for k in ["instance_url", "api_domain"] {
        let ph = format!("{{{k}}}");
        if b.contains(&ph) {
            let v = token[k].as_str().unwrap_or("").trim_end_matches('/');
            let v = if v.starts_with("http") { v.to_string() } else if v.is_empty() { String::new() } else { format!("https://{v}") };
            b = b.replace(&ph, &v);
        }
    }
    b
}

pub fn pkce_pair() -> (String, String) {
    let verifier: String = (0..64).map(|_| { const A: &[u8] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~"; A[rand::random::<usize>() % A.len()] as char }).collect();
    let challenge = base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(verifier.as_bytes()));
    (verifier, challenge)
}

pub fn authorize_url(spec: &Spec, client_id: &str, redirect_uri: &str, state: &str, challenge: &str) -> String {
    let mut u = url::Url::parse(spec.authorize_url).expect("authorize url");
    {
        let mut q = u.query_pairs_mut();
        q.append_pair("response_type", "code").append_pair("client_id", client_id).append_pair("redirect_uri", redirect_uri).append_pair("state", state)
            .append_pair("code_challenge", challenge).append_pair("code_challenge_method", "S256");
        let sep = if spec.id == "slack" { "," } else { " " };
        if !spec.scopes.is_empty() { q.append_pair("scope", &spec.scopes.join(sep)); }
        match spec.id { "google_drive" => { q.append_pair("access_type", "offline").append_pair("prompt", "consent"); } "dropbox" => { q.append_pair("token_access_type", "offline"); } "zoho" => { q.append_pair("access_type", "offline"); } _ => {} }
    }
    provider_url(u.as_str())
}

pub fn client_credentials(spec: &Spec) -> Option<(String, String)> {
    let id = std::env::var(format!("{}_CLIENT_ID", spec.env)).ok().filter(|s| !s.is_empty())?;
    let secret = std::env::var(format!("{}_CLIENT_SECRET", spec.env)).ok().filter(|s| !s.is_empty())?;
    Some((id, secret))
}

/// Compute `expires_at` (unix seconds) from a token response.
pub fn expiry(tok: &Value, now: i64) -> Option<i64> {
    tok["expires_in"].as_i64().or_else(|| tok["expires_in"].as_str().and_then(|s| s.parse().ok())).map(|s| now + s)
}
pub fn needs_refresh(tok: &Value, now: i64) -> bool { tok["expires_at"].as_i64().map(|e| e - 60 <= now).unwrap_or(false) && tok["refresh_token"].is_string() }

/// Seconds to wait before retrying, if the response is retryable (429, 502, 503, 504).
pub fn retry_after(status: u16, header: Option<&str>, attempt: u32) -> Option<Duration> {
    if !matches!(status, 429 | 500 | 502 | 503 | 504) { return None; }
    let base = header.and_then(|h| h.trim().parse::<u64>().ok()).unwrap_or(1u64 << attempt.min(4));
    Some(Duration::from_secs(base.min(30)))
}

/// Simple per-key fixed-window limiter (requests per minute) so one tenant cannot exhaust a
/// provider's quota for everyone; providers' own 429s are honoured separately.
pub struct ConnLimiter { max: u32, win: Mutex<HashMap<String, (Instant, u32)>> }
impl ConnLimiter {
    pub fn new(max: u32) -> Self { ConnLimiter { max, win: Mutex::new(HashMap::new()) } }
    pub fn check(&self, key: &str) -> bool {
        let mut m = self.win.lock().unwrap();
        let e = m.entry(key.to_string()).or_insert((Instant::now(), 0));
        if e.0.elapsed() > Duration::from_secs(60) { *e = (Instant::now(), 0); }
        e.1 += 1; e.1 <= self.max
    }
}

pub struct Resp { pub status: u16, pub body: Value, pub attempts: u32, pub ms: u128 }

/// Send with bounded retries honouring Retry-After. `build` must produce a fresh request each call.
pub async fn send<F>(build: F, max_attempts: u32) -> Result<Resp, String> where F: Fn() -> reqwest::RequestBuilder {
    let start = Instant::now();
    let mut attempt = 0;
    loop {
        attempt += 1;
        let r = build().timeout(Duration::from_secs(20)).send().await.map_err(|e| format!("request failed: {e}"))?;
        let status = r.status().as_u16();
        let ra = r.headers().get("retry-after").and_then(|v| v.to_str().ok()).map(String::from);
        if attempt < max_attempts { if let Some(d) = retry_after(status, ra.as_deref(), attempt) { tokio::time::sleep(d.min(Duration::from_secs(if mock_base().is_some() { 1 } else { 30 }))).await; continue; } }
        let text = r.text().await.unwrap_or_default();
        let body = serde_json::from_str(&text).unwrap_or(json!({"raw": text.chars().take(2000).collect::<String>()}));
        return Ok(Resp { status, body, attempts: attempt, ms: start.elapsed().as_millis() });
    }
}

// ───────────── inbound webhook verification ─────────────

fn hmac_bytes(secret: &[u8], msg: &[u8]) -> Vec<u8> { let mut m = HmacSha256::new_from_slice(secret).unwrap(); m.update(msg); m.finalize().into_bytes().to_vec() }
fn ct_eq(a: &[u8], b: &[u8]) -> bool { a.len() == b.len() && a.iter().zip(b).fold(0u8, |acc, (x, y)| acc | (x ^ y)) == 0 }

/// Slack: `v0=hex(HMAC_SHA256(signing_secret, "v0:{ts}:{body}"))`, timestamp within 5 minutes.
pub fn verify_slack(secret: &str, ts: &str, body: &[u8], sig: &str, now: i64) -> Result<(), &'static str> {
    let t: i64 = ts.parse().map_err(|_| "bad timestamp")?;
    if (now - t).abs() > 300 { return Err("stale timestamp (replay window 5 min)"); }
    let mut msg = format!("v0:{ts}:").into_bytes(); msg.extend_from_slice(body);
    let want = format!("v0={}", hex::encode(hmac_bytes(secret.as_bytes(), &msg)));
    if ct_eq(want.as_bytes(), sig.as_bytes()) { Ok(()) } else { Err("signature mismatch") }
}

/// HubSpot v3: base64(HMAC_SHA256(client_secret, method + uri + body + timestamp)), timestamp (ms) within 5 minutes.
pub fn verify_hubspot_v3(secret: &str, method: &str, uri: &str, body: &[u8], ts_ms: &str, sig: &str, now: i64) -> Result<(), &'static str> {
    let t: i64 = ts_ms.parse().map_err(|_| "bad timestamp")?;
    if (now * 1000 - t).abs() > 300_000 { return Err("stale timestamp (replay window 5 min)"); }
    let mut msg = format!("{method}{uri}").into_bytes(); msg.extend_from_slice(body); msg.extend_from_slice(ts_ms.as_bytes());
    let want = base64::engine::general_purpose::STANDARD.encode(hmac_bytes(secret.as_bytes(), &msg));
    if ct_eq(want.as_bytes(), sig.as_bytes()) { Ok(()) } else { Err("signature mismatch") }
}

/// Dropbox: `X-Dropbox-Signature` = hex(HMAC_SHA256(app_secret, body)).
pub fn verify_dropbox(secret: &str, body: &[u8], sig: &str) -> Result<(), &'static str> {
    let want = hex::encode(hmac_bytes(secret.as_bytes(), body));
    if ct_eq(want.as_bytes(), sig.as_bytes()) { Ok(()) } else { Err("signature mismatch") }
}

/// Map a provider-specific contact record to Wigmore's contact fields using the tenant field mapping.
pub fn map_contact(provider: &str, rec: &Value, mapping: &Value) -> Option<Value> {
    let f = |k: &str, d: &str| mapping.get(k).and_then(|v| v.as_str()).unwrap_or(d).to_string();
    let (src, id) = match provider {
        "hubspot" => (rec["properties"].clone(), rec["id"].clone()),
        "salesforce" => (rec.clone(), rec["Id"].clone()),
        "zoho" => (rec.clone(), rec["id"].clone()),
        "pipedrive" => {
            let email = rec["email"].as_array().and_then(|a| a.iter().find(|e| e["primary"].as_bool().unwrap_or(false)).or(a.first())).and_then(|e| e["value"].as_str()).unwrap_or("");
            let phone = rec["phone"].as_array().and_then(|a| a.first()).and_then(|e| e["value"].as_str()).unwrap_or("");
            (json!({"first_name": rec["first_name"], "last_name": rec["last_name"], "email": email, "phone": phone, "job_title": rec["job_title"]}), rec["id"].clone())
        }
        "bamboohr" => (rec.clone(), rec["id"].clone()),
        _ => return None,
    };
    let defaults: (&str, &str, &str, &str, &str) = match provider {
        "hubspot" => ("email", "firstname", "lastname", "phone", "jobtitle"),
        "salesforce" => ("Email", "FirstName", "LastName", "Phone", "Title"),
        "zoho" => ("Email", "First_Name", "Last_Name", "Phone", "Title"),
        "bamboohr" => ("workEmail", "firstName", "lastName", "mobilePhone", "jobTitle"),
        _ => ("email", "first_name", "last_name", "phone", "job_title"),
    };
    let email = src[f("email", defaults.0)].as_str()?.trim().to_lowercase();
    if email.is_empty() { return None; }
    Some(json!({
        "email": email,
        "first_name": src[f("first_name", defaults.1)].as_str().unwrap_or(""),
        "last_name": src[f("last_name", defaults.2)].as_str().unwrap_or(""),
        "phone": src[f("phone", defaults.3)].as_str(),
        "title": src[f("title", defaults.4)].as_str(),
        "external_id": id,
    }))
}

/// Records from a provider's list response.
pub fn records(provider: &str, body: &Value) -> Vec<Value> {
    let v = match provider { "hubspot" => &body["results"], "salesforce" => &body["records"], "zoho" | "pipedrive" => &body["data"], "bamboohr" => &body["employees"], _ => &Value::Null };
    v.as_array().cloned().unwrap_or_default()
}

/// Next-page cursor, if any.
pub fn next_page(provider: &str, body: &Value) -> Option<String> {
    match provider {
        "hubspot" => body["paging"]["next"]["after"].as_str().map(String::from),
        "salesforce" => body["nextRecordsUrl"].as_str().map(String::from),
        "pipedrive" => if body["additional_data"]["pagination"]["more_items_in_collection"].as_bool().unwrap_or(false) { body["additional_data"]["pagination"]["next_start"].as_i64().map(|n| n.to_string()) } else { None },
        "zoho" => if body["info"]["more_records"].as_bool().unwrap_or(false) { body["info"]["next_page_token"].as_str().map(String::from).or_else(|| body["info"]["page"].as_i64().map(|p| (p + 1).to_string())) } else { None },
        _ => None,
    }
}

pub fn teams_url_ok(u: &str) -> bool {
    url::Url::parse(u).ok().filter(|x| x.scheme() == "https").and_then(|x| x.host_str().map(|h| h.ends_with(".webhook.office.com") || h.ends_with(".logic.azure.com") || h.ends_with(".powerplatform.com") || h.ends_with(".environment.api.powerplatform.com"))).unwrap_or(false)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn rewrite_mock() {
        assert_eq!(rewrite("https://api.hubapi.com/crm/v3/objects/contacts?limit=1", Some("http://127.0.0.1:9/")), "http://127.0.0.1:9/api.hubapi.com/crm/v3/objects/contacts?limit=1");
        assert_eq!(rewrite("https://x.y/z", None), "https://x.y/z");
        assert_eq!(rewrite("http://127.0.0.1:9/a.b/c", Some("http://127.0.0.1:9")), "http://127.0.0.1:9/a.b/c");
    }
    #[test] fn every_spec_valid() {
        for s in SPECS {
            if s.auth == OAuth2 { assert!(s.authorize_url.starts_with("https://") && s.token_url.starts_with("https://"), "{}", s.id); assert!(!s.scopes.is_empty(), "{}", s.id); }
            assert!(!s.caps.is_empty()); assert!(s.docs.starts_with("https://"));
        }
        for p in ["hubspot","salesforce","pipedrive","zoho","google_drive","onedrive","sharepoint","dropbox","slack","teams","stripe","paypal","quickbooks","xero","bamboohr"] { assert!(spec(p).is_some(), "{p}"); }
    }
    #[test] fn pkce_s256() { let (v, c) = pkce_pair(); assert_eq!(v.len(), 64); assert_eq!(c, base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(Sha256::digest(v.as_bytes()))); }
    #[test] fn authorize_has_pkce_and_scopes() {
        let u = authorize_url(spec("salesforce").unwrap(), "cid", "https://app/cb", "st8", "chal");
        assert!(u.contains("code_challenge=chal") && u.contains("code_challenge_method=S256") && u.contains("scope=api+refresh_token") && u.contains("state=st8"));
        let s = authorize_url(spec("slack").unwrap(), "cid", "https://app/cb", "s", "c"); assert!(s.contains("scope=chat%3Awrite%2Cchannels%3Aread"));
    }
    #[test] fn placeholders() {
        assert_eq!(api_base(spec("salesforce").unwrap(), &json!({"instance_url": "https://acme.my.salesforce.com"})), "https://acme.my.salesforce.com");
        assert_eq!(api_base(spec("zoho").unwrap(), &json!({"api_domain": "https://www.zohoapis.eu"})), "https://www.zohoapis.eu");
        assert_eq!(api_base(spec("pipedrive").unwrap(), &json!({"api_domain": "acme.pipedrive.com"})), "https://acme.pipedrive.com");
    }
    #[test] fn refresh_logic() { assert!(needs_refresh(&json!({"expires_at": 100, "refresh_token": "r"}), 90)); assert!(!needs_refresh(&json!({"expires_at": 1000, "refresh_token": "r"}), 90)); assert!(!needs_refresh(&json!({"expires_at": 10}), 90)); assert_eq!(expiry(&json!({"expires_in": "3600"}), 1), Some(3601)); }
    #[test] fn retry_policy() { assert_eq!(retry_after(429, Some("3"), 1), Some(Duration::from_secs(3))); assert_eq!(retry_after(503, None, 2), Some(Duration::from_secs(4))); assert_eq!(retry_after(400, None, 1), None); assert_eq!(retry_after(429, Some("999"), 1), Some(Duration::from_secs(30))); }
    #[test] fn limiter() { let l = ConnLimiter::new(2); assert!(l.check("a")); assert!(l.check("a")); assert!(!l.check("a")); assert!(l.check("b")); }
    #[test] fn slack_sig() {
        let body = b"token=x&type=event"; let ts = "1700000000";
        let sig = format!("v0={}", hex::encode(hmac_bytes(b"s3cr3t", format!("v0:{ts}:token=x&type=event").as_bytes())));
        assert!(verify_slack("s3cr3t", ts, body, &sig, 1700000100).is_ok());
        assert_eq!(verify_slack("s3cr3t", ts, body, &sig, 1700001000), Err("stale timestamp (replay window 5 min)"));
        assert!(verify_slack("other", ts, body, &sig, 1700000100).is_err());
        assert!(verify_slack("s3cr3t", ts, b"tampered", &sig, 1700000100).is_err());
    }
    #[test] fn hubspot_sig() {
        let ts = "1700000000000"; let body = br#"[{"objectId":1}]"#;
        let mut msg = b"POSThttps://app/api/v1/integration-hooks/hubspot/x".to_vec(); msg.extend_from_slice(body); msg.extend_from_slice(ts.as_bytes());
        let sig = base64::engine::general_purpose::STANDARD.encode(hmac_bytes(b"cs", &msg));
        assert!(verify_hubspot_v3("cs", "POST", "https://app/api/v1/integration-hooks/hubspot/x", body, ts, &sig, 1700000010).is_ok());
        assert!(verify_hubspot_v3("cs", "POST", "https://app/api/v1/integration-hooks/hubspot/y", body, ts, &sig, 1700000010).is_err());
        assert!(verify_hubspot_v3("cs", "POST", "https://app/api/v1/integration-hooks/hubspot/x", body, ts, &sig, 1700009999).is_err());
    }
    #[test] fn dropbox_sig() { let s = hex::encode(hmac_bytes(b"k", b"{}")); assert!(verify_dropbox("k", b"{}", &s).is_ok()); assert!(verify_dropbox("k", b"{ }", &s).is_err()); }
    #[test] fn contact_mapping() {
        let hs = json!({"id": "51", "properties": {"email": "A@X.io", "firstname": "Ann", "lastname": "Lee", "phone": "1", "jobtitle": "CFO"}});
        let m = map_contact("hubspot", &hs, &json!({})).unwrap(); assert_eq!(m["email"], "a@x.io"); assert_eq!(m["title"], "CFO"); assert_eq!(m["external_id"], "51");
        let pd = json!({"id": 7, "first_name": "Bo", "last_name": "K", "email": [{"value": "x@y.z", "primary": false}, {"value": "bo@k.io", "primary": true}], "phone": [{"value": "+353"}]});
        assert_eq!(map_contact("pipedrive", &pd, &json!({})).unwrap()["email"], "bo@k.io");
        let sf = json!({"Id": "003", "Email": "c@d.ef", "FirstName": "C", "Custom_Title__c": "VP"});
        assert_eq!(map_contact("salesforce", &sf, &json!({"title": "Custom_Title__c"})).unwrap()["title"], "VP");
        assert!(map_contact("zoho", &json!({"id": "1"}), &json!({})).is_none());
    }
    #[test] fn paging() {
        assert_eq!(next_page("hubspot", &json!({"paging": {"next": {"after": "100"}}})).as_deref(), Some("100"));
        assert_eq!(next_page("pipedrive", &json!({"additional_data": {"pagination": {"more_items_in_collection": true, "next_start": 100}}})).as_deref(), Some("100"));
        assert_eq!(next_page("salesforce", &json!({"done": true})), None);
    }
    #[test] fn teams_hosts() { assert!(teams_url_ok("https://acme.webhook.office.com/webhookb2/x")); assert!(teams_url_ok("https://prod-01.westeurope.logic.azure.com/workflows/x")); assert!(!teams_url_ok("https://evil.example/office.com")); assert!(!teams_url_ok("http://acme.webhook.office.com/x")); }
}
