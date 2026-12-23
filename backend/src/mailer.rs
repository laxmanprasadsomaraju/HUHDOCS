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
pub fn branded_html(org_name: &str, brand: &str, subject: &str, body: &str) -> String { branded_html_kit(org_name, brand, None, "", subject, body) }

/// Same, with the default brand kit's logo (https only) and postal address in the footer.
pub fn branded_html_kit(org_name: &str, brand: &str, logo: Option<&str>, address: &str, subject: &str, body: &str) -> String {
    let brand = if crate::richhtml::css_ok(brand) { brand } else { "#1f3a2e" };
    let url_re = regex::Regex::new(r#"https?://[^\s<>"]+"#).unwrap();
    let paras: Vec<String> = body.split("\n\n").map(|p| {
        let e = esc(p);
        let linked = url_re.replace_all(&e, |c: &regex::Captures| { let u = c[0].trim_end_matches('.'); format!("<a href=\"{u}\" style=\"color:{brand}\">{u}</a>{}", if c[0].ends_with('.') { "." } else { "" }) });
        format!("<p style=\"margin:0 0 14px\">{}</p>", linked.replace('\n', "<br>"))
    }).collect();
    format!(r#"<!doctype html><html><body style="margin:0;background:#f4f2ee;font-family:Helvetica,Arial,sans-serif;color:#1b1d1c"><table role="presentation" width="100%" cellpadding="0" cellspacing="0"><tr><td align="center" style="padding:28px 12px">
<table role="presentation" width="560" cellpadding="0" cellspacing="0" style="max-width:560px;background:#ffffff;border-radius:8px;border-top:4px solid {brand}"><tr><td style="padding:26px 28px">
{head}<h1 style="font-size:19px;margin:0 0 16px;font-weight:600">{subject}</h1>
<div style="font-size:14.5px;line-height:1.55">{body}</div></td></tr></table>
<div style="font-size:11px;color:#8a8e8f;margin-top:14px">Sent by {org} via Wigmore Doc{addr}</div></td></tr></table></body></html>"#, org = esc(org_name), subject = esc(subject), body = paras.join(""),
        head = match logo.filter(|l| l.starts_with("https://")) { Some(l) => format!("<div style=\"margin-bottom:16px\"><img src=\"{}\" alt=\"{}\" style=\"max-width:160px;max-height:48px;height:auto;border:0\"></div>", esc(l), esc(org_name)), None => format!("<div style=\"font-size:13px;color:#6b6f70;margin-bottom:14px\">{}</div>", esc(org_name)) },
        addr = if address.trim().is_empty() { String::new() } else { format!("<br>{}", esc(address).replace('\n', " · ")) })
}

/// Queue an email for delivery (the only entry point used by the application).
pub async fn queue(pool: &PgPool, org: Option<Uuid>, to: &str, subject: &str, body: &str) -> AppResult<Uuid> {
    if !to.contains('@') || to.len() > 320 || to.contains(['\r', '\n']) { return Err(AppError::BadRequest("invalid recipient email".into())); }
    let subject: String = subject.chars().filter(|c| *c != '\r' && *c != '\n').take(250).collect(); // header injection guard
    let (org_name, brand): (String, String) = match org { Some(o) => sqlx::query_as("SELECT name, brand_color FROM organizations WHERE id=$1").bind(o).fetch_optional(pool).await?.unwrap_or(("Wigmore Doc".into(), "#1f3a2e".into())), None => ("Wigmore Doc".into(), "#1f3a2e".into()) };
    let kit: Option<(Option<String>, String)> = match org { Some(o) => sqlx::query_as("SELECT logo_url, company_address FROM brand_kits WHERE org_id=$1 AND is_default").bind(o).fetch_optional(pool).await?, None => None };
    let html = match &kit { Some((logo, addr)) => branded_html_kit(&org_name, &brand, logo.as_deref(), addr, &subject, body), None => branded_html(&org_name, &brand, &subject, body) };
    let id: Uuid = sqlx::query_scalar("INSERT INTO outbox_emails (org_id, to_email, subject, body, html, kind, status) VALUES ($1,$2,$3,$4,$5,$6,'queued') RETURNING id")
        .bind(org).bind(to).bind(&subject).bind(body).bind(&html).bind(kind_for(&subject)).fetch_one(pool).await?;
    sqlx::query("UPDATE outbox_emails SET message_id=$2 WHERE id=$1").bind(id).bind(format!("<{id}@{}>", msgid_domain())).execute(pool).await?;
    crate::worker::enqueue(pool, org, "send_email", json!({"email_id": id}), 0, Some(format!("email:{id}"))).await?;
    Ok(id)
}

pub struct CampaignEmail<'a> {
    pub to: &'a str, pub subject: &'a str, pub text: &'a str, pub html: &'a str, pub from_name: &'a str, pub reply_to: Option<&'a str>,
    /// `[{"name","value"}]`, e.g. List-Unsubscribe
    pub headers: &'a Value,
    /// `[{"filename","content_type","key"}]` (storage keys owned by the org)
    pub attachments: &'a Value,
    /// email_campaign_recipients.id, or nil for test sends
    pub recipient_id: Uuid,
    /// Further To addresses (direct emails), CC and BCC. Validated by the caller.
    pub to_extra: &'a [String], pub cc: &'a [String], pub bcc: &'a [String],
}

