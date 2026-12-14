//! Enterprise single sign-on and organisation security policies.
//!
//! * OIDC: authorization-code flow with PKCE (S256), `state` and `nonce`; the ID token's RS256/ES256
//!   signature is verified against the issuer's JWKS, and `iss`, `aud`, `exp` (60 s leeway) and
//!   `nonce` are checked; `email_verified` must be true.
//! * SAML 2.0: SP-initiated, HTTP-Redirect AuthnRequest, HTTP-POST ACS. Responses must be signed
//!   by a certificate in the configured IdP metadata (unsigned responses are rejected: a
//!   connection without an IdP signing certificate cannot be saved), algorithms limited to
//!   RSA-SHA256/384/512 and ECDSA-SHA256, `InResponseTo` must match a request we issued
//!   (single use), audience must be our SP entity id, conditions are time-checked.
//!   XML signature verification is done by xmlsec via the `samael` crate (no custom crypto).
//! * JIT provisioning, domain-based discovery, optional enforcement (password sign-in refused
//!   for members of an enforced domain; owners keep password + MFA as break-glass).
//! * Policies: MFA required for password sign-in, session length, IP allow-list (CIDR).
use super::*;
use crate::{audit, auth::{client_ip, Auth}, connectors as cx, security::*};
use axum::{extract::{Path, Query, State}, http::{header, HeaderMap, StatusCode}, response::{IntoResponse, Redirect, Response}, routing::{get, post}, Form};
use std::collections::HashMap;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/settings/sso", get(get_sso).put(put_sso).delete(delete_sso))
        .route("/settings/security-policy", get(get_policy).put(put_policy))
        .route("/auth/sso/discover", post(discover))
        .route("/auth/sso/start", get(start))
        .route("/auth/sso/oidc/callback", get(oidc_callback))
        .route("/auth/sso/saml/acs/{org}", post(saml_acs))
        .route("/auth/sso/saml/metadata/{org}", get(sp_metadata))
}

fn app_url(st: &AppState) -> String { st.cfg.public_app_url.trim_end_matches('/').to_string() }
fn api_base(st: &AppState) -> String { std::env::var("PUBLIC_API_URL").unwrap_or_else(|_| app_url(st)) }
fn sp_entity_id(st: &AppState, org: Uuid) -> String { format!("{}/api/v1/auth/sso/saml/metadata/{org}", api_base(st)) }
fn acs_url(st: &AppState, org: Uuid) -> String { format!("{}/api/v1/auth/sso/saml/acs/{org}", api_base(st)) }
fn oidc_redirect(st: &AppState) -> String { format!("{}/api/v1/auth/sso/oidc/callback", api_base(st)) }

fn valid_domain(d: &str) -> bool { let re = regex::Regex::new(r"^[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?(\.[a-z0-9]([a-z0-9-]{0,61}[a-z0-9])?)+$").unwrap(); re.is_match(d) && d.len() <= 253 }
fn email_domain(e: &str) -> Option<String> { e.rsplit_once('@').map(|(_, d)| d.to_lowercase()) }

// ───────────── configuration ─────────────

async fn get_sso(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("settings")?;
    let v: Option<Value> = sqlx::query_scalar(&one_sql("SELECT id, protocol, domains, enforced, jit_provisioning, default_role, oidc_issuer, oidc_client_id, (oidc_client_secret_enc IS NOT NULL) AS oidc_secret_set, saml_idp_entity_id, (saml_idp_metadata IS NOT NULL) AS saml_metadata_set, last_login_at, updated_at FROM sso_connections WHERE org_id=$1")).bind(a.org_id).fetch_optional(&st.pool).await?;
    Ok(Json(json!({"connection": v, "service_provider": {"entity_id": sp_entity_id(&st, a.org_id), "acs_url": acs_url(&st, a.org_id), "metadata_url": sp_entity_id(&st, a.org_id), "oidc_redirect_uri": oidc_redirect(&st)}})))
}

