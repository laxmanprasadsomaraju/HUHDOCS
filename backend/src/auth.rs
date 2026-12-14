//! Authentication & authorisation.
//! * Browser sessions: opaque token in an HttpOnly, SameSite=Lax cookie (`wd_session`) +
//!   double-submit CSRF token (`wd_csrf` cookie must equal `X-CSRF-Token` header on
//!   every state-changing request).
//! * API / MCP clients: `Authorization: Bearer <session token | wd_live_… API key>`.
//!   Bearer requests carry no ambient credentials, so CSRF does not apply.
//! Only SHA-256 hashes of tokens are stored.
use crate::{error::AppError, security::sha256_hex, AppState};
use axum::{extract::FromRequestParts, http::{request::Parts, Method}};
use uuid::Uuid;

#[derive(Debug, Clone)]
pub struct Auth {
    pub user_id: Uuid,
    pub org_id: Uuid,
    pub role: String,
    pub permissions: Vec<String>,
    pub email: String,
    pub name: String,
    pub via_api_key: bool,
    pub is_platform_admin: bool,
    pub scopes: Vec<String>,
}

pub const PERMS: &[(&str, &[&str])] = &[
    ("viewer", &["read"]),
    ("member", &["read", "write", "send"]),
    ("manager", &["read", "write", "send", "approve", "reports"]),
    ("admin", &["read", "write", "send", "approve", "reports", "manage_members", "settings", "integrations", "billing", "audit"]),
    ("owner", &["read", "write", "send", "approve", "reports", "manage_members", "settings", "integrations", "billing", "audit", "delete_org"]),
];

pub fn role_has(role: &str, perm: &str) -> bool {
    PERMS.iter().find(|(r, _)| *r == role).map(|(_, p)| p.contains(&perm)).unwrap_or(false)
}

pub fn role_rank(role: &str) -> u8 { match role { "owner" => 5, "admin" => 4, "manager" => 3, "member" => 2, "viewer" => 1, _ => 0 } }

impl Auth {
    pub fn can(&self, perm: &str) -> bool {
        let scope_ok = !self.via_api_key || match perm { "read" | "reports" => self.scopes.iter().any(|s| s == "read" || s == "write"), _ => self.scopes.iter().any(|s| s == "write") };
        scope_ok && (role_has(&self.role, perm) || self.permissions.iter().any(|p| p == perm))
    }
    pub fn require(&self, perm: &str) -> Result<(), AppError> {
        if self.can(perm) { Ok(()) } else { Err(AppError::Forbidden(format!("missing permission '{perm}'"))) }
    }
    pub fn actor(&self) -> String { format!("user:{}<{}>", self.user_id, self.email) }
}

pub fn cookie(headers: &axum::http::HeaderMap, name: &str) -> Option<String> {
    headers.get_all(axum::http::header::COOKIE).iter().filter_map(|v| v.to_str().ok()).flat_map(|v| v.split(';')).filter_map(|kv| {
        let (k, v) = kv.trim().split_once('=')?; if k == name { Some(v.to_string()) } else { None }
    }).next()
}

pub fn client_ip(headers: &axum::http::HeaderMap) -> String {
    headers.get("x-forwarded-for").and_then(|v| v.to_str().ok()).and_then(|v| v.split(',').next()).map(|s| s.trim().to_string()).unwrap_or_else(|| "local".into())
}

