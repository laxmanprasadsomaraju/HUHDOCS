//! SMS delivery for signer one-time codes.
//!
//! `SMS_PROVIDER=twilio` (Messages API; `TWILIO_ACCOUNT_SID`, `TWILIO_AUTH_TOKEN`, and
//! `TWILIO_FROM` or `TWILIO_MESSAGING_SERVICE_SID`) or `SMS_PROVIDER=capture` (development only:
//! messages are stored server-side and never leave the machine; refused in production).
//! When unset, SMS authentication is unavailable and documents using it cannot be sent.
//! Only a redacted body (digits masked) is persisted for twilio deliveries.
use crate::{connectors, error::{AppError, AppResult}, AppState};
use uuid::Uuid;

pub fn provider() -> Option<String> { std::env::var("SMS_PROVIDER").ok().filter(|p| p == "twilio" || p == "capture") }
pub fn available() -> bool {
    match provider().as_deref() {
        Some("twilio") => std::env::var("TWILIO_ACCOUNT_SID").is_ok() && std::env::var("TWILIO_AUTH_TOKEN").is_ok() && (std::env::var("TWILIO_FROM").is_ok() || std::env::var("TWILIO_MESSAGING_SERVICE_SID").is_ok()),
        Some("capture") => true,
        _ => false,
    }
}

/// E.164: + then 8–15 digits, first digit non-zero.
pub fn valid_e164(p: &str) -> bool { let re = regex::Regex::new(r"^\+[1-9][0-9]{7,14}$").unwrap(); re.is_match(p) }
pub fn mask_phone(p: &str) -> String { if p.len() < 6 { return "***".into(); } format!("{}•••{}", &p[..3], &p[p.len() - 2..]) }
fn redact(body: &str) -> String { body.chars().map(|c| if c.is_ascii_digit() { '•' } else { c }).collect() }

pub async fn send(st: &AppState, org: Uuid, to: &str, body: &str) -> AppResult<()> {
    if !valid_e164(to) { return Err(AppError::BadRequest("recipient phone must be in E.164 format (+353…)".into())); }
    match provider().as_deref() {
        Some("capture") => {
            if crate::is_production() { return Err(AppError::BadRequest("SMS capture mode is not allowed in production".into())); }
            sqlx::query("INSERT INTO sms_messages (org_id, to_number, body_redacted, provider, status) VALUES ($1,$2,$3,'capture','captured')").bind(org).bind(to).bind(body).execute(&st.pool).await?;
            Ok(())
        }
        Some("twilio") if available() => {
            let sid = std::env::var("TWILIO_ACCOUNT_SID").unwrap(); let tok = std::env::var("TWILIO_AUTH_TOKEN").unwrap();
            let mut form = vec![("To", to.to_string()), ("Body", body.to_string())];
            match std::env::var("TWILIO_MESSAGING_SERVICE_SID") { Ok(m) => form.push(("MessagingServiceSid", m)), Err(_) => form.push(("From", std::env::var("TWILIO_FROM").unwrap_or_default())) }
            let url = connectors::provider_url(&format!("https://api.twilio.com/2010-04-01/Accounts/{sid}/Messages.json"));
            let r = connectors::send(|| reqwest::Client::new().post(&url).basic_auth(&sid, Some(&tok)).form(&form), 3).await.map_err(AppError::BadRequest)?;
            let ok = (200..300).contains(&r.status);
            sqlx::query("INSERT INTO sms_messages (org_id, to_number, body_redacted, provider, provider_ref, status) VALUES ($1,$2,$3,'twilio',$4,$5)")
                .bind(org).bind(mask_phone(to)).bind(redact(body)).bind(r.body["sid"].as_str()).bind(if ok { r.body["status"].as_str().unwrap_or("queued").to_string() } else { format!("error {}", r.status) }).execute(&st.pool).await?;
            if !ok { return Err(AppError::BadRequest(format!("SMS provider returned HTTP {}: {}", r.status, r.body["message"].as_str().unwrap_or("")))); }
            Ok(())
        }
        _ => Err(AppError::BadRequest("SMS is not configured on this server (SMS_PROVIDER)".into())),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn e164() { assert!(valid_e164("+353871234567")); assert!(valid_e164("+14155550100")); assert!(!valid_e164("0871234567")); assert!(!valid_e164("+0123456789")); assert!(!valid_e164("+35387 123")); assert!(!valid_e164("+1234")); }
    #[test] fn masking() { assert_eq!(mask_phone("+353871234567"), "+35•••67"); assert_eq!(redact("Your code is 123456."), "Your code is ••••••."); }
}