async fn discovery(issuer: &str) -> AppResult<Value> {
    let url = cx::provider_url(&format!("{}/.well-known/openid-configuration", issuer.trim_end_matches('/')));
    let r = { let cl = sso_client(&url).await.map_err(AppError::BadRequest)?; cx::send(|| cl.get(&url), 2).await }.map_err(|e| AppError::BadRequest(format!("OIDC discovery failed: {e}")))?;
    if r.status != 200 { return Err(AppError::BadRequest(format!("OIDC discovery returned HTTP {}", r.status))); }
    let iss = r.body["issuer"].as_str().unwrap_or("");
    // the mock rewrites hosts, so compare the issuer the IdP reports with the configured one or its mock alias
    if iss.trim_end_matches('/') != issuer.trim_end_matches('/') && cx::provider_url(issuer).trim_end_matches('/') != iss.trim_end_matches('/') { return Err(AppError::BadRequest(format!("issuer mismatch: discovery says {iss}"))); }
    for k in ["authorization_endpoint", "token_endpoint", "jwks_uri"] { if !r.body[k].is_string() { return Err(AppError::BadRequest(format!("discovery document lacks {k}"))); } }
    Ok(r.body)
}

fn saml_sp(st: &AppState, org: Uuid, metadata: &str) -> AppResult<samael::service_provider::ServiceProvider> {
    use samael::crypto::AllowedSignatureAlgorithm as A;
    let md: samael::metadata::EntityDescriptor = metadata.parse().map_err(|e| AppError::BadRequest(format!("IdP metadata is not valid SAML metadata: {e}")))?;
    samael::service_provider::ServiceProviderBuilder::default()
        .entity_id(sp_entity_id(st, org)).acs_url(acs_url(st, org)).metadata_url(sp_entity_id(st, org)).idp_metadata(md)
        .allow_idp_initiated(false).allowed_signature_algorithms(vec![A::RsaSha256, A::RsaSha384, A::RsaSha512, A::EcdsaSha256])
        .build().map_err(|e| AppError::BadRequest(format!("SAML configuration: {e}")))
}

async fn put_sso(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("settings")?;
    super::check_feature(&st.pool, a.org_id, "sso").await?;
    let protocol = req_s(&b, "protocol")?;
    let domains: Vec<String> = b["domains"].as_array().map(|x| x.iter().filter_map(|d| d.as_str().map(|s| s.trim().to_lowercase())).collect()).unwrap_or_default();
    if domains.is_empty() || domains.len() > 20 || !domains.iter().all(|d| valid_domain(d)) { return Err(AppError::BadRequest("provide 1–20 valid email domains (e.g. acme.com)".into())); }
    let taken: Option<String> = sqlx::query_scalar("SELECT d FROM sso_connections, unnest(domains) d WHERE org_id<>$1 AND d = ANY($2) LIMIT 1").bind(a.org_id).bind(&domains).fetch_optional(&st.pool).await?;
    if let Some(d) = taken { return Err(AppError::Conflict(format!("{d} is already claimed by another organisation"))); }
    let role = s(&b, "default_role").unwrap_or_else(|| "member".into());
    if !["admin", "manager", "member", "viewer"].contains(&role.as_str()) { return Err(AppError::BadRequest("default_role must be admin, manager, member or viewer".into())); }
    let enforced = b["enforced"].as_bool().unwrap_or(false); let jit = b["jit_provisioning"].as_bool().unwrap_or(true);
    let existing_secret: Option<Option<String>> = sqlx::query_scalar("SELECT oidc_client_secret_enc FROM sso_connections WHERE org_id=$1").bind(a.org_id).fetch_optional(&st.pool).await?;
    match protocol.as_str() {
        "oidc" => {
            let issuer = req_s(&b, "issuer")?;
            let u = url::Url::parse(&issuer).map_err(|_| AppError::BadRequest("issuer must be a URL".into()))?;
            if u.scheme() != "https" && (crate::is_production() || cx::mock_base().is_none()) { return Err(AppError::BadRequest("issuer must use https".into())); }
            discovery(&issuer).await?;
            let secret = match s(&b, "client_secret").filter(|x| !x.is_empty()) { Some(x) => Some(super::integrations::encrypt(&st, &x)), None => existing_secret.flatten() };
            if secret.is_none() { return Err(AppError::BadRequest("client_secret is required".into())); }
            sqlx::query("INSERT INTO sso_connections (org_id, protocol, domains, enforced, jit_provisioning, default_role, oidc_issuer, oidc_client_id, oidc_client_secret_enc, saml_idp_metadata, saml_idp_entity_id) VALUES ($1,'oidc',$2,$3,$4,$5,$6,$7,$8,NULL,NULL)
                         ON CONFLICT (org_id) DO UPDATE SET protocol='oidc', domains=$2, enforced=$3, jit_provisioning=$4, default_role=$5, oidc_issuer=$6, oidc_client_id=$7, oidc_client_secret_enc=$8, saml_idp_metadata=NULL, saml_idp_entity_id=NULL, updated_at=now()")
                .bind(a.org_id).bind(&domains).bind(enforced).bind(jit).bind(&role).bind(issuer.trim_end_matches('/')).bind(req_s(&b, "client_id")?).bind(secret).execute(&st.pool).await?;
        }
        "saml" => {
            let md = req_s(&b, "idp_metadata")?;
            if md.len() > 200_000 { return Err(AppError::BadRequest("metadata too large".into())); }
            let eid = {
                let sp = saml_sp(&st, a.org_id, &md)?;
                let certs = sp.idp_signing_certs().map_err(|e| AppError::BadRequest(format!("IdP certificates: {e}")))?;
                if certs.map(|c| c.is_empty()).unwrap_or(true) { return Err(AppError::BadRequest("IdP metadata has no signing certificate; unsigned SAML responses are never accepted".into())); }
                if sp.sso_binding_location("urn:oasis:names:tc:SAML:2.0:bindings:HTTP-Redirect").is_none() { return Err(AppError::BadRequest("IdP metadata has no HTTP-Redirect SingleSignOnService".into())); }
                sp.idp_metadata.entity_id.clone()
            };
            sqlx::query("INSERT INTO sso_connections (org_id, protocol, domains, enforced, jit_provisioning, default_role, saml_idp_metadata, saml_idp_entity_id) VALUES ($1,'saml',$2,$3,$4,$5,$6,$7)
                         ON CONFLICT (org_id) DO UPDATE SET protocol='saml', domains=$2, enforced=$3, jit_provisioning=$4, default_role=$5, saml_idp_metadata=$6, saml_idp_entity_id=$7, oidc_issuer=NULL, oidc_client_id=NULL, oidc_client_secret_enc=NULL, updated_at=now()")
                .bind(a.org_id).bind(&domains).bind(enforced).bind(jit).bind(&role).bind(&md).bind(eid).execute(&st.pool).await?;
        }
        _ => return Err(AppError::BadRequest("protocol must be oidc or saml".into())),
    }
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "sso.configured", json!({"protocol": protocol, "domains": domains, "enforced": enforced, "jit": jit, "default_role": role})).await?;
    get_sso(State(st), a).await
}

async fn delete_sso(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("settings")?;
    sqlx::query("DELETE FROM sso_connections WHERE org_id=$1").bind(a.org_id).execute(&st.pool).await?;
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "sso.removed", json!({})).await?;
    Ok(Json(json!({"ok": true})))
}

