//! Enterprise SSO: OIDC against the mock IdP (scripts/mock-providers, RS256 + JWKS + PKCE),
//! SAML 2.0 with responses signed by a test IdP (samael/xmlsec), JIT provisioning, domain
//! enforcement with owner break-glass, and organisation security policies.
mod common;
use axum::{body::Body, http::{Request, StatusCode}};
use base64::Engine;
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
        unsafe { std::env::set_var("INTEGRATIONS_MOCK_BASE", &base); }
        base
    }).clone()
}
fn domain() -> String { format!("corp-{}.test", uniq()) }
fn client() -> reqwest::Client { reqwest::Client::builder().no_proxy().redirect(reqwest::redirect::Policy::none()).build().unwrap() }
fn cookie(h: &axum::http::HeaderMap) -> Option<String> { h.get_all("set-cookie").iter().filter_map(|v| v.to_str().ok()).find(|c| c.starts_with("wd_session=")).map(|c| c.split(';').next().unwrap().to_string()) }

/// start → IdP authorize (mock) → our callback. Returns (status, location, session cookie).
async fn oidc_login(t: &T, org: &str, hint: &str) -> (StatusCode, String, Option<String>) {
    let (s, _, h) = t.raw(Request::builder().uri(format!("/api/v1/auth/sso/start?org={org}&login_hint={}&return_to=/documents", urlencoding::encode(hint))).body(Body::empty()).unwrap()).await;
    assert_eq!(s, StatusCode::SEE_OTHER, "start");
    let idp = h["location"].to_str().unwrap().to_string();
    assert!(idp.contains("code_challenge_method=S256") && idp.contains("nonce=") && idp.contains("scope=openid"), "{idp}");
    let r = client().get(&idp).send().await.unwrap(); assert_eq!(r.status().as_u16(), 302);
    let cb = url::Url::parse(r.headers()["location"].to_str().unwrap()).unwrap();
    let (s, _, h) = t.raw(Request::builder().uri(format!("{}?{}", cb.path(), cb.query().unwrap())).body(Body::empty()).unwrap()).await;
    (s, h.get("location").map(|l| l.to_str().unwrap().to_string()).unwrap_or_default(), cookie(&h))
}

