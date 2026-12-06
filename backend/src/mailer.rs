//! Provider-independent email delivery.
//!
//! Every email is first written to `outbox_emails` (status `queued`), then delivered by the
//! durable job queue (`send_email` jobs, retries with exponential backoff). Transports, selected
//! with `MAIL_TRANSPORT`:
//!   * `capture` (default in development): nothing leaves the server; the row is marked
//!     `captured` and is visible in Settings → Mailbox (`/dev/mailbox`).
//!   * `smtp`: any SMTP server via `lettre` (established crate) — Mailpit locally, or a real
//!     relay with `SMTP_HOST/PORT/USERNAME/PASSWORD/TLS` (`none` | `starttls` | `tls`).
//!   * `postmark` / `sendgrid`: transactional HTTP APIs (`MAIL_API_KEY`); untested without
//!     owner credentials, see docs/INTEGRATION_SETUP.md.
//!
//! Duplicate prevention: a row is claimed with `FOR UPDATE SKIP LOCKED`, sent at most once per
//! successful attempt and marked `sent` before the job completes; retried jobs for a `sent`
//! row are no-ops. Each message carries a deterministic `Message-ID: <outbox-id@domain>` so a
//! crash between "provider accepted" and "marked sent" can still be de-duplicated downstream.
use crate::{error::{AppError, AppResult}, render::esc, AppState};
use serde_json::{json, Value};
use sqlx::PgPool;
use uuid::Uuid;

#[derive(Debug, Clone, PartialEq)]
pub enum Transport { Capture, Smtp, Postmark, SendGrid }
pub fn transport() -> Transport {
    match std::env::var("MAIL_TRANSPORT").unwrap_or_default().as_str() { "smtp" => Transport::Smtp, "postmark" => Transport::Postmark, "sendgrid" => Transport::SendGrid, _ => Transport::Capture }
}
fn from_addr() -> String { std::env::var("MAIL_FROM").unwrap_or_else(|_| "Wigmore Doc <no-reply@wigmore.local>".into()) }
fn msgid_domain() -> String { std::env::var("MAIL_MESSAGE_ID_DOMAIN").unwrap_or_else(|_| "wigmore.local".into()) }

/// Classify an email for templates, metrics and the admin panel.
pub fn kind_for(subject: &str) -> &'static str {
    let s = subject.to_lowercase();
    if s.contains("verification code") { "otp" } else if s.starts_with("reminder") || s.contains("reminder:") { "signing_reminder" }
    else if s.contains("please sign") || s.contains("sign:") || s.contains("signature") { "signature_request" } else if s.starts_with("completed") { "completion" }
    else if s.contains("approval") { "approval_request" } else if s.contains("invit") { "invitation" } else if s.contains("payment") || s.contains("receipt") { "payment" }
    else if s.contains("renew") { "renewal_reminder" } else { "generic" }
}