/// Which organisation (if any) owns this email domain, and whether SSO is enforced there.
pub async fn connection_for_email(st: &AppState, email: &str) -> AppResult<Option<(Uuid, bool)>> {
    let Some(d) = email_domain(email) else { return Ok(None) };
    Ok(sqlx::query_as("SELECT org_id, enforced FROM sso_connections WHERE $1 = ANY(domains)").bind(d).fetch_optional(&st.pool).await?)
}

async fn discover(State(st): State<AppState>, headers: HeaderMap, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    if !st.public_limiter.check(&format!("sso-discover:{}", client_ip(&headers))) { return Err(AppError::RateLimited); }
    let email = req_s(&b, "email")?.to_lowercase();
    Ok(Json(match connection_for_email(&st, &email).await? {
        Some((org, enforced)) => json!({"sso": true, "enforced": enforced, "start_url": format!("/api/v1/auth/sso/start?org={org}&login_hint={}", urlencoding::encode(&email))}),
        None => json!({"sso": false}),
    }))
}

#[derive(serde::Deserialize)]
struct StartQ { org: Uuid, login_hint: Option<String>, return_to: Option<String> }

async fn start(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<StartQ>) -> AppResult<Redirect> {
    if !st.public_limiter.check(&format!("sso-start:{}", client_ip(&headers))) { return Err(AppError::RateLimited); }
    let row: Option<(String, Option<String>, Option<String>, Option<String>)> = sqlx::query_as("SELECT protocol, oidc_issuer, oidc_client_id, saml_idp_metadata FROM sso_connections WHERE org_id=$1").bind(q.org).fetch_optional(&st.pool).await?;
    let (protocol, issuer, client_id, md) = row.ok_or(AppError::NotFound)?;
    // only same-site relative paths may be used as the post-login destination (no open redirect)
    let return_to = q.return_to.filter(|r| r.starts_with('/') && !r.starts_with("//") && !r.contains('\\')).unwrap_or_else(|| "/".into());
    let state = random_token(32);
    sqlx::query("DELETE FROM sso_states WHERE created_at < now() - interval '10 minutes'").execute(&st.pool).await?;
    if protocol == "oidc" {
        let issuer = issuer.unwrap_or_default(); let disco = discovery(&issuer).await?;
        let (verifier, challenge) = cx::pkce_pair(); let nonce = random_token(24);
        sqlx::query("INSERT INTO sso_states (state, org_id, protocol, nonce, code_verifier_enc, return_to) VALUES ($1,$2,'oidc',$3,$4,$5)").bind(&state).bind(q.org).bind(&nonce).bind(super::integrations::encrypt(&st, &verifier)).bind(&return_to).execute(&st.pool).await?;
        let mut u = url::Url::parse(disco["authorization_endpoint"].as_str().unwrap()).map_err(|_| AppError::BadRequest("bad authorization_endpoint".into()))?;
        u.query_pairs_mut().append_pair("response_type", "code").append_pair("client_id", &client_id.unwrap_or_default()).append_pair("redirect_uri", &oidc_redirect(&st))
            .append_pair("scope", "openid email profile").append_pair("state", &state).append_pair("nonce", &nonce).append_pair("code_challenge", &challenge).append_pair("code_challenge_method", "S256");
        if let Some(h) = q.login_hint.filter(|h| h.len() < 255) { u.query_pairs_mut().append_pair("login_hint", &h); }
        return Ok(Redirect::to(&cx::provider_url(u.as_str())));
    }
    // samael/xmlsec values are not Send: build the request synchronously before any await
    let (req_id, url) = {
        let sp = saml_sp(&st, q.org, &md.unwrap_or_default())?;
        let sso = sp.sso_binding_location("urn:oasis:names:tc:SAML:2.0:bindings:HTTP-Redirect").ok_or(AppError::BadRequest("IdP has no redirect binding".into()))?;
        let req = sp.make_authentication_request(&sso).map_err(|e| AppError::BadRequest(format!("SAML request: {e}")))?;
        let url = req.redirect(&state).map_err(|e| AppError::BadRequest(format!("SAML redirect: {e}")))?.ok_or(AppError::BadRequest("SAML redirect unavailable".into()))?;
        (req.id.clone(), url.to_string())
    };
    sqlx::query("INSERT INTO sso_states (state, org_id, protocol, request_id, return_to) VALUES ($1,$2,'saml',$3,$4)").bind(&state).bind(q.org).bind(&req_id).bind(&return_to).execute(&st.pool).await?;
    Ok(Redirect::to(&url))
}

