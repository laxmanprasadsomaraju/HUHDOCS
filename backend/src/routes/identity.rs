use super::*;
use crate::{audit, auth::{client_ip, role_rank, Auth}, security::*};
use axum::{extract::{Path, State}, http::{header, HeaderMap, StatusCode}, response::IntoResponse, routing::{delete, get, post, put}};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/auth/register", post(register))
        .route("/auth/login", post(login))
        .route("/auth/mfa/verify", post(mfa_verify))
        .route("/auth/logout", post(logout))
        .route("/auth/me", get(me))
        .route("/auth/switch", post(switch_org))
        .route("/auth/mfa/setup", post(mfa_setup))
        .route("/auth/mfa/enable", post(mfa_enable))
        .route("/auth/sessions", get(sessions))
        .route("/auth/sessions/revoke-others", post(revoke_others))
        .route("/invitations/accept", post(accept_invite))
        .route("/members", get(members))
        .route("/members/{user_id}", put(update_member).delete(remove_member))
        .route("/invitations", get(list_invites).post(invite))
        .route("/api-keys", get(list_keys).post(create_key))
        .route("/api-keys/{id}", delete(revoke_key))
        .route("/workspaces", get(list_workspaces).post(create_workspace))
        .route("/notifications", get(list_notifications))
        .route("/notifications/read-all", post(read_all))
        .route("/search", get(search))
        .route("/home", get(home))
}

fn slugify(s: &str) -> String {
    let base: String = s.to_lowercase().chars().map(|c| if c.is_ascii_alphanumeric() { c } else { '-' }).collect();
    let base = base.trim_matches('-').split('-').filter(|p| !p.is_empty()).collect::<Vec<_>>().join("-");
    format!("{}-{}", if base.is_empty() { "org".into() } else { base }, &random_token(6).to_lowercase())
}

pub(crate) async fn create_session(st: &AppState, user: Uuid, org: Uuid, mfa_passed: bool, headers: &HeaderMap) -> AppResult<(String, String)> {
    let token = format!("wds_{}", random_token(48));
    let csrf = random_token(32);
    sqlx::query("INSERT INTO sessions (token_hash, user_id, org_id, mfa_passed, ip, user_agent, expires_at) VALUES ($1,$2,$3,$4,$5,$6, now() + make_interval(hours => (SELECT LEAST(GREATEST(coalesce((security_policy->>'session_hours')::int, 12), 1), 24) FROM organizations WHERE id=$3)))")
        .bind(sha256_hex(token.as_bytes())).bind(user).bind(org).bind(mfa_passed).bind(client_ip(headers))
        .bind(headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or("").chars().take(300).collect::<String>())
        .execute(&st.pool).await?;
    Ok((token, csrf))
}

pub(crate) fn session_response(st: &AppState, token: &str, csrf: &str, body: Value) -> impl IntoResponse {
    let secure = if st.cfg.cookie_secure { "; Secure" } else { "" };
    let c1 = format!("wd_session={token}; Path=/; HttpOnly; SameSite=Lax; Max-Age=43200{secure}");
    let c2 = format!("wd_csrf={csrf}; Path=/; SameSite=Lax; Max-Age=43200{secure}");
    let mut h = HeaderMap::new();
    h.append(header::SET_COOKIE, c1.parse().unwrap());
    h.append(header::SET_COOKIE, c2.parse().unwrap());
    (h, Json(body))
}