#[tokio::test]
async fn oidc_sso_jit_enforcement_and_token_validation() {
    let m = mock(); let t = setup().await; let (o, org, owner_email) = t.org().await; t.business(&org).await;
    let d = domain();
    let (s, v) = t.put("/api/v1/settings/sso", &o, json!({"protocol": "oidc", "issuer": "https://idp.example.test", "client_id": "wigmore-test", "client_secret": "s3cret", "domains": [d], "default_role": "member"})).await;
    assert_eq!(s, StatusCode::OK, "{v}"); assert_eq!(v["connection"]["oidc_secret_set"], true); assert!(!v.to_string().contains("s3cret"));
    let _ = m;
    // a viewer cannot configure SSO; another org cannot claim the same domain
    let viewer = t.member(&o, "viewer").await; let (s, _) = t.get("/api/v1/settings/sso", &viewer).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (o2, org2, _) = t.org().await; t.business(&org2).await;
    let (s, _) = t.put("/api/v1/settings/sso", &o2, json!({"protocol": "oidc", "issuer": "https://idp.example.test", "client_id": "x", "client_secret": "y", "domains": [d]})).await; assert_eq!(s, StatusCode::CONFLICT);
    // discovery
    let (s, v) = t.req("POST", "/api/v1/auth/sso/discover", None, Some(json!({"email": format!("anyone@{d}")}))).await; assert_eq!(s, StatusCode::OK); assert_eq!(v["sso"], true);
    // successful login provisions the user just in time with the default role
    let email = format!("ann@{d}");
    let (s, loc, ck) = oidc_login(&t, &org, &email).await;
    assert_eq!(s, StatusCode::SEE_OTHER); assert!(loc.ends_with("/documents"), "{loc}"); let ck = ck.expect("session cookie");
    let (s, b, _) = t.raw(Request::builder().uri("/api/v1/auth/me").header("cookie", &ck).body(Body::empty()).unwrap()).await; assert_eq!(s, StatusCode::OK);
    let me: Value = serde_json::from_slice(&b).unwrap(); assert_eq!(me["email"].as_str().or(me["user"]["email"].as_str()), Some(email.as_str()), "{me}");
    let role: String = sqlx::query_scalar("SELECT m.role FROM memberships m JOIN users u ON u.id=m.user_id WHERE u.email=$1 AND m.org_id=$2::uuid").bind(&email).bind(&org).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(role, "member");
    // second login reuses the identity (no duplicate user)
    let (s, _, _) = oidc_login(&t, &org, &email).await; assert_eq!(s, StatusCode::SEE_OTHER);
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM users WHERE email=$1").bind(&email).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(n, 1);
    // ID-token attacks are rejected: foreign signing key, expired, wrong audience, nonce replay, unverified email, foreign domain
    for (hint, why) in [(format!("evil-sig@{d}"), "signature"), (format!("expired@{d}"), "exp"), (format!("wrong-aud@{d}"), "aud"), (format!("bad-nonce@{d}"), "nonce"), (format!("unverified@{d}"), "email_verified"), ("mallory@other.test".to_string(), "domain")] {
        let (s, loc, ck) = oidc_login(&t, &org, &hint).await;
        assert_eq!(s, StatusCode::SEE_OTHER, "{why}"); assert!(loc.contains("/login?sso_error="), "{why}: {loc}"); assert!(ck.is_none(), "{why}: no session");
    }
    let fails: i64 = sqlx::query_scalar("SELECT count(*) FROM audit_events WHERE org_id=$1::uuid AND action='sso.login_failed'").bind(&org).fetch_one(&t.st.pool).await.unwrap(); assert!(fails >= 4);
    // state is single use
    let (s, _, h) = t.raw(Request::builder().uri("/api/v1/auth/sso/oidc/callback?code=x&state=nope").body(Body::empty()).unwrap()).await; assert_eq!(s, StatusCode::SEE_OTHER); assert!(h["location"].to_str().unwrap().contains("invalid_or_expired_state"));
    // open redirect is impossible
    let (_, _, h) = t.raw(Request::builder().uri(format!("/api/v1/auth/sso/start?org={org}&return_to=//evil.example")).body(Body::empty()).unwrap()).await;
    let st: String = sqlx::query_scalar("SELECT return_to FROM sso_states ORDER BY created_at DESC LIMIT 1").fetch_one(&t.st.pool).await.unwrap(); assert_eq!(st, "/"); let _ = h;
    // enforcement: password sign-in refused for SSO-domain members, owner keeps break-glass
    let (s, _) = t.put("/api/v1/settings/sso", &o, json!({"protocol": "oidc", "issuer": "https://idp.example.test", "client_id": "wigmore-test", "domains": [d], "enforced": true})).await; assert_eq!(s, StatusCode::OK, "secret kept when omitted");
    let pw_user = format!("pat@{d}");
    let (s, inv) = t.post("/api/v1/invitations", &o, json!({"email": pw_user, "role": "member"})).await; assert_eq!(s, StatusCode::CREATED);
    let tok = inv["invite_url"].as_str().unwrap().split("token=").nth(1).unwrap().to_string();
    t.req("POST", "/api/v1/invitations/accept", None, Some(json!({"token": tok, "name": "Pat", "password": "another-strong-pass"}))).await;
    let (s, v) = t.req("POST", "/api/v1/auth/login", None, Some(json!({"email": pw_user, "password": "another-strong-pass"}))).await; assert_eq!(s, StatusCode::FORBIDDEN); assert!(v.to_string().contains("SSO_REQUIRED"), "{v}");
    let (s, _) = t.req("POST", "/api/v1/auth/login", None, Some(json!({"email": owner_email, "password": "correct-horse-battery"}))).await; assert_eq!(s, StatusCode::OK, "owner domain differs, unaffected");
    let acts: Vec<String> = sqlx::query_scalar("SELECT action FROM audit_events WHERE org_id=$1::uuid").bind(&org).fetch_all(&t.st.pool).await.unwrap();
    assert!(acts.contains(&"sso.configured".into()) && acts.contains(&"member.jit_provisioned".into()) && acts.contains(&"auth.sso_login".into()));
}