/// Queue a pre-rendered campaign email (own HTML, headers, attachments, display name).
pub async fn queue_campaign(pool: &PgPool, org: Uuid, e: &CampaignEmail<'_>) -> AppResult<Uuid> {
    if !e.to.contains('@') || e.to.len() > 320 || e.to.contains(['\r', '\n']) { return Err(AppError::BadRequest("invalid recipient email".into())); }
    let clean = |v: &str, n: usize| v.chars().filter(|c| *c != '\r' && *c != '\n' && *c != '"' && *c != '<' && *c != '>').take(n).collect::<String>();
    for a in e.to_extra.iter().chain(e.cc).chain(e.bcc) { if !super::routes::valid_email(a) { return Err(AppError::BadRequest(format!("invalid address {a}"))); } }
    let id: Uuid = sqlx::query_scalar("INSERT INTO outbox_emails (org_id, to_email, subject, body, html, kind, status, headers, attachments, from_name, reply_to, campaign_recipient_id, to_extra, cc, bcc) VALUES ($1,$2,$3,$4,$5,'campaign','queued',$6,$7,$8,$9,$10,$11,$12,$13) RETURNING id")
        .bind(org).bind(e.to).bind(clean(e.subject, 250)).bind(e.text).bind(e.html).bind(e.headers).bind(e.attachments).bind(Some(clean(e.from_name, 80)).filter(|s| !s.is_empty()))
        .bind(e.reply_to.filter(|r| super::routes::valid_email(r))).bind(Some(e.recipient_id).filter(|r| !r.is_nil())).bind(e.to_extra).bind(e.cc).bind(e.bcc).fetch_one(pool).await?;
    sqlx::query("UPDATE outbox_emails SET message_id=$2 WHERE id=$1").bind(id).bind(format!("<{id}@{}>", msgid_domain())).execute(pool).await?;
    crate::worker::enqueue(pool, Some(org), "send_email", json!({"email_id": id}), 0, Some(format!("email:{id}"))).await?;
    Ok(id)
}

/// Everything beyond to/subject/body that a message can carry.
#[derive(Default)]
pub struct Extra { pub from_name: Option<String>, pub reply_to: Option<String>, pub headers: Vec<(String, String)>, pub attachments: Vec<(String, String, Vec<u8>)>, pub to_extra: Vec<String>, pub cc: Vec<String>, pub bcc: Vec<String> }