#[derive(serde::Deserialize)]
struct OidcCb { code: Option<String>, state: Option<String>, error: Option<String> }

#[derive(serde::Deserialize)]
struct IdClaims { sub: String, email: Option<String>, email_verified: Option<bool>, name: Option<String>, nonce: Option<String> }

fn fail(st: &AppState, reason: &str) -> Response { Redirect::to(&format!("{}/login?sso_error={}", app_url(st), urlencoding::encode(reason))).into_response() }

async fn oidc_callback(State(st): State<AppState>, headers: HeaderMap, Query(q): Query<OidcCb>) -> AppResult<Response> {
    let row: Option<(Uuid, Option<String>, Option<String>, String)> = sqlx::query_as("DELETE FROM sso_states WHERE state=$1 AND protocol='oidc' AND created_at > now() - interval '10 minutes' RETURNING org_id, nonce, code_verifier_enc, return_to").bind(q.state.clone().unwrap_or_default()).fetch_optional(&st.pool).await?;
    let Some((org, nonce, venc, return_to)) = row else { return Ok(fail(&st, "invalid_or_expired_state")) };
    if let Some(e) = q.error { return Ok(fail(&st, &e)); }
    let (issuer, client_id, senc): (String, String, String) = sqlx::query_as("SELECT oidc_issuer, oidc_client_id, oidc_client_secret_enc FROM sso_connections WHERE org_id=$1 AND protocol='oidc'").bind(org).fetch_one(&st.pool).await?;
    let disco = discovery(&issuer).await?;
    let secret = super::integrations::decrypt(&st, &senc).unwrap_or_default();
    let form = [("grant_type", "authorization_code".to_string()), ("code", q.code.unwrap_or_default()), ("redirect_uri", oidc_redirect(&st)), ("client_id", client_id.clone()), ("client_secret", secret), ("code_verifier", super::integrations::decrypt(&st, &venc.unwrap_or_default()).unwrap_or_default())];
    let turl = cx::provider_url(disco["token_endpoint"].as_str().unwrap());
    let r = { let cl = sso_client(&turl).await.map_err(AppError::BadRequest)?; cx::send(|| cl.post(&turl).form(&form), 2).await }.map_err(AppError::BadRequest)?;
    let Some(idt) = r.body["id_token"].as_str().filter(|_| r.status == 200) else { audit::record_pool(&st.pool, org, None, "sso", "sso.login_failed", json!({"reason": "token exchange", "status": r.status})).await?; return Ok(fail(&st, "token_exchange_failed")) };
    let claims = match verify_id_token(idt, &disco, &issuer, &client_id).await { Ok(c) => c, Err(e) => { audit::record_pool(&st.pool, org, None, "sso", "sso.login_failed", json!({"reason": e})).await?; return Ok(fail(&st, "id_token_invalid")) } };
    if claims.nonce.as_deref() != nonce.as_deref() { audit::record_pool(&st.pool, org, None, "sso", "sso.login_failed", json!({"reason": "nonce mismatch"})).await?; return Ok(fail(&st, "id_token_invalid")); }
    if claims.email_verified != Some(true) { return Ok(fail(&st, "email_not_verified")); }
    let email = claims.email.unwrap_or_default().to_lowercase();
    finish_login(&st, &headers, org, &claims.sub, &email, claims.name.as_deref(), &return_to, "oidc").await
}