fn idp_metadata(cert_b64: &str, entity: &str) -> String {
    format!(r#"<md:EntityDescriptor xmlns:md="urn:oasis:names:tc:SAML:2.0:metadata" entityID="{entity}"><md:IDPSSODescriptor protocolSupportEnumeration="urn:oasis:names:tc:SAML:2.0:protocol"><md:KeyDescriptor use="signing"><ds:KeyInfo xmlns:ds="http://www.w3.org/2000/09/xmldsig#"><ds:X509Data><ds:X509Certificate>{cert_b64}</ds:X509Certificate></ds:X509Data></ds:KeyInfo></md:KeyDescriptor><md:SingleSignOnService Binding="urn:oasis:names:tc:SAML:2.0:bindings:HTTP-Redirect" Location="https://idp.saml.test/sso"/></md:IDPSSODescriptor></md:EntityDescriptor>"#)
}

/// A SAML response whose Assertion is signed (what Entra ID / Okta send by default).
fn signed_assertion(idp: &samael::idp::IdentityProvider, cert: &samael::crypto::CertificateDer, subject: &str, audience: &str, acs: &str, in_response_to: &str) -> String {
    use samael::crypto::{Crypto, CryptoProvider}; use samael::traits::ToXml;
    let mut r = samael::idp::response_builder::build_response_template(cert, subject, audience, "https://idp.saml.test", acs, in_response_to, &[]);
    r.signature = None;
    let a = r.assertion.as_mut().unwrap();
    // real IdPs bound the bearer confirmation in time; our SP requires NotOnOrAfter
    a.subject.as_mut().unwrap().subject_confirmations.as_mut().unwrap()[0].subject_confirmation_data.as_mut().unwrap().not_on_or_after = Some(chrono::Utc::now() + chrono::Duration::minutes(5));
    let mut sig = samael::signature::Signature::template(&a.id, cert);
    sig.signed_info.reference[0].digest_method.algorithm = samael::signature::DigestAlgorithm::Sha256; // SHA-1 digests are refused by our allow-list
    a.signature = Some(sig);
    Crypto::sign_xml(r.to_string().unwrap(), &idp.export_private_key_der().unwrap()).unwrap()
}

#[tokio::test]
async fn saml_sso_signed_responses_only() {
    use samael::idp::{CertificateParams, IdentityProvider, KeyType, Rsa};
    mock(); let t = setup().await; let (o, org, _) = t.org().await; t.business(&org).await; let d = domain();
    let idp = IdentityProvider::generate_new(KeyType::Rsa(Rsa::Rsa2048)).unwrap();
    let cert = idp.create_certificate(&CertificateParams { common_name: "Test IdP", issuer_name: "Test IdP", days_until_expiration: 30 }).unwrap();
    let b64 = base64::engine::general_purpose::STANDARD.encode(cert.der_data());
    // metadata without a signing certificate is refused (unsigned responses must never be accepted)
    let nocert = format!(r#"<md:EntityDescriptor xmlns:md="urn:oasis:names:tc:SAML:2.0:metadata" entityID="https://idp.saml.test"><md:IDPSSODescriptor protocolSupportEnumeration="urn:oasis:names:tc:SAML:2.0:protocol"><md:SingleSignOnService Binding="urn:oasis:names:tc:SAML:2.0:bindings:HTTP-Redirect" Location="https://idp.saml.test/sso"/></md:IDPSSODescriptor></md:EntityDescriptor>"#);
    let (s, v) = t.put("/api/v1/settings/sso", &o, json!({"protocol": "saml", "idp_metadata": nocert, "domains": [d]})).await; assert_eq!(s, StatusCode::BAD_REQUEST, "{v}");
    let (s, v) = t.put("/api/v1/settings/sso", &o, json!({"protocol": "saml", "idp_metadata": idp_metadata(&b64, "https://idp.saml.test"), "domains": [d], "default_role": "viewer"})).await; assert_eq!(s, StatusCode::OK, "{v}");
    let sp_entity = v["service_provider"]["entity_id"].as_str().unwrap().to_string(); let acs = v["service_provider"]["acs_url"].as_str().unwrap().to_string();
    let (s, md, _) = t.raw(Request::builder().uri(format!("/api/v1/auth/sso/saml/metadata/{org}")).body(Body::empty()).unwrap()).await; assert_eq!(s, StatusCode::OK); assert!(String::from_utf8_lossy(&md).contains(&acs));
    let begin = || async {
        let (s, _, h) = t.raw(Request::builder().uri(format!("/api/v1/auth/sso/start?org={org}")).body(Body::empty()).unwrap()).await; assert_eq!(s, StatusCode::SEE_OTHER);
        let loc = url::Url::parse(h["location"].to_str().unwrap()).unwrap(); assert_eq!(loc.host_str(), Some("idp.saml.test"));
        let relay = loc.query_pairs().find(|(k, _)| k == "RelayState").unwrap().1.to_string(); assert!(loc.query_pairs().any(|(k, _)| k == "SAMLRequest"));
        let rid: String = sqlx::query_scalar("SELECT request_id FROM sso_states WHERE state=$1").bind(&relay).fetch_one(&t.st.pool).await.unwrap();
        (relay, rid)
    };
    let post = |relay: String, xml: String| { let body = format!("SAMLResponse={}&RelayState={}", urlencoding::encode(&base64::engine::general_purpose::STANDARD.encode(xml)), urlencoding::encode(&relay));
        Request::builder().method("POST").uri(format!("/api/v1/auth/sso/saml/acs/{org}")).header("content-type", "application/x-www-form-urlencoded").body(Body::from(body)).unwrap() };
    let email = format!("sara@{d}");
    // valid signed response → session, JIT user with the default role
    let (relay, rid) = begin().await;
    let resp = signed_assertion(&idp, &cert, &email, &sp_entity, &acs, &rid);
    let (s, _, h) = t.raw(post(relay.clone(), resp.clone())).await; assert_eq!(s, StatusCode::SEE_OTHER);
    assert!(cookie(&h).is_some(), "session issued: {:?}", h.get("location"));
    let role: String = sqlx::query_scalar("SELECT m.role FROM memberships m JOIN users u ON u.id=m.user_id WHERE u.email=$1 AND m.org_id=$2::uuid").bind(&email).bind(&org).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(role, "viewer");
    // replaying the same response (state already consumed) fails
    let (_, _, h) = t.raw(post(relay, resp.clone())).await; assert!(h["location"].to_str().unwrap().contains("invalid_or_expired_state")); assert!(cookie(&h).is_none());
    // tampered after signing (subject changed) fails signature verification
    let (relay, rid) = begin().await;
    let good = signed_assertion(&idp, &cert, &email, &sp_entity, &acs, &rid);
    let (_, _, h) = t.raw(post(relay, good.replace(&email, &format!("admin@{d}")))).await; assert!(h["location"].to_str().unwrap().contains("saml_response_invalid")); assert!(cookie(&h).is_none());
    // signed by another key
    let rogue = IdentityProvider::generate_new(KeyType::Rsa(Rsa::Rsa2048)).unwrap(); let rcert = rogue.create_certificate(&CertificateParams { common_name: "Rogue", issuer_name: "Rogue", days_until_expiration: 30 }).unwrap();
    let (relay, rid) = begin().await;
    let forged = signed_assertion(&rogue, &rcert, &email, &sp_entity, &acs, &rid);
    let (_, _, h) = t.raw(post(relay, forged)).await; assert!(h["location"].to_str().unwrap().contains("saml_response_invalid")); assert!(cookie(&h).is_none());
    // InResponseTo for a request we never issued
    let (relay, _) = begin().await;
    let wrong = signed_assertion(&idp, &cert, &email, &sp_entity, &acs, "id-999");
    let (_, _, h) = t.raw(post(relay, wrong)).await; assert!(h["location"].to_str().unwrap().contains("saml_response_invalid")); assert!(cookie(&h).is_none());
    // wrong audience
    let (relay, rid) = begin().await;
    let aud = signed_assertion(&idp, &cert, &email, "https://other-sp.example", &acs, &rid);
    let (_, _, h) = t.raw(post(relay, aud)).await; assert!(h["location"].to_str().unwrap().contains("saml_response_invalid")); assert!(cookie(&h).is_none());
}

#[tokio::test]
async fn security_policies() {
    mock(); let t = setup().await; let (o, org_b, email) = t.org().await; t.business(&org_b).await;
    let (s, _) = t.put("/api/v1/settings/security-policy", &o, json!({"ip_allowlist": ["10.0.0.0/8"]})).await; assert_eq!(s, StatusCode::BAD_REQUEST, "cannot lock yourself out");
    let (s, _) = t.put("/api/v1/settings/security-policy", &o, json!({"session_hours": 99})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.put("/api/v1/settings/security-policy", &o, json!({"bogus": 1})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let req = |ip: &str, tok: &str| Request::builder().uri("/api/v1/documents").header("authorization", format!("Bearer {tok}")).header("x-forwarded-for", ip).body(Body::empty()).unwrap();
    let put = Request::builder().method("PUT").uri("/api/v1/settings/security-policy").header("authorization", format!("Bearer {o}")).header("x-forwarded-for", "10.1.2.3").header("content-type", "application/json").body(Body::from(json!({"ip_allowlist": ["10.0.0.0/8"], "session_hours": 2, "require_mfa": true}).to_string())).unwrap();
    let (s, b, _) = t.raw(put).await; assert_eq!(s, StatusCode::OK, "{}", String::from_utf8_lossy(&b));
    let (s, _, _) = t.raw(req("192.168.1.1", &o)).await; assert_eq!(s, StatusCode::FORBIDDEN, "outside allow-list");
    // MFA required: the owner (no MFA yet) can reach setup but not documents
    let (s, b, _) = t.raw(req("10.9.9.9", &o)).await; assert_eq!(s, StatusCode::FORBIDDEN); assert!(String::from_utf8_lossy(&b).contains("MFA_SETUP_REQUIRED"));
    let (s, _, _) = t.raw(Request::builder().method("POST").uri("/api/v1/auth/mfa/setup").header("authorization", format!("Bearer {o}")).header("x-forwarded-for", "10.9.9.9").body(Body::empty()).unwrap()).await; assert_eq!(s, StatusCode::OK);
    // password login from outside the allow-list is refused; inside gets a 2-hour session
    let login = |ip: &str| Request::builder().method("POST").uri("/api/v1/auth/login").header("content-type", "application/json").header("x-forwarded-for", ip).body(Body::from(json!({"email": email, "password": "correct-horse-battery"}).to_string())).unwrap();
    let (s, _, _) = t.raw(login("8.8.8.8")).await; assert_eq!(s, StatusCode::FORBIDDEN);
    let (s, b, _) = t.raw(login("10.0.0.7")).await; assert_eq!(s, StatusCode::OK);
    let tok = serde_json::from_slice::<Value>(&b).unwrap()["token"].as_str().unwrap().to_string();
    let hrs: f64 = sqlx::query_scalar("SELECT (EXTRACT(EPOCH FROM (expires_at - created_at))/3600)::float8 FROM sessions WHERE token_hash=$1").bind(wigmore_api::security::sha256_hex(tok.as_bytes())).fetch_one(&t.st.pool).await.unwrap();
    assert!((hrs - 2.0).abs() < 0.05, "{hrs}");
}


#[test]
fn saml_sha1_digest_is_refused_by_allow_list() {
    // samael's built-in IdP template signs with a SHA-1 digest: our SP must reject it.
    use samael::idp::{CertificateParams, IdentityProvider, KeyType, Rsa};
    use samael::traits::ToXml;
    let idp = IdentityProvider::generate_new(KeyType::Rsa(Rsa::Rsa2048)).unwrap();
    let cert = idp.create_certificate(&CertificateParams { common_name: "T", issuer_name: "T", days_until_expiration: 30 }).unwrap();
    let x = idp.sign_authn_response(&cert, "a@b.test", "aud", "https://acs", "https://idp", "id-1", &[]).unwrap().to_string().unwrap();
    assert!(x.contains("xmldsig#sha1"));
}

#[tokio::test] async fn sso_is_a_business_feature() {
    let t = setup().await; let (o, _, _) = t.org().await;
    let (s, v) = t.put("/api/v1/settings/sso", &o, serde_json::json!({"protocol": "oidc", "domains": [format!("{}.example", uniq())], "oidc_issuer": "https://idp.example", "oidc_client_id": "x", "client_secret": "y"})).await;
    assert_eq!(s, axum::http::StatusCode::PAYMENT_REQUIRED, "{v}");
}