impl FromRequestParts<AppState> for Auth {
    type Rejection = AppError;
    async fn from_request_parts(parts: &mut Parts, st: &AppState) -> Result<Self, Self::Rejection> {
        let bearer = parts.headers.get(axum::http::header::AUTHORIZATION).and_then(|v| v.to_str().ok()).and_then(|v| v.strip_prefix("Bearer ")).map(|s| s.trim().to_string());
        let (token, from_cookie) = match bearer { Some(t) => (t, false), None => (cookie(&parts.headers, "wd_session").ok_or(AppError::Unauthorized)?, true) };
        if from_cookie && !matches!(parts.method, Method::GET | Method::HEAD | Method::OPTIONS) {
            let c = cookie(&parts.headers, "wd_csrf");
            let h = parts.headers.get("x-csrf-token").and_then(|v| v.to_str().ok()).map(String::from);
            if c.is_none() || c != h { return Err(AppError::Forbidden("CSRF token missing or invalid".into())); }
        }
        let hash = sha256_hex(token.as_bytes());
        if !st.api_limiter.check(&hash) { return Err(AppError::RateLimited); }
        if token.starts_with("wd_live_") {
            let row: Option<(Uuid, Uuid, String, Vec<String>, String, String, bool, Vec<String>, serde_json::Value)> = sqlx::query_as(
                "SELECT k.user_id, k.org_id, m.role, m.permissions, u.email, u.name, u.is_platform_admin, k.scopes, o.security_policy FROM api_keys k
                 JOIN memberships m ON m.org_id=k.org_id AND m.user_id=k.user_id JOIN users u ON u.id=k.user_id JOIN organizations o ON o.id=k.org_id
                 WHERE k.key_hash=$1 AND k.revoked_at IS NULL AND NOT o.suspended").bind(&hash).fetch_optional(&st.pool).await?;
            let (user_id, org_id, role, permissions, email, name, pa, scopes, policy) = row.ok_or(AppError::Unauthorized)?;
            if !crate::routes::sso::policy_allows_ip(&policy, &client_ip(&parts.headers)) { return Err(AppError::Forbidden("access from this network is not allowed by your organisation".into())); }
            sqlx::query("UPDATE api_keys SET last_used_at=now() WHERE key_hash=$1").bind(&hash).execute(&st.pool).await?;
            if !matches!(parts.method, Method::GET | Method::HEAD | Method::OPTIONS) && !pa { crate::billing::enforce_write_access(&st.pool, org_id, parts.uri.path()).await?; }
            return Ok(Auth { user_id, org_id, role, permissions, email, name, via_api_key: true, is_platform_admin: pa, scopes });
        }
        let row: Option<(Uuid, Uuid, String, Vec<String>, String, String, bool, bool, bool, serde_json::Value, bool)> = sqlx::query_as(
            "SELECT s.user_id, s.org_id, m.role, m.permissions, u.email, u.name, u.is_platform_admin, s.mfa_passed, u.mfa_enabled, o.security_policy, s.via_sso FROM sessions s
             JOIN memberships m ON m.org_id=s.org_id AND m.user_id=s.user_id JOIN users u ON u.id=s.user_id JOIN organizations o ON o.id=s.org_id
             WHERE s.token_hash=$1 AND s.revoked_at IS NULL AND s.expires_at > now() AND (NOT o.suspended OR u.is_platform_admin)").bind(&hash).fetch_optional(&st.pool).await?;
        let (user_id, org_id, role, permissions, email, name, pa, mfa_passed, mfa_enabled, policy, via_sso) = row.ok_or(AppError::Unauthorized)?;
        if mfa_enabled && !mfa_passed { return Err(AppError::Forbidden("MFA verification required".into())); }
        if !crate::routes::sso::policy_allows_ip(&policy, &client_ip(&parts.headers)) { return Err(AppError::Forbidden("access from this network is not allowed by your organisation".into())); }
        // Organisation requires MFA: password sessions without MFA may only reach the MFA setup endpoints.
        let path = parts.uri.path();
        if policy["require_mfa"].as_bool() == Some(true) && !mfa_enabled && !via_sso && !pa && !(path.ends_with("/auth/mfa/setup") || path.ends_with("/auth/mfa/enable") || path.ends_with("/auth/me") || path.ends_with("/auth/logout")) {
            return Err(AppError::Forbidden("MFA_SETUP_REQUIRED: your organisation requires two-factor authentication".into()));
        }
        if !matches!(parts.method, Method::GET | Method::HEAD | Method::OPTIONS) && !pa { crate::billing::enforce_write_access(&st.pool, org_id, path).await?; }
        Ok(Auth { user_id, org_id, role, permissions, email, name, via_api_key: false, is_platform_admin: pa, scopes: vec![] })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn roles() { assert!(role_has("viewer", "read")); assert!(!role_has("viewer", "write")); assert!(role_has("manager", "approve")); assert!(!role_has("member", "approve")); assert!(role_has("admin", "manage_members")); assert!(!role_has("admin", "delete_org")); assert!(role_has("owner", "delete_org")); assert!(!role_has("ghost", "read")); }
    #[test] fn ranks() { assert!(role_rank("owner") > role_rank("admin")); assert!(role_rank("viewer") > role_rank("x")); }
    #[test] fn custom_perm() { let a = Auth { user_id: Uuid::nil(), org_id: Uuid::nil(), role: "member".into(), permissions: vec!["approve".into()], email: String::new(), name: String::new(), via_api_key: false, is_platform_admin: false, scopes: vec![] }; assert!(a.can("approve")); assert!(!a.can("billing")); }
    #[test] fn readonly_api_key() { let a = Auth { user_id: Uuid::nil(), org_id: Uuid::nil(), role: "owner".into(), permissions: vec![], email: String::new(), name: String::new(), via_api_key: true, is_platform_admin: false, scopes: vec!["read".into()] }; assert!(a.can("read")); assert!(!a.can("write")); }
    #[test] fn cookie_parse() { let mut h = axum::http::HeaderMap::new(); h.insert("cookie", "a=1; wd_session=abc; b=2".parse().unwrap()); assert_eq!(cookie(&h, "wd_session").as_deref(), Some("abc")); assert_eq!(cookie(&h, "zz"), None); }
}