/// Verify an OIDC ID token: header alg allow-list, `kid` → JWKS key, signature, iss, aud, exp.
pub async fn verify_id_token(token: &str, disco: &Value, issuer: &str, client_id: &str) -> Result<IdClaimsPub, String> {
    use jsonwebtoken::{decode, decode_header, jwk::JwkSet, Algorithm, DecodingKey, Validation};
    let h = decode_header(token).map_err(|e| format!("header: {e}"))?;
    if !matches!(h.alg, Algorithm::RS256 | Algorithm::RS384 | Algorithm::RS512 | Algorithm::ES256 | Algorithm::PS256) { return Err(format!("algorithm {:?} not allowed", h.alg)); }
    let jurl = cx::provider_url(disco["jwks_uri"].as_str().ok_or("no jwks_uri")?);
    let r = { let cl = sso_client(&jurl).await?; cx::send(|| cl.get(&jurl), 2).await }?;
    let set: JwkSet = serde_json::from_value(r.body).map_err(|e| format!("jwks: {e}"))?;
    let jwk = match &h.kid { Some(k) => set.find(k).ok_or("unknown kid")?, None if set.keys.len() == 1 => &set.keys[0], None => return Err("token has no kid".into()) };
    let key = DecodingKey::from_jwk(jwk).map_err(|e| format!("jwk: {e}"))?;
    let mut v = Validation::new(h.alg);
    let reported_iss = disco["issuer"].as_str().unwrap_or(issuer).to_string();
    v.set_issuer(&[issuer, reported_iss.as_str()]); v.set_audience(&[client_id]); v.leeway = 60; v.set_required_spec_claims(&["exp", "iss", "aud", "sub"]);
    let d = decode::<IdClaims>(token, &key, &v).map_err(|e| format!("{e}"))?;
    Ok(IdClaimsPub { sub: d.claims.sub, email: d.claims.email, email_verified: d.claims.email_verified, name: d.claims.name, nonce: d.claims.nonce })
}
pub struct IdClaimsPub { pub sub: String, pub email: Option<String>, pub email_verified: Option<bool>, pub name: Option<String>, pub nonce: Option<String> }