async fn register(State(st): State<AppState>, headers: HeaderMap, Json(b): Json<Value>) -> AppResult<impl IntoResponse> {
    if !st.login_limiter.check(&format!("reg:{}", client_ip(&headers))) { return Err(AppError::RateLimited); }
    let email = req_s(&b, "email")?.to_lowercase();
    let name = req_s(&b, "name")?;
    let org_name = req_s(&b, "organization")?;
    let pw = req_s(&b, "password")?;
    if !valid_email(&email) { return Err(AppError::BadRequest("invalid email".into())); }
    validate_password(&pw).map_err(AppError::BadRequest)?;
    if b.get("accept_terms").and_then(|v| v.as_bool()) != Some(true) { return Err(AppError::BadRequest("you must accept the terms and privacy policy".into())); }
    let region = s(&b, "data_region").unwrap_or_else(|| "eu-west".into());
    if !["eu-west", "eu-central", "us-east", "uk-south"].contains(&region.as_str()) { return Err(AppError::BadRequest("unsupported data region".into())); }
    let mut tx = st.pool.begin().await?;
    let exists: Option<Uuid> = sqlx::query_scalar("SELECT id FROM users WHERE email=$1").bind(&email).fetch_optional(&mut *tx).await?;
    if exists.is_some() { return Err(AppError::Conflict("an account with this email already exists".into())); }
    let uid: Uuid = sqlx::query_scalar("INSERT INTO users (email, name, password_hash) VALUES ($1,$2,$3) RETURNING id").bind(&email).bind(&name).bind(hash_password(&pw)?).fetch_one(&mut *tx).await?;
    let org: Uuid = sqlx::query_scalar("INSERT INTO organizations (name, slug, data_region, plan_id) VALUES ($1,$2,$3,'team') RETURNING id").bind(&org_name).bind(slugify(&org_name)).bind(&region).fetch_one(&mut *tx).await?;
    sqlx::query("INSERT INTO memberships (org_id, user_id, role) VALUES ($1,$2,'owner')").bind(org).bind(uid).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO workspaces (org_id, name) VALUES ($1,'General')").bind(org).execute(&mut *tx).await?;
    sqlx::query("INSERT INTO price_books (org_id, name, currency, is_default) VALUES ($1,'Standard EUR','EUR',true)").bind(org).execute(&mut *tx).await?;
    crate::billing::start_trial(&mut tx, org).await?;
    // realistic starter data so the first login is not empty (flagged, removable); opt out with sample_data:false
    if b.get("sample_data").and_then(|v| v.as_bool()) != Some(false) { crate::sample::create(&mut tx, org, uid, &org_name).await?; }
    let signup_source = s(&b, "source").filter(|x| x.len() <= 40 && x.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_'));
    audit::record(&mut tx, org, None, &format!("user:{uid}<{email}>"), "org.created", json!({"region": region, "terms_accepted_at": chrono::Utc::now(), "trial": crate::billing::pricing().trial.plan, "source": signup_source}), audit::Ctx { ip: Some(&client_ip(&headers)), ua: None }).await?;
    tx.commit().await?;
    let (token, csrf) = create_session(&st, uid, org, true, &headers).await?;
    Ok((StatusCode::CREATED, session_response(&st, &token, &csrf, json!({"token": token, "csrf": csrf, "user_id": uid, "org_id": org}))))
}

async fn login(State(st): State<AppState>, headers: HeaderMap, Json(b): Json<Value>) -> AppResult<impl IntoResponse> {
    let email = req_s(&b, "email")?.to_lowercase();
    if !st.login_limiter.check(&format!("login:{}:{}", client_ip(&headers), email)) { return Err(AppError::RateLimited); }
    let pw = req_s(&b, "password")?;
    let row: Option<(Uuid, String, bool, Option<chrono::DateTime<chrono::Utc>>)> = sqlx::query_as("SELECT id, password_hash, mfa_enabled, locked_until FROM users WHERE email=$1").bind(&email).fetch_optional(&st.pool).await?;
    let Some((uid, hash, mfa, locked)) = row else { let _ = verify_password(&pw, "$argon2id$v=19$m=19456,t=2,p=1$c29tZXNhbHQ$aGFzaA"); return Err(AppError::Unauthorized) };
    if locked.map(|l| l > chrono::Utc::now()).unwrap_or(false) { return Err(AppError::Forbidden("account temporarily locked after repeated failures".into())); }
    if !verify_password(&pw, &hash) {
        sqlx::query("UPDATE users SET failed_logins = failed_logins + 1, locked_until = CASE WHEN failed_logins + 1 >= 8 THEN now() + interval '15 minutes' ELSE locked_until END WHERE id=$1").bind(uid).execute(&st.pool).await?;
        return Err(AppError::Unauthorized);
    }
    sqlx::query("UPDATE users SET failed_logins=0, locked_until=NULL WHERE id=$1").bind(uid).execute(&st.pool).await?;
    // Enterprise SSO enforcement: members of an enforced domain must sign in through their IdP.
    // Owners keep password + MFA as a break-glass path so a broken IdP cannot lock the organisation out.
    if let Some((sso_org, true)) = super::sso::connection_for_email(&st, &email).await? {
        let role: Option<String> = sqlx::query_scalar("SELECT role FROM memberships WHERE user_id=$1 AND org_id=$2").bind(uid).bind(sso_org).fetch_optional(&st.pool).await?;
        if role.as_deref() != Some("owner") { return Err(AppError::Forbidden(format!("SSO_REQUIRED: your organisation requires single sign-on. Continue at /api/v1/auth/sso/start?org={sso_org}"))); }
    }
    let org: Option<Uuid> = match s(&b, "org_id") {
        Some(o) => sqlx::query_scalar("SELECT org_id FROM memberships WHERE user_id=$1 AND org_id=$2").bind(uid).bind(parse_uuid(&o)?).fetch_optional(&st.pool).await?,
        None => sqlx::query_scalar("SELECT org_id FROM memberships WHERE user_id=$1 ORDER BY created_at LIMIT 1").bind(uid).fetch_optional(&st.pool).await?,
    };
    let org = org.ok_or(AppError::Forbidden("no organisation membership".into()))?;
    let policy: Value = sqlx::query_scalar("SELECT security_policy FROM organizations WHERE id=$1").bind(org).fetch_one(&st.pool).await?;
    if !super::sso::policy_allows_ip(&policy, &client_ip(&headers)) { audit::record_pool(&st.pool, org, None, &format!("user:{uid}<{email}>"), "auth.login_blocked", json!({"reason": "ip_allowlist", "ip": client_ip(&headers)})).await?; return Err(AppError::Forbidden("sign-in from this network is not allowed by your organisation".into())); }
    let (token, csrf) = create_session(&st, uid, org, !mfa, &headers).await?;
    audit::record_pool(&st.pool, org, None, &format!("user:{uid}<{email}>"), "auth.login", json!({"ip": client_ip(&headers), "mfa_pending": mfa})).await?;
    Ok(session_response(&st, &token, &csrf, json!({"token": token, "csrf": csrf, "mfa_required": mfa, "org_id": org})))
}

async fn mfa_verify(State(st): State<AppState>, headers: HeaderMap, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    let token = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(String::from).or_else(|| crate::auth::cookie(&headers, "wd_session")).ok_or(AppError::Unauthorized)?;
    let hash = sha256_hex(token.as_bytes());
    if !st.login_limiter.check(&format!("mfa:{hash}")) { return Err(AppError::RateLimited); }
    let (email, secret): (String, Option<String>) = sqlx::query_as("SELECT u.email, u.totp_secret FROM sessions s JOIN users u ON u.id=s.user_id WHERE s.token_hash=$1 AND s.expires_at>now() AND s.revoked_at IS NULL").bind(&hash).fetch_optional(&st.pool).await?.ok_or(AppError::Unauthorized)?;
    let totp = new_totp(&secret.ok_or(AppError::BadRequest("MFA not configured".into()))?, &email)?;
    if !totp.check_current(&req_s(&b, "code")?).unwrap_or(false) { return Err(AppError::Unauthorized); }
    sqlx::query("UPDATE sessions SET mfa_passed=true WHERE token_hash=$1").bind(&hash).execute(&st.pool).await?;
    Ok(Json(json!({"ok": true})))
}

async fn mfa_setup(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    let secret = totp_rs::Secret::generate_secret().to_encoded().to_string();
    sqlx::query("UPDATE users SET totp_secret=$1 WHERE id=$2 AND mfa_enabled=false").bind(&secret).bind(a.user_id).execute(&st.pool).await?;
    let t = new_totp(&secret, &a.email)?;
    Ok(Json(json!({"secret": secret, "otpauth_url": t.get_url()})))
}

async fn mfa_enable(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    let secret: Option<String> = sqlx::query_scalar("SELECT totp_secret FROM users WHERE id=$1").bind(a.user_id).fetch_one(&st.pool).await?;
    let t = new_totp(&secret.ok_or(AppError::BadRequest("call /auth/mfa/setup first".into()))?, &a.email)?;
    if !t.check_current(&req_s(&b, "code")?).unwrap_or(false) { return Err(AppError::BadRequest("invalid code".into())); }
    sqlx::query("UPDATE users SET mfa_enabled=true WHERE id=$1").bind(a.user_id).execute(&st.pool).await?;
    sqlx::query("UPDATE sessions SET mfa_passed=true WHERE user_id=$1 AND revoked_at IS NULL").bind(a.user_id).execute(&st.pool).await?;
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "auth.mfa_enabled", json!({})).await?;
    Ok(Json(json!({"mfa_enabled": true})))
}