/// Job handler. Idempotent: a row already `sent`/`captured` is skipped.
pub async fn deliver(st: &AppState, id: Uuid) -> AppResult<()> {
    let mut tx = st.pool.begin().await?;
    let row: Option<(String, String, String, Option<String>, String, Option<String>, Option<Uuid>)> = sqlx::query_as("SELECT status, to_email, subject, html, body, message_id, org_id FROM outbox_emails WHERE id=$1 FOR UPDATE SKIP LOCKED").bind(id).fetch_optional(&mut *tx).await?;
    let Some((status, to, subject, html, text, mid, org)) = row else { return Ok(()) }; // locked by another worker or gone
    if status == "sent" || status == "captured" { return Ok(()); }
    let (hdrs, atts, from_name, reply_to, crid, to_extra, cc, bcc): (Value, Value, Option<String>, Option<String>, Option<Uuid>, Vec<String>, Vec<String>, Vec<String>) = sqlx::query_as("SELECT headers, attachments, from_name, reply_to, campaign_recipient_id, to_extra, cc, bcc FROM outbox_emails WHERE id=$1").bind(id).fetch_one(&mut *tx).await?;
    let mut extra = Extra { from_name, reply_to, to_extra, cc, bcc, ..Default::default() };
    for h in hdrs.as_array().cloned().unwrap_or_default() { if let (Some(n), Some(v)) = (h["name"].as_str(), h["value"].as_str()) { if !v.contains(['\r', '\n']) && n.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') { extra.headers.push((n.into(), v.into())); } } }
    if let Some(o) = org { for a in atts.as_array().cloned().unwrap_or_default() {
        let key = a["key"].as_str().unwrap_or("");
        let bytes = crate::routes::documents::read_object(st, o, key).await.map_err(|_| AppError::Other(anyhow::anyhow!("attachment {key} missing")))?;
        extra.attachments.push((a["filename"].as_str().unwrap_or("attachment.pdf").into(), a["content_type"].as_str().unwrap_or("application/pdf").into(), bytes));
    } }
    let t = transport();
    sqlx::query("UPDATE outbox_emails SET attempts=attempts+1, provider=$2 WHERE id=$1").bind(id).bind(format!("{t:?}").to_lowercase()).execute(&mut *tx).await?;
    let mid = mid.unwrap_or_else(|| format!("<{id}@{}>", msgid_domain()));
    let result: Result<Option<String>, String> = match t {
        Transport::Capture => Ok(None),
        Transport::Smtp => send_smtp(&to, &subject, &text, html.as_deref(), &mid, &extra).await,
        Transport::Postmark => send_postmark(&to, &subject, &text, html.as_deref(), &mid, &extra).await,
        Transport::SendGrid => send_sendgrid(&to, &subject, &text, html.as_deref(), &mid, &extra).await,
    };
    match result {
        Ok(pid) => {
            if t != Transport::Capture { if let Some(org) = org {
                let unit = std::env::var("MAIL_UNIT_COST_EUR").unwrap_or_else(|_| "0.0004".into());
                sqlx::query("INSERT INTO usage_records (org_id, metric, quantity, unit_cost_eur) VALUES ($1,'emails',1,$2::numeric)").bind(org).bind(unit).execute(&mut *tx).await?; } }
            sqlx::query("UPDATE outbox_emails SET status=$2, sent_at=now(), provider_message_id=$3, last_error=NULL WHERE id=$1").bind(id).bind(if t == Transport::Capture { "captured" } else { "sent" }).bind(pid).execute(&mut *tx).await?;
            if let Some(r) = crid { sqlx::query("UPDATE email_campaign_recipients SET status='sent', sent_at=now(), error=NULL WHERE id=$1").bind(r).execute(&mut *tx).await?; }
            tx.commit().await?; Ok(())
        }
        Err(e) => {
            sqlx::query("UPDATE outbox_emails SET status='failed', last_error=$2 WHERE id=$1").bind(id).bind(&e).execute(&mut *tx).await?;
            if let Some(r) = crid { sqlx::query("UPDATE email_campaign_recipients SET status='failed', error=$2 WHERE id=$1").bind(r).bind(&e).execute(&mut *tx).await?; }
            tx.commit().await?;
            Err(AppError::Other(anyhow::anyhow!("email {id} delivery failed: {e}"))) // job queue retries with backoff
        }
    }
}

/// "Brand <no-reply@x>" with the display name replaced by a campaign's sender name.
fn from_with_name(name: Option<&str>) -> String {
    let f = from_addr();
    match name.filter(|n| !n.trim().is_empty()) { Some(n) => { let addr = f.split('<').nth(1).map(|x| x.trim_end_matches('>').to_string()).unwrap_or(f.clone()); format!("{} <{addr}>", n.replace(['"', '<', '>', ',', ';'], "")) } None => f }
}

async fn send_smtp(to: &str, subject: &str, text: &str, html: Option<&str>, mid: &str, x: &Extra) -> Result<Option<String>, String> {
    use lettre::{message::{header::{ContentType, HeaderName, HeaderValue}, Attachment, MultiPart, SinglePart}, transport::smtp::authentication::Credentials, AsyncSmtpTransport, AsyncTransport, Message, Tokio1Executor};
    let host = std::env::var("SMTP_HOST").map_err(|_| "SMTP_HOST not set".to_string())?;
    let port: u16 = std::env::var("SMTP_PORT").ok().and_then(|p| p.parse().ok()).unwrap_or(587);
    let mut b = Message::builder().from(from_with_name(x.from_name.as_deref()).parse().map_err(|e| format!("MAIL_FROM: {e}"))?).to(to.parse().map_err(|e| format!("to: {e}"))?).subject(subject).message_id(Some(mid.to_string()));
    if let Some(r) = x.reply_to.clone().or_else(|| std::env::var("MAIL_REPLY_TO").ok()) { b = b.reply_to(r.parse().map_err(|e| format!("reply-to: {e}"))?); }
    for a in &x.to_extra { b = b.to(a.parse().map_err(|e| format!("to: {e}"))?); }
    for a in &x.cc { b = b.cc(a.parse().map_err(|e| format!("cc: {e}"))?); }
    for a in &x.bcc { b = b.bcc(a.parse().map_err(|e| format!("bcc: {e}"))?); }
    let alt = |h: &str| MultiPart::alternative().singlepart(SinglePart::builder().header(ContentType::TEXT_PLAIN).body(text.to_string())).singlepart(SinglePart::builder().header(ContentType::TEXT_HTML).body(h.to_string()));
    let mut msg = match (html, x.attachments.is_empty()) {
        (Some(h), true) => b.multipart(alt(h)),
        (Some(h), false) => { let mut m = MultiPart::mixed().multipart(alt(h)); for (n, ct, bytes) in &x.attachments { m = m.singlepart(Attachment::new(n.clone()).body(bytes.clone(), ContentType::parse(ct).map_err(|e| e.to_string())?)); } b.multipart(m) }
        (None, _) => b.header(ContentType::TEXT_PLAIN).body(text.to_string()),
    }.map_err(|e| e.to_string())?;
    for (n, v) in &x.headers { msg.headers_mut().insert_raw(HeaderValue::new(HeaderName::new_from_ascii(n.clone()).map_err(|e| e.to_string())?, v.clone())); }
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

async fn send_postmark(to: &str, subject: &str, text: &str, html: Option<&str>, mid: &str, x: &Extra) -> Result<Option<String>, String> {
    use base64::Engine;
    let mut headers = vec![json!({"Name": "Message-ID", "Value": mid})]; for (n, v) in &x.headers { headers.push(json!({"Name": n, "Value": v})); }
    let atts: Vec<Value> = x.attachments.iter().map(|(n, ct, b)| json!({"Name": n, "ContentType": ct, "Content": base64::engine::general_purpose::STANDARD.encode(b)})).collect();
    let key = std::env::var("MAIL_API_KEY").map_err(|_| "MAIL_API_KEY not set".to_string())?;
    let r = reqwest::Client::new().post("https://api.postmarkapp.com/email").header("X-Postmark-Server-Token", key).header("Accept", "application/json")
        .json(&json!({"From": from_with_name(x.from_name.as_deref()), "To": std::iter::once(to.to_string()).chain(x.to_extra.iter().cloned()).collect::<Vec<_>>().join(","), "Cc": (!x.cc.is_empty()).then(|| x.cc.join(",")), "Bcc": (!x.bcc.is_empty()).then(|| x.bcc.join(",")), "ReplyTo": x.reply_to, "Subject": subject, "TextBody": text, "HtmlBody": html, "Headers": headers, "Attachments": atts, "MessageStream": if x.headers.iter().any(|(n, _)| n == "List-Unsubscribe") { "broadcast" } else { "outbound" }}))
        .timeout(std::time::Duration::from_secs(20)).send().await.map_err(|e| e.to_string())?;
    let status = r.status(); let v: Value = r.json().await.unwrap_or(Value::Null);
    if !status.is_success() { return Err(format!("postmark {status}: {}", v["Message"])); }
    Ok(v["MessageID"].as_str().map(String::from))
}

async fn send_sendgrid(to: &str, subject: &str, text: &str, html: Option<&str>, mid: &str, x: &Extra) -> Result<Option<String>, String> {
    use base64::Engine;
    let mut hdrs = serde_json::Map::new(); hdrs.insert("Message-ID".into(), json!(mid)); for (n, v) in &x.headers { hdrs.insert(n.clone(), json!(v)); }
    let atts: Vec<Value> = x.attachments.iter().map(|(n, ct, b)| json!({"filename": n, "type": ct, "content": base64::engine::general_purpose::STANDARD.encode(b)})).collect();
    let key = std::env::var("MAIL_API_KEY").map_err(|_| "MAIL_API_KEY not set".to_string())?;
    let from = from_addr(); let email = from.split('<').nth(1).map(|x| x.trim_end_matches('>')).unwrap_or(&from).to_string();
    let name = x.from_name.clone().unwrap_or_default();
    let mut content = vec![json!({"type": "text/plain", "value": text})]; if let Some(h) = html { content.push(json!({"type": "text/html", "value": h})); }
    let r = reqwest::Client::new().post("https://api.sendgrid.com/v3/mail/send").bearer_auth(key)
        .json(&{ let mut pers = json!({"to": std::iter::once(to.to_string()).chain(x.to_extra.iter().cloned()).map(|e| json!({"email": e})).collect::<Vec<_>>()});
            if !x.cc.is_empty() { pers["cc"] = json!(x.cc.iter().map(|e| json!({"email": e})).collect::<Vec<_>>()); } if !x.bcc.is_empty() { pers["bcc"] = json!(x.bcc.iter().map(|e| json!({"email": e})).collect::<Vec<_>>()); }
            let mut body = json!({"personalizations": [pers], "from": {"email": email, "name": name}, "subject": subject, "content": content, "headers": hdrs});
            if let Some(r) = &x.reply_to { body["reply_to"] = json!({"email": r}); } if !atts.is_empty() { body["attachments"] = json!(atts); } body })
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