#[derive(serde::Deserialize)]
struct AcsForm { #[serde(rename = "SAMLResponse")] saml_response: String, #[serde(rename = "RelayState")] relay_state: Option<String> }

async fn saml_acs(State(st): State<AppState>, headers: HeaderMap, Path(org): Path<Uuid>, Form(f): Form<AcsForm>) -> AppResult<Response> {
    if !st.public_limiter.check(&format!("sso-acs:{}", client_ip(&headers))) { return Err(AppError::RateLimited); }
    let row: Option<(Option<String>, String)> = sqlx::query_as("DELETE FROM sso_states WHERE state=$1 AND org_id=$2 AND protocol='saml' AND created_at > now() - interval '10 minutes' RETURNING request_id, return_to").bind(f.relay_state.clone().unwrap_or_default()).bind(org).fetch_optional(&st.pool).await?;
    let Some((req_id, return_to)) = row else { return Ok(fail(&st, "invalid_or_expired_state")) };
    let md: Option<String> = sqlx::query_scalar("SELECT saml_idp_metadata FROM sso_connections WHERE org_id=$1 AND protocol='saml'").bind(org).fetch_optional(&st.pool).await?.flatten();
    let md = md.ok_or(AppError::NotFound)?;
    let rid = req_id.unwrap_or_default();
    // verify synchronously (xmlsec types are not Send), keep only plain data across awaits
    let parsed: Result<(String, HashMap<String, String>), String> = (|| {
        let sp = saml_sp(&st, org, &md).map_err(|e| e.to_string())?;
        let assertion = sp.parse_base64_response(&f.saml_response, Some(&[rid.as_str()])).map_err(|e| e.to_string())?;
        let subject = assertion.subject.as_ref().and_then(|s| s.name_id.as_ref()).map(|n| n.value.clone()).unwrap_or_default();
        let attrs: HashMap<String, String> = assertion.attribute_statements.iter().flatten().flat_map(|s| s.attributes.iter()).filter_map(|a| Some((a.name.clone()?.to_lowercase(), a.values.first()?.value.clone()?))).collect();
        Ok((subject, attrs))
    })();
    let (subject, attrs) = match parsed { Ok(x) => x, Err(e) => { audit::record_pool(&st.pool, org, None, "sso", "sso.login_failed", json!({"reason": e.chars().take(300).collect::<String>(), "protocol": "saml"})).await?; return Ok(fail(&st, "saml_response_invalid")) } };
    let email = attrs.get("email").or(attrs.get("mail")).or(attrs.get("http://schemas.xmlsoap.org/ws/2005/05/identity/claims/emailaddress")).cloned().unwrap_or_else(|| subject.clone()).to_lowercase();
    let name = attrs.get("name").or(attrs.get("displayname")).cloned();
    finish_login(&st, &headers, org, &subject, &email, name.as_deref(), &return_to, "saml").await
}

/// Map the IdP identity to a user (existing identity → email match → JIT), enforce the domain,
/// create the session and return to the app.
async fn finish_login(st: &AppState, headers: &HeaderMap, org: Uuid, subject: &str, email: &str, name: Option<&str>, return_to: &str, protocol: &str) -> AppResult<Response> {
    if subject.is_empty() || !valid_email(email) { return Ok(fail(st, "missing_identity")); }
    let (domains, jit, role): (Vec<String>, bool, String) = sqlx::query_as("SELECT domains, jit_provisioning, default_role FROM sso_connections WHERE org_id=$1").bind(org).fetch_one(&st.pool).await?;
    if !email_domain(email).map(|d| domains.contains(&d)).unwrap_or(false) { audit::record_pool(&st.pool, org, None, "sso", "sso.login_failed", json!({"reason": "email domain not allowed", "email": email})).await?; return Ok(fail(st, "domain_not_allowed")); }
    let linked: Option<Uuid> = sqlx::query_scalar("SELECT user_id FROM sso_identities WHERE org_id=$1 AND subject=$2").bind(org).bind(subject).fetch_optional(&st.pool).await?;
    let uid = match linked {
        Some(u) => u,
        None => {
            let existing: Option<Uuid> = sqlx::query_scalar("SELECT id FROM users WHERE email=$1").bind(email).fetch_optional(&st.pool).await?;
            let u = match existing { Some(u) => u, None => {
                if !jit { return Ok(fail(st, "not_provisioned")); }
                // random password nobody knows: SSO-provisioned users sign in through the IdP
                sqlx::query_scalar("INSERT INTO users (email, name, password_hash) VALUES ($1,$2,$3) RETURNING id").bind(email).bind(name.unwrap_or(email.split('@').next().unwrap_or("User"))).bind(hash_password(&random_token(48))?).fetch_one(&st.pool).await?
            } };
            sqlx::query("INSERT INTO sso_identities (org_id, subject, user_id) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING").bind(org).bind(subject).bind(u).execute(&st.pool).await?;
            u
        }
    };
    let member: Option<String> = sqlx::query_scalar("SELECT role FROM memberships WHERE org_id=$1 AND user_id=$2").bind(org).bind(uid).fetch_optional(&st.pool).await?;
    if member.is_none() {
        if !jit { return Ok(fail(st, "not_provisioned")); }
        sqlx::query("INSERT INTO memberships (org_id, user_id, role) VALUES ($1,$2,$3)").bind(org).bind(uid).bind(&role).execute(&st.pool).await?;
        audit::record_pool(&st.pool, org, None, "sso", "member.jit_provisioned", json!({"email": email, "role": role, "protocol": protocol})).await?;
    }
    if !policy_ip_ok(st, org, &client_ip(headers)).await? { return Ok(fail(st, "ip_not_allowed")); }
    sqlx::query("UPDATE sso_identities SET last_login_at=now() WHERE org_id=$1 AND subject=$2").bind(org).bind(subject).execute(&st.pool).await?;
    sqlx::query("UPDATE sso_connections SET last_login_at=now() WHERE org_id=$1").bind(org).execute(&st.pool).await?;
    // IdP authentication satisfies the session's MFA requirement (the IdP owns the factors)
    let (token, csrf) = super::identity::create_session(st, uid, org, true, headers).await?;
    sqlx::query("UPDATE sessions SET via_sso=true WHERE token_hash=$1").bind(sha256_hex(token.as_bytes())).execute(&st.pool).await?;
    audit::record_pool(&st.pool, org, None, &format!("user:{uid}<{email}>"), "auth.sso_login", json!({"protocol": protocol, "ip": client_ip(headers)})).await?;
    let hours = session_hours(st, org).await?;
    let secure = if st.cfg.cookie_secure { "; Secure" } else { "" };
    let mut h = HeaderMap::new();
    h.append(header::SET_COOKIE, format!("wd_session={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age={}{secure}", hours * 3600).parse().unwrap());
    h.append(header::SET_COOKIE, format!("wd_csrf={csrf}; Path=/; SameSite=Lax; Max-Age={}{secure}", hours * 3600).parse().unwrap());
    h.insert(header::LOCATION, format!("{}{return_to}", app_url(st)).parse().unwrap());
    Ok((StatusCode::SEE_OTHER, h).into_response())
}

async fn sp_metadata(State(st): State<AppState>, Path(org): Path<Uuid>) -> AppResult<impl IntoResponse> {
    let exists: Option<Uuid> = sqlx::query_scalar("SELECT id FROM organizations WHERE id=$1").bind(org).fetch_optional(&st.pool).await?;
    exists.ok_or(AppError::NotFound)?;
    let (eid, acs) = (sp_entity_id(&st, org), acs_url(&st, org));
    let xml = format!(r#"<?xml version="1.0" encoding="UTF-8"?>
<md:EntityDescriptor xmlns:md="urn:oasis:names:tc:SAML:2.0:metadata" entityID="{eid}">
  <md:SPSSODescriptor AuthnRequestsSigned="false" WantAssertionsSigned="true" protocolSupportEnumeration="urn:oasis:names:tc:SAML:2.0:protocol">
    <md:NameIDFormat>urn:oasis:names:tc:SAML:1.1:nameid-format:emailAddress</md:NameIDFormat>
    <md:AssertionConsumerService Binding="urn:oasis:names:tc:SAML:2.0:bindings:HTTP-POST" Location="{acs}" index="0" isDefault="true"/>
  </md:SPSSODescriptor>
</md:EntityDescriptor>"#);
    Ok(([(header::CONTENT_TYPE, "application/samlmetadata+xml")], xml))
}

// ───────────── security policy ─────────────

pub fn ip_in_cidr(ip: &str, cidr: &str) -> bool {
    use std::net::IpAddr;
    let (net, bits) = cidr.split_once('/').map(|(n, b)| (n, b.parse::<u32>().ok())).unwrap_or((cidr, None));
    let (Ok(ip), Ok(net)) = (ip.parse::<IpAddr>(), net.parse::<IpAddr>()) else { return false };
    match (ip, net) {
        (IpAddr::V4(a), IpAddr::V4(n)) => { let b = bits.unwrap_or(32).min(32); let m = if b == 0 { 0 } else { u32::MAX << (32 - b) }; (u32::from(a) & m) == (u32::from(n) & m) }
        (IpAddr::V6(a), IpAddr::V6(n)) => { let b = bits.unwrap_or(128).min(128); let m = if b == 0 { 0 } else { u128::MAX << (128 - b) }; (u128::from(a) & m) == (u128::from(n) & m) }
        _ => false,
    }
}
pub fn policy_allows_ip(policy: &Value, ip: &str) -> bool {
    match policy["ip_allowlist"].as_array() { Some(l) if !l.is_empty() => l.iter().filter_map(|c| c.as_str()).any(|c| ip_in_cidr(ip, c)), _ => true }
}
async fn policy_ip_ok(st: &AppState, org: Uuid, ip: &str) -> AppResult<bool> {
    let p: Value = sqlx::query_scalar("SELECT security_policy FROM organizations WHERE id=$1").bind(org).fetch_one(&st.pool).await?;
    Ok(policy_allows_ip(&p, ip))
}
pub async fn session_hours(st: &AppState, org: Uuid) -> AppResult<i64> {
    let p: Value = sqlx::query_scalar("SELECT security_policy FROM organizations WHERE id=$1").bind(org).fetch_one(&st.pool).await?;
    Ok(p["session_hours"].as_i64().unwrap_or(12).clamp(1, 24))
}

async fn get_policy(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("settings")?;
    let p: Value = sqlx::query_scalar("SELECT security_policy FROM organizations WHERE id=$1").bind(a.org_id).fetch_one(&st.pool).await?;
    Ok(Json(p))
}
async fn put_policy(State(st): State<AppState>, a: Auth, headers: HeaderMap, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("settings")?;
    let o = b.as_object().ok_or(AppError::BadRequest("policy must be an object".into()))?;
    for (k, v) in o {
        let ok = match k.as_str() {
            "require_mfa" => v.is_boolean(),
            "session_hours" => v.as_i64().map(|h| (1..=24).contains(&h)).unwrap_or(false),
            "ip_allowlist" => v.as_array().map(|l| l.len() <= 50 && l.iter().all(|c| c.as_str().map(|c| { let n = c.split('/').next().unwrap_or(""); n.parse::<std::net::IpAddr>().is_ok() && c.split('/').nth(1).map(|b| b.parse::<u8>().is_ok()).unwrap_or(true) }).unwrap_or(false))).unwrap_or(false),
            _ => return Err(AppError::BadRequest(format!("unknown policy '{k}'"))),
        };
        if !ok { return Err(AppError::BadRequest(format!("invalid value for '{k}'"))); }
    }
    // never lock the administrator out from where they are standing
    if !policy_allows_ip(&b, &client_ip(&headers)) { return Err(AppError::BadRequest(format!("the allow-list must include your current address ({})", client_ip(&headers)))); }
    sqlx::query("UPDATE organizations SET security_policy=$2 WHERE id=$1").bind(a.org_id).bind(&b).execute(&st.pool).await?;
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "security.policy_updated", b.clone()).await?;
    Ok(Json(b))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn cidr() {
        assert!(ip_in_cidr("10.1.2.3", "10.0.0.0/8")); assert!(!ip_in_cidr("11.1.2.3", "10.0.0.0/8")); assert!(ip_in_cidr("192.168.1.5", "192.168.1.5")); assert!(ip_in_cidr("1.2.3.4", "0.0.0.0/0"));
        assert!(ip_in_cidr("2001:db8::1", "2001:db8::/32")); assert!(!ip_in_cidr("2001:db9::1", "2001:db8::/32")); assert!(!ip_in_cidr("local", "10.0.0.0/8")); assert!(!ip_in_cidr("10.0.0.1", "2001:db8::/32"));
    }
    #[test] fn allowlist() { assert!(policy_allows_ip(&json!({}), "1.2.3.4")); assert!(policy_allows_ip(&json!({"ip_allowlist": []}), "x")); assert!(!policy_allows_ip(&json!({"ip_allowlist": ["10.0.0.0/8"]}), "1.2.3.4")); }
    #[test] fn domains() { assert!(valid_domain("acme.com")); assert!(valid_domain("eu.acme.co.uk")); assert!(!valid_domain("acme")); assert!(!valid_domain("-a.com")); assert!(!valid_domain("a..com")); assert_eq!(email_domain("X@Acme.COM").as_deref(), Some("acme.com")); }
}

/// IdP endpoints come from admin configuration and from the IdP's discovery document, so they
/// are outbound URLs an attacker could influence: validate, resolve once and pin.
async fn sso_client(url: &str) -> Result<reqwest::Client, String> {
    crate::net::guarded_client(url, &crate::net::Policy::from_env(false)).await.map_err(|e| format!("IdP URL rejected: {e}"))
}