async fn logout(State(st): State<AppState>, headers: HeaderMap) -> AppResult<impl IntoResponse> {
    if let Some(t) = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(String::from).or_else(|| crate::auth::cookie(&headers, "wd_session")) {
        sqlx::query("UPDATE sessions SET revoked_at=now() WHERE token_hash=$1").bind(sha256_hex(t.as_bytes())).execute(&st.pool).await?;
    }
    let mut h = HeaderMap::new();
    h.append(header::SET_COOKIE, "wd_session=; Path=/; Max-Age=0".parse().unwrap());
    h.append(header::SET_COOKIE, "wd_csrf=; Path=/; Max-Age=0".parse().unwrap());
    Ok((h, Json(json!({"ok": true}))))
}

async fn me(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    let orgs: Value = sqlx::query_scalar(&list_sql("SELECT o.id, o.name, o.slug, m.role, o.plan_id FROM memberships m JOIN organizations o ON o.id=m.org_id WHERE m.user_id=$1 ORDER BY o.name")).bind(a.user_id).fetch_one(&st.pool).await?;
    let org: Value = sqlx::query_scalar(&one_sql("SELECT id, name, slug, plan_id, data_region, brand_color, brand_logo_url, custom_domain, retention_days, feature_flags FROM organizations WHERE id=$1")).bind(a.org_id).fetch_one(&st.pool).await?;
    let mfa: bool = sqlx::query_scalar("SELECT mfa_enabled FROM users WHERE id=$1").bind(a.user_id).fetch_one(&st.pool).await?;
    let perms: Vec<&str> = ["read","write","send","approve","reports","manage_members","settings","integrations","billing","audit","delete_org"].into_iter().filter(|p| a.can(p)).collect();
    Ok(Json(json!({"user": {"id": a.user_id, "email": a.email, "name": a.name, "mfa_enabled": mfa, "is_platform_admin": a.is_platform_admin}, "role": a.role, "permissions": perms, "organization": org, "organizations": orgs})))
}