/// Branded HTML version of a plain-text email. All text is escaped; URLs become links.
pub fn branded_html(org_name: &str, brand: &str, subject: &str, body: &str) -> String {
    let brand = if crate::richhtml::css_ok(brand) { brand } else { "#1f3a2e" };
    let url_re = regex::Regex::new(r#"https?://[^\s<>"]+"#).unwrap();
    let paras: Vec<String> = body.split("\n\n").map(|p| {
        let e = esc(p);
        let linked = url_re.replace_all(&e, |c: &regex::Captures| { let u = c[0].trim_end_matches('.'); format!("<a href=\"{u}\" style=\"color:{brand}\">{u}</a>{}", if c[0].ends_with('.') { "." } else { "" }) });
        format!("<p style=\"margin:0 0 14px\">{}</p>", linked.replace('\n', "<br>"))
    }).collect();
    format!(r#"<!doctype html><html><body style="margin:0;background:#f4f2ee;font-family:Helvetica,Arial,sans-serif;color:#1b1d1c"><table role="presentation" width="100%" cellpadding="0" cellspacing="0"><tr><td align="center" style="padding:28px 12px">
<table role="presentation" width="560" cellpadding="0" cellspacing="0" style="max-width:560px;background:#ffffff;border-radius:8px;border-top:4px solid {brand}"><tr><td style="padding:26px 28px">
<div style="font-size:13px;color:#6b6f70;margin-bottom:14px">{org}</div><h1 style="font-size:19px;margin:0 0 16px;font-weight:600">{subject}</h1>
<div style="font-size:14.5px;line-height:1.55">{body}</div></td></tr></table>
<div style="font-size:11px;color:#8a8e8f;margin-top:14px">Sent by {org} via Wigmore Doc</div></td></tr></table></body></html>"#, org = esc(org_name), subject = esc(subject), body = paras.join(""))
}

/// Queue an email for delivery (the only entry point used by the application).
pub async fn queue(pool: &PgPool, org: Option<Uuid>, to: &str, subject: &str, body: &str) -> AppResult<Uuid> {
    if !to.contains('@') || to.len() > 320 || to.contains(['\r', '\n']) { return Err(AppError::BadRequest("invalid recipient email".into())); }
    let subject: String = subject.chars().filter(|c| *c != '\r' && *c != '\n').take(250).collect(); // header injection guard
    let (org_name, brand): (String, String) = match org { Some(o) => sqlx::query_as("SELECT name, brand_color FROM organizations WHERE id=$1").bind(o).fetch_optional(pool).await?.unwrap_or(("Wigmore Doc".into(), "#1f3a2e".into())), None => ("Wigmore Doc".into(), "#1f3a2e".into()) };
    let html = branded_html(&org_name, &brand, &subject, body);
    let id: Uuid = sqlx::query_scalar("INSERT INTO outbox_emails (org_id, to_email, subject, body, html, kind, status) VALUES ($1,$2,$3,$4,$5,$6,'queued') RETURNING id")
        .bind(org).bind(to).bind(&subject).bind(body).bind(&html).bind(kind_for(&subject)).fetch_one(pool).await?;
    sqlx::query("UPDATE outbox_emails SET message_id=$2 WHERE id=$1").bind(id).bind(format!("<{id}@{}>", msgid_domain())).execute(pool).await?;
    crate::worker::enqueue(pool, org, "send_email", json!({"email_id": id}), 0, Some(format!("email:{id}"))).await?;
    Ok(id)
}

/// Job handler. Idempotent: a row already `sent`/`captured` is skipped.
pub async fn deliver(st: &AppState, id: Uuid) -> AppResult<()> {
    let mut tx = st.pool.begin().await?;
    let row: Option<(String, String, String, Option<String>, String, Option<String>, Option<Uuid>)> = sqlx::query_as("SELECT status, to_email, subject, html, body, message_id, org_id FROM outbox_emails WHERE id=$1 FOR UPDATE SKIP LOCKED").bind(id).fetch_optional(&mut *tx).await?;
    let Some((status, to, subject, html, text, mid, org)) = row else { return Ok(()) }; // locked by another worker or gone
    if status == "sent" || status == "captured" { return Ok(()); }
    let t = transport();
    sqlx::query("UPDATE outbox_emails SET attempts=attempts+1, provider=$2 WHERE id=$1").bind(id).bind(format!("{t:?}").to_lowercase()).execute(&mut *tx).await?;
    let mid = mid.unwrap_or_else(|| format!("<{id}@{}>", msgid_domain()));
    let result: Result<Option<String>, String> = match t {
        Transport::Capture => Ok(None),
        Transport::Smtp => send_smtp(&to, &subject, &text, html.as_deref(), &mid).await,
        Transport::Postmark => send_postmark(&to, &subject, &text, html.as_deref(), &mid).await,
        Transport::SendGrid => send_sendgrid(&to, &subject, &text, html.as_deref(), &mid).await,
    };
    match result {
        Ok(pid) => {
            if t != Transport::Capture { if let Some(org) = org {
                let unit = std::env::var("MAIL_UNIT_COST_EUR").unwrap_or_else(|_| "0.0004".into());
                sqlx::query("INSERT INTO usage_records (org_id, metric, quantity, unit_cost_eur) VALUES ($1,'emails',1,$2::numeric)").bind(org).bind(unit).execute(&mut *tx).await?; } }
            sqlx::query("UPDATE outbox_emails SET status=$2, sent_at=now(), provider_message_id=$3, last_error=NULL WHERE id=$1").bind(id).bind(if t == Transport::Capture { "captured" } else { "sent" }).bind(pid).execute(&mut *tx).await?;
            tx.commit().await?; Ok(())
        }
        Err(e) => {
            sqlx::query("UPDATE outbox_emails SET status='failed', last_error=$2 WHERE id=$1").bind(id).bind(&e).execute(&mut *tx).await?;
            tx.commit().await?;
            Err(AppError::Other(anyhow::anyhow!("email {id} delivery failed: {e}"))) // job queue retries with backoff
        }
    }
}

async fn send_smtp(to: &str, subject: &str, text: &str, html: Option<&str>, mid: &str) -> Result<Option<String>, String> {
    use lettre::{message::{header::ContentType, MultiPart, SinglePart}, transport::smtp::authentication::Credentials, AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
    let host = std::env::var("SMTP_HOST").map_err(|_| "SMTP_HOST not set".to_string())?;
    let port: u16 = std::env::var("SMTP_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(587);
    let mut b = Message::builder().from(from_addr().parse().map_err(|e| format!("MAIL_FROM: {e}"))?).to(to.parse().map_err(|e| format!("to: {e}"))?).subject(subject).message_id(Some(mid.to_string()));
    if let Ok(r) = std::env::var("MAIL_REPLY_TO") { b = b.reply_to(r.parse().map_err(|e| format!("reply-to: {e}"))?); }
    let msg = match html {
        Some(h) => b.multipart(MultiPart::alternative().singlepart(SinglePart::builder().header(ContentType::TEXT_PLAIN).body(text.to_string())).singlepart(SinglePart::builder().header(ContentType::TEXT_HTML).body(h.to_string()))),
        None => b.header(ContentType::TEXT_PLAIN).body(text.to_string()),
    }.map_err(|e| e.to_string())?;
    let tls = std::env::var("SMTP_TLS").unwrap_or_else(|_| "starttls".into());
    let mut tr = match tls.as_str() {
        "none" => AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&host),
        "tls" => AsyncSmtpTransport::<Tokio1Executor>::relay(&host).map_err(|e| e.to_string())?,
        _ => AsyncSmtpTransport::<Tokio1Executor>::starttls_relay(&host).map_err(|e| e.to_string())?,
    }.port(port).timeout(Some(std::time::Duration::from_secs(20)));
    if let (Ok(u), Ok(p)) = (std::env::var("SMTP_USERNAME"), std::env::var("SMTP_PASSWORD")) { tr = tr.credentials(Credentials::new(u, p)); }
    let r = tr.build().send(msg).await.map_err(|e| e.to_string())?;
    let first = r.message().next().map(String::from); Ok(first)
}

async fn send_postmark(to: &str, subject: &str, text: &str, html: Option<&str>, mid: &str) -> Result<Option<String>, String> {
    let key = std::env::var("MAIL_API_KEY").map_err(|_| "MAIL_API_KEY not set".to_string())?;
    let r = reqwest::Client::new().post("https://api.postmarkapp.com/email").header("X-Postmark-Server-Token", key).header("Accept", "application/json")
        .json(&json!({"From": from_addr(), "To": to, "Subject": subject, "TextBody": text, "HtmlBody": html, "Headers": [{"Name": "Message-ID", "Value": mid}], "MessageStream": "outbound"}))
        .timeout(std::time::Duration::from_secs(20)).send().await.map_err(|e| e.to_string())?;
    let status = r.status(); let v: Value = r.json().await.unwrap_or(Value::Null);
    if !status.is_success() { return Err(format!("postmark {status}: {}", v["Message"])); }
    Ok(v["MessageID"].as_str().map(String::from))
}

async fn send_sendgrid(to: &str, subject: &str, text: &str, html: Option<&str>, mid: &str) -> Result<Option<String>, String> {
    let key = std::env::var("MAIL_API_KEY").map_err(|_| "MAIL_API_KEY not set".to_string())?;
    let from = from_addr(); let email = from.split('<').nth(1).map(|x| x.trim_end_matches('>')).unwrap_or(&from).to_string();
    let mut content = vec![json!({"type": "text/plain", "value": text})]; if let Some(h) = html { content.push(json!({"type": "text/html", "value": h})); }
    let r = reqwest::Client::new().post("https://api.sendgrid.com/v3/mail/send").bearer_auth(key)
        .json(&json!({"personalizations": [{"to": [{"email": to}]}], "from": {"email": email}, "subject": subject, "content": content, "headers": {"Message-ID": mid}}))
        .timeout(std::time::Duration::from_secs(20)).send().await.map_err(|e| e.to_string())?;
    if !r.status().is_success() { return Err(format!("sendgrid {}", r.status())); }
    Ok(r.headers().get("x-message-id").and_then(|v| v.to_str().ok()).map(String::from))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn classifies() { assert_eq!(kind_for("Your Wigmore Doc verification code"), "otp"); assert_eq!(kind_for("Completed: “X”"), "completion"); assert_eq!(kind_for("Please sign: X"), "signature_request"); assert_eq!(kind_for("Hello"), "generic"); }
    #[test] fn html_escapes_and_links() {
        let h = branded_html("Acme <b>", "#123456", "Hi <x>", "Open https://app.example/sign/abc. <script>alert(1)</script>\n\nThanks");
        assert!(h.contains("Acme &lt;b&gt;")); assert!(h.contains("Hi &lt;x&gt;")); assert!(!h.contains("<script>"));
        assert!(h.contains("<a href=\"https://app.example/sign/abc\"")); assert!(h.contains("border-top:4px solid #123456"));
    }
    #[test] fn bad_brand_colour_ignored() { assert!(branded_html("A", "red;}</style>", "s", "b").contains("#1f3a2e")); }
}