async fn switch_org(State(st): State<AppState>, a: Auth, headers: HeaderMap, Json(b): Json<Value>) -> AppResult<impl IntoResponse> {
    let target = parse_uuid(&req_s(&b, "org_id")?)?;
    let ok: Option<Uuid> = sqlx::query_scalar("SELECT org_id FROM memberships WHERE user_id=$1 AND org_id=$2").bind(a.user_id).bind(target).fetch_optional(&st.pool).await?;
    if ok.is_none() { return Err(AppError::NotFound); }
    let (token, csrf) = create_session(&st, a.user_id, target, true, &headers).await?;
    Ok(session_response(&st, &token, &csrf, json!({"token": token, "csrf": csrf, "org_id": target})))
}

async fn sessions(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT left(token_hash, 10) AS id, ip, user_agent, created_at, expires_at FROM sessions WHERE user_id=$1 AND revoked_at IS NULL AND expires_at>now() ORDER BY created_at DESC")).bind(a.user_id).fetch_one(&st.pool).await?))
}
async fn revoke_others(State(st): State<AppState>, a: Auth, headers: HeaderMap) -> AppResult<Json<Value>> {
    let cur = headers.get(header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(String::from).or_else(|| crate::auth::cookie(&headers, "wd_session")).unwrap_or_default();
    let n = sqlx::query("UPDATE sessions SET revoked_at=now() WHERE user_id=$1 AND token_hash<>$2 AND revoked_at IS NULL").bind(a.user_id).bind(sha256_hex(cur.as_bytes())).execute(&st.pool).await?.rows_affected();
    Ok(Json(json!({"revoked": n})))
}

async fn members(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT u.id, u.email, u.name, m.role, m.permissions, u.mfa_enabled, m.created_at FROM memberships m JOIN users u ON u.id=m.user_id WHERE m.org_id=$1 ORDER BY m.created_at")).bind(a.org_id).fetch_one(&st.pool).await?))
}

async fn update_member(State(st): State<AppState>, a: Auth, Path(uid): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("manage_members")?;
    let role = req_s(&b, "role")?;
    if role_rank(&role) == 0 { return Err(AppError::BadRequest("invalid role".into())); }
    if role_rank(&role) > role_rank(&a.role) { return Err(AppError::Forbidden("cannot grant a role above your own".into())); }
    let current: Option<String> = sqlx::query_scalar("SELECT role FROM memberships WHERE org_id=$1 AND user_id=$2").bind(a.org_id).bind(uid).fetch_optional(&st.pool).await?;
    let current = current.ok_or(AppError::NotFound)?;
    if current == "owner" && role != "owner" {
        let owners: i64 = sqlx::query_scalar("SELECT count(*) FROM memberships WHERE org_id=$1 AND role='owner'").bind(a.org_id).fetch_one(&st.pool).await?;
        if owners <= 1 { return Err(AppError::Conflict("an organisation needs at least one owner".into())); }
    }
    let perms: Vec<String> = b.get("permissions").and_then(|p| p.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default();
    sqlx::query("UPDATE memberships SET role=$1, permissions=$2 WHERE org_id=$3 AND user_id=$4").bind(&role).bind(&perms).bind(a.org_id).bind(uid).execute(&st.pool).await?;
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "member.role_changed", json!({"user": uid, "from": current, "to": role, "permissions": perms})).await?;
    Ok(Json(json!({"ok": true})))
}

async fn remove_member(State(st): State<AppState>, a: Auth, Path(uid): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("manage_members")?;
    let role: Option<String> = sqlx::query_scalar("SELECT role FROM memberships WHERE org_id=$1 AND user_id=$2").bind(a.org_id).bind(uid).fetch_optional(&st.pool).await?;
    let role = role.ok_or(AppError::NotFound)?;
    if role == "owner" { return Err(AppError::Conflict("transfer ownership before removing an owner".into())); }
    sqlx::query("DELETE FROM memberships WHERE org_id=$1 AND user_id=$2").bind(a.org_id).bind(uid).execute(&st.pool).await?;
    sqlx::query("UPDATE sessions SET revoked_at=now() WHERE org_id=$1 AND user_id=$2").bind(a.org_id).bind(uid).execute(&st.pool).await?;
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "member.removed", json!({"user": uid})).await?;
    Ok(Json(json!({"ok": true})))
}

async fn list_invites(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("manage_members")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT id, email, role, expires_at, accepted_at, created_at FROM invitations WHERE org_id=$1 ORDER BY created_at DESC")).bind(a.org_id).fetch_one(&st.pool).await?))
}

async fn invite(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("manage_members")?;
    let email = req_s(&b, "email")?.to_lowercase();
    let role = s(&b, "role").unwrap_or_else(|| "member".into());
    if !valid_email(&email) { return Err(AppError::BadRequest("invalid email".into())); }
    if role_rank(&role) == 0 || role_rank(&role) > role_rank(&a.role) { return Err(AppError::Forbidden("invalid role for invitation".into())); }
    let p = plan_limits(&st.pool, a.org_id).await?;
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM memberships WHERE org_id=$1").bind(a.org_id).fetch_one(&st.pool).await?;
    if n >= p["max_users"].as_i64().unwrap_or(0) { return Err(AppError::Limit("user seat limit reached for your plan".into())); }
    crate::billing::check_seat_available(&st.pool, a.org_id).await?;
    let token = random_token(40);
    let id: Uuid = sqlx::query_scalar("INSERT INTO invitations (org_id, email, role, token_hash, invited_by, expires_at) VALUES ($1,$2,$3,$4,$5, now() + interval '7 days') RETURNING id")
        .bind(a.org_id).bind(&email).bind(&role).bind(sha256_hex(token.as_bytes())).bind(a.user_id).fetch_one(&st.pool).await?;
    let link = format!("{}/invite?token={}", st.cfg.public_app_url, token);
    super::email(&st.pool, Some(a.org_id), &email, &format!("{} invited you to Wigmore Doc", a.name), &format!("Accept your invitation: {link}\nThis link expires in 7 days.")).await?;
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "member.invited", json!({"email": email, "role": role})).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id, "invite_url": link}))))
}

async fn accept_invite(State(st): State<AppState>, headers: HeaderMap, Json(b): Json<Value>) -> AppResult<impl IntoResponse> {
    let token = req_s(&b, "token")?;
    let row: Option<(Uuid, Uuid, String, String)> = sqlx::query_as("SELECT id, org_id, email, role FROM invitations WHERE token_hash=$1 AND accepted_at IS NULL AND expires_at>now()").bind(sha256_hex(token.as_bytes())).fetch_optional(&st.pool).await?;
    let (inv, org, email, role) = row.ok_or(AppError::BadRequest("invitation is invalid or expired".into()))?;
    let mut tx = st.pool.begin().await?;
    let existing: Option<Uuid> = sqlx::query_scalar("SELECT id FROM users WHERE email=$1").bind(&email).fetch_optional(&mut *tx).await?;
    let uid = match existing {
        Some(u) => { let pw = req_s(&b, "password")?; let h: String = sqlx::query_scalar("SELECT password_hash FROM users WHERE id=$1").bind(u).fetch_one(&mut *tx).await?; if !verify_password(&pw, &h) { return Err(AppError::Unauthorized); } u }
        None => { let pw = req_s(&b, "password")?; validate_password(&pw).map_err(AppError::BadRequest)?; sqlx::query_scalar("INSERT INTO users (email, name, password_hash) VALUES ($1,$2,$3) RETURNING id").bind(&email).bind(req_s(&b, "name")?).bind(hash_password(&pw)?).fetch_one(&mut *tx).await? }
    };
    sqlx::query("INSERT INTO memberships (org_id, user_id, role) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING").bind(org).bind(uid).bind(&role).execute(&mut *tx).await?;
    sqlx::query("UPDATE invitations SET accepted_at=now() WHERE id=$1").bind(inv).execute(&mut *tx).await?;
    audit::record(&mut tx, org, None, &format!("user:{uid}<{email}>"), "member.joined", json!({"role": role}), audit::Ctx { ip: None, ua: None }).await?;
    tx.commit().await?;
    let (t, c) = create_session(&st, uid, org, true, &headers).await?;
    Ok(session_response(&st, &t, &c, json!({"token": t, "csrf": c, "org_id": org})))
}

async fn list_keys(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("write")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT id, name, prefix, scopes, last_used_at, revoked_at, created_at FROM api_keys WHERE org_id=$1 AND user_id=$2 ORDER BY created_at DESC")).bind(a.org_id).bind(a.user_id).fetch_one(&st.pool).await?))
}
async fn create_key(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    if a.via_api_key { return Err(AppError::Forbidden("API keys cannot mint API keys".into())); }
    let name = req_s(&b, "name")?;
    let scopes: Vec<String> = b.get("scopes").and_then(|s| s.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).filter(|x| x == "read" || x == "write").collect()).unwrap_or(vec!["read".into(), "write".into()]);
    let key = format!("wd_live_{}", random_token(40));
    let id: Uuid = sqlx::query_scalar("INSERT INTO api_keys (org_id, user_id, name, prefix, key_hash, scopes) VALUES ($1,$2,$3,$4,$5,$6) RETURNING id")
        .bind(a.org_id).bind(a.user_id).bind(&name).bind(&key[..12]).bind(sha256_hex(key.as_bytes())).bind(&scopes).fetch_one(&st.pool).await?;
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "api_key.created", json!({"id": id, "name": name, "scopes": scopes})).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id, "key": key, "note": "Store this key now; it is shown only once."}))))
}
async fn revoke_key(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    let n = sqlx::query("UPDATE api_keys SET revoked_at=now() WHERE id=$1 AND org_id=$2 AND user_id=$3").bind(id).bind(a.org_id).bind(a.user_id).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    Ok(Json(json!({"ok": true})))
}

async fn list_workspaces(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT id, name, created_at FROM workspaces WHERE org_id=$1 ORDER BY created_at")).bind(a.org_id).fetch_one(&st.pool).await?))
}
async fn create_workspace(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("settings")?;
    let id: Uuid = sqlx::query_scalar("INSERT INTO workspaces (org_id, name) VALUES ($1,$2) RETURNING id").bind(a.org_id).bind(req_s(&b, "name")?).fetch_one(&st.pool).await?;
    Ok(Json(json!({"id": id})))
}

async fn list_notifications(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT id, title, body, link, read_at, created_at FROM notifications WHERE org_id=$1 AND (user_id=$2 OR user_id IS NULL) ORDER BY created_at DESC LIMIT 50")).bind(a.org_id).bind(a.user_id).fetch_one(&st.pool).await?))
}
async fn read_all(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    sqlx::query("UPDATE notifications SET read_at=now() WHERE org_id=$1 AND (user_id=$2 OR user_id IS NULL) AND read_at IS NULL").bind(a.org_id).bind(a.user_id).execute(&st.pool).await?;
    Ok(Json(json!({"ok": true})))
}

/// Global search across the caller's organisation only.
async fn search(State(st): State<AppState>, a: Auth, axum::extract::Query(q): axum::extract::Query<std::collections::HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let term = q.get("q").cloned().unwrap_or_default();
    if term.trim().len() < 2 { return Ok(Json(json!([]))); }
    let like = format!("%{}%", term.replace('%', "\\%").replace('_', "\\_"));
    let sql = list_sql("
      (SELECT 'document' AS type, id, title AS label, status AS meta FROM documents WHERE org_id=$1 AND deleted_at IS NULL AND (title ILIKE $2 OR search @@ plainto_tsquery('simple', $3)) LIMIT 8)
      UNION ALL (SELECT 'contact', id, first_name || ' ' || last_name, email FROM contacts WHERE org_id=$1 AND erased_at IS NULL AND (first_name || ' ' || last_name ILIKE $2 OR email ILIKE $2) LIMIT 5)
      UNION ALL (SELECT 'company', id, name, coalesce(domain,'') FROM companies WHERE org_id=$1 AND name ILIKE $2 LIMIT 5)
      UNION ALL (SELECT 'template', id, name, category FROM templates WHERE (org_id=$1 OR org_id IS NULL) AND name ILIKE $2 LIMIT 5)
      UNION ALL (SELECT 'contract', id, title, status FROM contracts WHERE org_id=$1 AND title ILIKE $2 LIMIT 5)
      UNION ALL (SELECT 'quote', id, number, status FROM quotes WHERE org_id=$1 AND number ILIKE $2 LIMIT 5)
      UNION ALL (SELECT 'product', id, name, sku FROM products WHERE org_id=$1 AND (name ILIKE $2 OR sku ILIKE $2) LIMIT 5)");
    Ok(Json(sqlx::query_scalar(&sql).bind(a.org_id).bind(&like).bind(&term).fetch_one(&st.pool).await?))
}

async fn home(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    let v: Value = sqlx::query_scalar(&one_sql("SELECT
        (SELECT count(*) FROM documents WHERE org_id=$1 AND deleted_at IS NULL AND status='draft') AS drafts,
        (SELECT count(*) FROM documents WHERE org_id=$1 AND deleted_at IS NULL AND status IN ('sent','viewed','partially_signed')) AS awaiting_signature,
        (SELECT count(*) FROM documents WHERE org_id=$1 AND status='completed' AND completed_at >= now() - interval '30 days') AS completed_30d,
        (SELECT count(*) FROM approvals WHERE org_id=$1 AND status='pending') AS pending_approvals,
        (SELECT coalesce(sum((totals->>'tcv')::numeric),0) FROM quotes WHERE org_id=$1 AND status IN ('sent','approved')) AS open_pipeline,
        (SELECT count(*) FROM contracts WHERE org_id=$1 AND expiration_date BETWEEN current_date AND current_date + 90) AS contracts_expiring_90d,
        (SELECT coalesce(json_agg(x),'[]') FROM (SELECT id, title, status, updated_at FROM documents WHERE org_id=$1 AND deleted_at IS NULL ORDER BY updated_at DESC LIMIT 8) x) AS recent,
        (SELECT coalesce(json_agg(x),'[]') FROM (SELECT a.id, a.subject_type, a.subject_id, a.created_at, coalesce(q.number, d.title) AS label FROM approvals a LEFT JOIN quotes q ON q.id=a.subject_id LEFT JOIN documents d ON d.id=a.subject_id WHERE a.org_id=$1 AND a.status='pending' ORDER BY a.created_at LIMIT 6) x) AS approvals")).bind(a.org_id).fetch_one(&st.pool).await?;
    Ok(Json(v))
}
