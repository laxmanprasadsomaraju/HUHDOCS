//! E-signature workflow.
//!
//! * The exact revision presented for signing is frozen on send: an immutable
//!   `document_versions` row (DB trigger blocks updates) and `frozen_hash` =
//!   SHA-256 of canonical content + variables. Every signer event records that hash.
//! * Recipient links carry a random 48-char token; only its SHA-256 is stored. Tokens are
//!   short-lived, rotated on reminder, and invalidated on signature/decline/void.
//! * Signature levels: SES (default). AES-grade controls (OTP/access-code authentication,
//!   unique link, tamper-evident evidence) are available but Wigmore Doc does NOT claim
//!   AES/QES certification. QES requires a configured Qualified Trust Service Provider
//!   (`QTSP_PROVIDER`), otherwise sending a QES document is refused.
use super::*;
use crate::{audit, auth::{client_ip, Auth}, lifecycle, render, security::*};
use axum::{extract::{Path, State}, http::{header, HeaderMap}, response::IntoResponse, routing::{get, post}};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/documents/{id}/recipients", post(set_recipients))
        .route("/documents/{id}/send", post(send))
        .route("/documents/{id}/remind", post(remind))
        .route("/documents/{id}/certificate", get(certificate))
        .route("/documents/{id}/verify", get(verify))
        .route("/public/sign/{token}", get(open))
        .route("/public/sign/{token}/otp", post(send_otp))
        .route("/public/sign/{token}/verify", post(verify_identity))
        .route("/public/sign/{token}/complete", post(complete))
        .route("/public/sign/{token}/decline", post(decline))
        .route("/public/completed/{token}", get(download_completed))
        .route("/public/completed/{token}/email", post(email_completed))
}

async fn set_recipients(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let status: Option<String> = sqlx::query_scalar("SELECT status FROM documents WHERE id=$1 AND org_id=$2 AND deleted_at IS NULL").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let status = status.ok_or(AppError::NotFound)?;
    if !["draft", "approved", "awaiting_approval"].contains(&status.as_str()) { return Err(AppError::Conflict("recipients can only be changed before sending".into())); }
    let list = b.get("recipients").and_then(|r| r.as_array()).cloned().unwrap_or_default();
    if list.is_empty() || list.len() > 50 { return Err(AppError::BadRequest("provide 1–50 recipients".into())); }
    let mut tx = st.pool.begin().await?;
    // Upsert by email: recipients that stay keep their id (and the fields placed for them).
    let kind: String = sqlx::query_scalar("SELECT kind FROM documents WHERE id=$1").bind(id).fetch_one(&mut *tx).await?;
    let keep: Vec<String> = list.iter().filter_map(|r| s(r, "email").map(|e| e.to_lowercase())).collect();
    sqlx::query("DELETE FROM recipients WHERE document_id=$1 AND org_id=$2 AND NOT (email = ANY($3))").bind(id).bind(a.org_id).bind(&keep).execute(&mut *tx).await?;
    let mut ids = vec![];
    for (i, r) in list.iter().enumerate() {
        let email = req_s(r, "email")?.to_lowercase();
        if !valid_email(&email) { return Err(AppError::BadRequest(format!("invalid email: {email}"))); }
        let auth_method = s(r, "auth_method").unwrap_or_else(|| "email_link".into());
        if let Some(p) = s(r, "phone") { if !crate::sms::valid_e164(&p) { return Err(AppError::BadRequest(format!("phone for {email} must be E.164 (+353…)"))); } }
        let code_hash = match (auth_method.as_str(), s(r, "access_code")) { ("access_code", Some(c)) if c.len() >= 4 => Some(hash_password(&c)?), ("access_code", _) => return Err(AppError::BadRequest("access_code (≥4 chars) required".into())), _ => None };
        let contact = s(r, "contact_id").map(|c| parse_uuid(&c)).transpose()?;
        let deadline: Option<chrono::DateTime<chrono::Utc>> = s(r, "deadline").map(|d| d.parse()).transpose().map_err(|_| AppError::BadRequest("deadline must be RFC 3339".into()))?;
        let existing: Option<Uuid> = sqlx::query_scalar("SELECT id FROM recipients WHERE document_id=$1 AND org_id=$2 AND email=$3").bind(id).bind(a.org_id).bind(&email).fetch_optional(&mut *tx).await?;
        if let Some(rid) = existing {
            sqlx::query("UPDATE recipients SET name=$2, role=$3, signing_order=$4, auth_method=$5, access_code_hash=coalesce($6, access_code_hash), deadline=$7, contact_id=(SELECT id FROM contacts WHERE id=$8 AND org_id=$9), phone=$10 WHERE id=$1")
                .bind(rid).bind(req_s(r, "name")?).bind(s(r, "role").unwrap_or_else(|| "signer".into())).bind(r.get("signing_order").and_then(|x| x.as_i64()).unwrap_or(i as i64 + 1) as i32)
                .bind(&auth_method).bind(code_hash).bind(deadline).bind(contact).bind(a.org_id).bind(s(r, "phone"))
                .execute(&mut *tx).await.map_err(|e| match e { sqlx::Error::Database(d) if d.is_check_violation() => AppError::BadRequest("invalid role or auth_method".into()), o => o.into() })?;
            if s(r, "role").unwrap_or_else(|| "signer".into()) != "signer" { sqlx::query("DELETE FROM signature_fields WHERE recipient_id=$1").bind(rid).execute(&mut *tx).await?; }
            sqlx::query("UPDATE recipients SET template_role=$2 WHERE id=$1").bind(rid).bind(s(r, "template_role")).execute(&mut *tx).await?;
            ids.push(rid); continue;
        }
        let rid: Uuid = sqlx::query_scalar("INSERT INTO recipients (org_id, document_id, contact_id, name, email, role, signing_order, auth_method, access_code_hash, deadline, phone) VALUES ($1,$2,(SELECT id FROM contacts WHERE id=$3 AND org_id=$1),$4,$5,$6,$7,$8,$9,$10,$11) RETURNING id")
            .bind(a.org_id).bind(id).bind(contact).bind(req_s(r, "name")?).bind(&email).bind(s(r, "role").unwrap_or_else(|| "signer".into()))
            .bind(r.get("signing_order").and_then(|x| x.as_i64()).unwrap_or(i as i64 + 1) as i32).bind(&auth_method).bind(code_hash).bind(deadline).bind(s(r, "phone"))
            .fetch_one(&mut *tx).await.map_err(|e| match e { sqlx::Error::Database(d) if d.is_check_violation() => AppError::BadRequest("invalid role or auth_method".into()), o => o.into() })?;
        sqlx::query("UPDATE recipients SET template_role=$2 WHERE id=$1").bind(rid).bind(s(r, "template_role")).execute(&mut *tx).await?;
        let role = s(r, "role").unwrap_or_else(|| "signer".into());
        if role == "signer" && (kind != "pdf" || r.get("fields").is_some()) {
            let fields = r.get("fields").and_then(|f| f.as_array()).cloned().unwrap_or_else(|| vec![json!({"kind":"signature","label":"Signature"}), json!({"kind":"date","label":"Date signed","required":false})]);
            for f in fields {
                sqlx::query("INSERT INTO signature_fields (org_id, document_id, recipient_id, kind, label, required, options) VALUES ($1,$2,$3,$4,$5,$6,$7)")
                    .bind(a.org_id).bind(id).bind(rid).bind(s(&f, "kind").unwrap_or_else(|| "signature".into())).bind(s(&f, "label").unwrap_or_default())
                    .bind(f.get("required").and_then(|x| x.as_bool()).unwrap_or(true)).bind(f.get("options").and_then(|o| o.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>()).unwrap_or_default())
                    .execute(&mut *tx).await.map_err(|e| match e { sqlx::Error::Database(d) if d.is_check_violation() => AppError::BadRequest("invalid field kind".into()), o => o.into() })?;
            }
        }
        ids.push(rid);
    }
    if let Some(m) = s(&b, "signing_mode") { sqlx::query("UPDATE documents SET signing_mode=$3 WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(m).execute(&mut *tx).await.map_err(|_| AppError::BadRequest("invalid signing_mode".into()))?; }
    tx.commit().await?;
    Ok(Json(json!({"recipient_ids": ids})))
}

pub async fn issue_link(st: &AppState, org: Uuid, rid: Uuid, days: i64) -> AppResult<String> {
    let token = random_token(48);
    sqlx::query("UPDATE recipients SET token_hash=$3, token_expires_at=now() + make_interval(days => $4::int), status=CASE WHEN status='pending' THEN 'sent' ELSE status END WHERE id=$1 AND org_id=$2")
        .bind(rid).bind(org).bind(sha256_hex(token.as_bytes())).bind(days as i32).execute(&st.pool).await?;
    Ok(format!("{}/sign/{}", st.cfg.public_app_url, token))
}

/// Sends links to the recipients whose turn it is. Sequential: lowest unsigned order group.
pub async fn dispatch_next(st: &AppState, org: Uuid, doc: Uuid, message: &str) -> AppResult<Vec<(String, String)>> {
    let (mode, title, sender, delivery): (String, String, String, String) = sqlx::query_as("SELECT d.signing_mode, d.title, coalesce(u.name, o.name), d.delivery FROM documents d JOIN organizations o ON o.id=d.org_id LEFT JOIN users u ON u.id=d.owner_id WHERE d.id=$1 AND d.org_id=$2").bind(doc).bind(org).fetch_one(&st.pool).await?;
    let next_order: Option<i32> = sqlx::query_scalar("SELECT min(signing_order) FROM recipients WHERE document_id=$1 AND org_id=$2 AND role IN ('signer','approver') AND status NOT IN ('signed')").bind(doc).bind(org).fetch_one(&st.pool).await?;
    let targets: Vec<(Uuid, String, String)> = if mode == "parallel" {
        sqlx::query_as("SELECT id, name, email FROM recipients WHERE document_id=$1 AND org_id=$2 AND role IN ('signer','approver') AND status='pending'").bind(doc).bind(org).fetch_all(&st.pool).await?
    } else {
        sqlx::query_as("SELECT id, name, email FROM recipients WHERE document_id=$1 AND org_id=$2 AND role IN ('signer','approver') AND status='pending' AND signing_order=$3").bind(doc).bind(org).bind(next_order.unwrap_or(-1)).fetch_all(&st.pool).await?
    };
    let mut links = vec![];
    for (rid, name, email) in targets {
        let link = issue_link(st, org, rid, 14).await?;
        match delivery.as_str() {
            "none" => {}
            "sms" => {
                let phone: Option<String> = sqlx::query_scalar("SELECT phone FROM recipients WHERE id=$1").bind(rid).fetch_one(&st.pool).await?;
                let phone = phone.ok_or(AppError::BadRequest(format!("{name} has no mobile number for SMS delivery")))?;
                crate::sms::send(st, org, &phone, &format!("{sender} sent you “{title}” to sign: {link}")).await?;
            }
            _ => {
                super::email(&st.pool, Some(org), &email, &format!("{sender} sent you “{title}” to sign"), &format!("Hi {name},\n\n{message}\n\nReview and sign: {link}\n\nThis secure link expires in 14 days. Do not forward it.")).await?;
                meter(&st.pool, org, "emails", 1, "0.0010").await?;
            }
        }
        links.push((email, link));
    }
    Ok(links)
}

async fn send(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    Ok(Json(send_document(&st, &a, id, &b).await?))
}

/// Freezes the revision and dispatches the first signing links (shared by the document
/// editor's Send and Quick Sign submissions).
pub async fn send_document(st: &AppState, a: &Auth, id: Uuid, b: &Value) -> AppResult<Value> {
    let st = st.clone(); let a = a.clone(); let b = b.clone();
    a.require("send")?;
    let d = super::documents::load_doc(&st, a.org_id, id).await?;
    let status = d["status"].as_str().unwrap_or("");
    if !d["deleted_at"].is_null() { return Err(AppError::NotFound); }
    let needs_approval: bool = match d["template_id"].as_str() { Some(t) => sqlx::query_scalar("SELECT requires_approval FROM templates WHERE id=$1::uuid").bind(t).fetch_optional(&st.pool).await?.unwrap_or(false), None => false };
    if needs_approval && status != "approved" { return Err(AppError::Conflict("this template requires approval before sending".into())); }
    if status != "draft" && status != "approved" { return Err(AppError::Conflict(format!("document is {status}"))); }
    if d["signature_level"] == "QES" && std::env::var("QTSP_PROVIDER").map(|v| v.is_empty()).unwrap_or(true) {
        return Err(AppError::BadRequest("Qualified electronic signatures require a configured Qualified Trust Service Provider (QTSP_PROVIDER). None is configured.".into()));
    }
    let signers: i64 = sqlx::query_scalar("SELECT count(*) FROM recipients WHERE document_id=$1 AND org_id=$2 AND role IN ('signer','approver')").bind(id).bind(a.org_id).fetch_one(&st.pool).await?;
    if signers == 0 { return Err(AppError::BadRequest("add at least one signer before sending".into())); }
    let sms: Vec<(String, Option<String>)> = sqlx::query_as("SELECT name, phone FROM recipients WHERE document_id=$1 AND org_id=$2 AND auth_method='sms_otp'").bind(id).bind(a.org_id).fetch_all(&st.pool).await?;
    if !sms.is_empty() && !crate::sms::available() { return Err(AppError::BadRequest("SMS verification is not configured on this server (SMS_PROVIDER); choose another authentication method".into())); }
    if let Some((n, _)) = sms.iter().find(|(_, p)| !p.as_deref().map(crate::sms::valid_e164).unwrap_or(false)) { return Err(AppError::BadRequest(format!("{n} needs a mobile number in E.164 format (+353…) for SMS verification"))); }
    let idv: i64 = sqlx::query_scalar("SELECT count(*) FROM recipients WHERE document_id=$1 AND org_id=$2 AND auth_method='id_verification'").bind(id).bind(a.org_id).fetch_one(&st.pool).await?;
    if idv > 0 && std::env::var("STRIPE_IDENTITY_KEY").or_else(|_| std::env::var("STRIPE_SECRET_KEY")).map(|k| k.is_empty()).unwrap_or(true) { return Err(AppError::BadRequest("ID verification is not configured on this server (STRIPE_IDENTITY_KEY)".into())); }
    let pending = crate::redline::pending_suggestions(&d["content"]);
    if pending > 0 { return Err(AppError::Conflict(format!("resolve {pending} suggested change(s) before sending (accept or reject them in the Changes panel)"))); }
    let hash = super::documents::content_hash(&d["content"], &d["variables"]);
    let rev = d["revision"].as_i64().unwrap_or(1) as i32;
    let mut pdf_evidence = json!(null);
    if d["kind"] == "pdf" {
        let unplaced: Vec<String> = sqlx::query_scalar("SELECT r.name FROM recipients r WHERE r.document_id=$1 AND r.role='signer' AND NOT EXISTS (SELECT 1 FROM signature_fields f WHERE f.recipient_id=r.id AND f.page IS NOT NULL AND f.kind IN ('signature','initials'))").bind(id).fetch_all(&st.pool).await?;
        if !unplaced.is_empty() { return Err(AppError::BadRequest(format!("place a signature field on the PDF for: {}", unplaced.join(", ")))); }
        let layout = super::pdf_fields::layout_hash(&st, id).await?;
        sqlx::query("UPDATE documents SET fields_hash=$2 WHERE id=$1").bind(id).bind(&layout).execute(&st.pool).await?;
        pdf_evidence = json!({"source_pdf_sha256": d["source_sha256"], "fields_layout_sha256": layout});
    }
    let tpl_settings: Value = match d["template_id"].as_str() { Some(t) => sqlx::query_scalar("SELECT settings FROM templates WHERE id=$1::uuid").bind(t).fetch_optional(&st.pool).await?.unwrap_or(json!({})), None => json!({}) };
    let mut tx = st.pool.begin().await?;
    sqlx::query("INSERT INTO document_versions (org_id, document_id, revision, content, variables, content_hash, author_id, immutable) VALUES ($1,$2,$3,$4,$5,$6,$7,true)
                 ON CONFLICT (document_id, revision) DO NOTHING").bind(a.org_id).bind(id).bind(rev).bind(&d["content"]).bind(&d["variables"]).bind(&hash).bind(a.user_id).execute(&mut *tx).await?;
    // If a mutable snapshot already existed for this revision, make sure it matches and lock it.
    let existing: String = sqlx::query_scalar("SELECT content_hash FROM document_versions WHERE document_id=$1 AND revision=$2").bind(id).bind(rev).fetch_one(&mut *tx).await?;
    if existing != hash { return Err(AppError::Conflict("revision snapshot mismatch; save the document and retry".into())); }
    sqlx::query("UPDATE document_versions SET immutable=true WHERE document_id=$1 AND revision=$2 AND NOT immutable").bind(id).bind(rev).execute(&mut *tx).await?;
    sqlx::query("UPDATE documents SET frozen_revision=$3, frozen_hash=$4, status='sent', sent_at=now(), expires_at=coalesce(expires_at, now() + make_interval(days => $5::int)), updated_at=now() WHERE id=$1 AND org_id=$2")
        .bind(id).bind(a.org_id).bind(rev).bind(&hash).bind(b.get("expires_in_days").and_then(|x| x.as_i64()).or(tpl_settings["expires_in_days"].as_i64()).unwrap_or(30).clamp(1, 365) as i32).execute(&mut *tx).await?;
    audit::record(&mut tx, a.org_id, Some(id), &a.actor(), "document.sent", json!({"revision": rev, "document_hash": hash, "signature_level": d["signature_level"], "mode": d["signing_mode"], "pdf": pdf_evidence}), audit::Ctx { ip: None, ua: None }).await?;
    tx.commit().await?;
    let links = dispatch_next(&st, a.org_id, id, &s(&b, "message").or(tpl_settings["message"].as_str().map(String::from)).unwrap_or_else(|| "Please review and sign the attached document.".into())).await?;
    activity(&st.pool, a.org_id, Some(id), None, "sent").await?;
    crate::worker::emit(&st.pool, a.org_id, "document.sent", json!({"document_id": id})).await?;
    // Links are returned to the API caller for development/testing (they are also emailed).
    Ok(json!({"status": "sent", "document_hash": hash, "frozen_revision": rev, "links": links.into_iter().map(|(e, l)| json!({"email": e, "url": l})).collect::<Vec<_>>()}))
}

async fn remind(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("send")?;
    let status: Option<String> = sqlx::query_scalar("SELECT status FROM documents WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let status = status.ok_or(AppError::NotFound)?;
    if !["sent", "viewed", "partially_signed"].contains(&status.as_str()) { return Err(AppError::Conflict(format!("document is {status}"))); }
    let n = send_reminders(&st, a.org_id, Some(id), true).await?;
    Ok(Json(json!({"reminded": n})))
}

pub async fn send_reminders(st: &AppState, org: Uuid, doc: Option<Uuid>, manual: bool) -> AppResult<usize> {
    let rows: Vec<(Uuid, Uuid, String, String, String)> = sqlx::query_as("SELECT r.id, r.document_id, r.name, r.email, d.title FROM recipients r JOIN documents d ON d.id=r.document_id
        WHERE r.org_id=$1 AND ($2::uuid IS NULL OR r.document_id=$2) AND r.status IN ('sent','viewed') AND r.token_hash IS NOT NULL AND d.status IN ('sent','viewed','partially_signed')
        AND ($3 OR coalesce(r.last_reminder_at, d.sent_at, r.created_at) < now() - make_interval(days => d.reminder_days)) AND (NOT $3 OR r.last_reminder_at IS NULL OR r.last_reminder_at < now() - interval '1 hour') AND r.reminder_count < 10").bind(org).bind(doc).bind(manual).fetch_all(&st.pool).await?;
    for (rid, _d, name, email, title) in &rows {
        let link = issue_link(st, org, *rid, 14).await?;
        sqlx::query("UPDATE recipients SET last_reminder_at=now(), reminder_count=reminder_count+1 WHERE id=$1").bind(rid).execute(&st.pool).await?;
        super::email(&st.pool, Some(org), email, &format!("Reminder: “{title}” is waiting for your signature"), &format!("Hi {name},\n\nA gentle reminder to review and sign: {link}")).await?;
    }
    Ok(rows.len())
}

struct Ctx { org: Uuid, doc: Uuid, rid: Uuid, name: String, email: String, auth_method: String, otp_state: Option<String>, rstatus: String }

async fn resolve_token(st: &AppState, token: &str, headers: &HeaderMap) -> AppResult<Ctx> {
    if !st.public_limiter.check(&format!("sign:{}", client_ip(headers))) { return Err(AppError::RateLimited); }
    let row: Option<(Uuid, Uuid, Uuid, String, String, String, Option<String>, String, String, i32, String, Option<chrono::DateTime<chrono::Utc>>)> = sqlx::query_as(
        "SELECT r.org_id, r.document_id, r.id, r.name, r.email, r.auth_method, r.otp_hash, r.status, d.status, r.signing_order, d.signing_mode, d.expires_at FROM recipients r JOIN documents d ON d.id=r.document_id
         WHERE r.token_hash=$1 AND r.token_expires_at > now()").bind(sha256_hex(token.as_bytes())).fetch_optional(&st.pool).await?;
    let (org, doc, rid, name, email, am, otp, rstatus, dstatus, order, mode, exp) = row.ok_or(AppError::Unauthorized)?;
    if exp.map(|e| e < chrono::Utc::now()).unwrap_or(false) {
        let _ = super::documents::set_status(st, org, doc, "expired", "system", json!({"reason":"signing deadline passed"})).await;
        return Err(AppError::Conflict("this document has expired".into()));
    }
    if !["sent", "viewed", "partially_signed"].contains(&dstatus.as_str()) { return Err(AppError::Conflict(format!("this document is {dstatus}"))); }
    if mode == "sequential" {
        let blocking: i64 = sqlx::query_scalar("SELECT count(*) FROM recipients WHERE document_id=$1 AND role IN ('signer','approver') AND signing_order < $2 AND status<>'signed'").bind(doc).bind(order).fetch_one(&st.pool).await?;
        if blocking > 0 { return Err(AppError::Conflict("waiting for earlier signers".into())); }
    }
    Ok(Ctx { org, doc, rid, name, email, auth_method: am, otp_state: otp, rstatus })
}

/// Public helper for sibling modules: resolves a signing token for a verified recipient.
/// Returns (document_id, org_id, recipient_id).
pub async fn resolve_public(st: &AppState, token: &str, headers: &HeaderMap) -> AppResult<(Uuid, Uuid, Uuid)> {
    let c = resolve_token(st, token, headers).await?;
    if !verified(&c) { return Err(AppError::Forbidden("identity verification required".into())); }
    Ok((c.doc, c.org, c.rid))
}

fn verified(c: &Ctx) -> bool { c.auth_method == "email_link" || c.otp_state.as_deref() == Some("verified") }

async fn open(State(st): State<AppState>, headers: HeaderMap, Path(token): Path<String>) -> AppResult<Json<Value>> {
    let c = resolve_token(&st, &token, &headers).await?;
    let (title, org_name, brand, level, hash, rev, page): (String, String, String, String, String, i32, Value) = sqlx::query_as(
        "SELECT d.title, o.name, o.brand_color, d.signature_level, d.frozen_hash, d.frozen_revision, d.page_settings FROM documents d JOIN organizations o ON o.id=d.org_id WHERE d.id=$1").bind(c.doc).fetch_one(&st.pool).await?;
    if !verified(&c) {
        return Ok(Json(json!({"requires_verification": true, "method": c.auth_method, "title": title, "organization": org_name, "brand_color": brand, "recipient": {"name": c.name, "email_hint": mask(&c.email)}})));
    }
    let (mut content, vars): (Value, Value) = sqlx::query_as("SELECT content, variables FROM document_versions WHERE document_id=$1 AND revision=$2 AND immutable").bind(c.doc).bind(rev).fetch_one(&st.pool).await?;
    // Show the recipient's current (engine-recalculated) selection in the document view.
    let sel: Option<(Uuid, Value, Value, String)> = sqlx::query_as("SELECT s.quote_id, s.input, s.totals, q.currency FROM quote_selections s JOIN quotes q ON q.id=s.quote_id WHERE s.document_id=$1 AND s.status<>'superseded' ORDER BY s.created_at DESC LIMIT 1").bind(c.doc).fetch_optional(&st.pool).await?;
    if let Some((qid, input, totals, cur)) = sel { super::quote_selection::replace_pricing(&mut content, &super::catalogue::pricing_attrs(&cur, &totals, qid, &input)); }
    if c.rstatus == "sent" {
        sqlx::query("UPDATE recipients SET status='viewed', viewed_at=now() WHERE id=$1").bind(c.rid).execute(&st.pool).await?;
        let mut tx = st.pool.begin().await?;
        audit::record(&mut tx, c.org, Some(c.doc), &format!("recipient:{}<{}>", c.rid, c.email), "recipient.viewed", json!({"document_hash": hash}), audit::Ctx { ip: Some(&client_ip(&headers)), ua: headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()) }).await?;
        tx.commit().await?;
        let ds: String = sqlx::query_scalar("SELECT status FROM documents WHERE id=$1").bind(c.doc).fetch_one(&st.pool).await?;
        if ds == "sent" { super::documents::set_status(&st, c.org, c.doc, "viewed", "system", json!({})).await?; }
        activity(&st.pool, c.org, Some(c.doc), Some(c.rid), "viewed").await?;
        crate::worker::emit(&st.pool, c.org, "document.viewed", json!({"document_id": c.doc, "recipient": c.email})).await?;
    }
    let fields: Value = sqlx::query_scalar(&list_sql("SELECT id, kind, label, required, options, page, x::float8 AS x, y::float8 AS y, w::float8 AS w, h::float8 AS h, group_name, option_value, max_length, font_size::float8 AS font_size FROM signature_fields WHERE recipient_id=$1 ORDER BY page NULLS FIRST, sort, kind='signature' DESC")).bind(c.rid).fetch_one(&st.pool).await?;
    let (doc_kind, pdf_pages): (String, Option<Value>) = sqlx::query_as("SELECT kind, pdf_pages FROM documents WHERE id=$1").bind(c.doc).fetch_one(&st.pool).await?;
    let html = super::documents::doc_html(&st, c.org, &title, &content, &vars, &page, None).await?;
    Ok(Json(json!({
        "title": title, "organization": org_name, "brand_color": brand, "signature_level": level, "document_hash": hash,
        "recipient": {"name": c.name, "email": c.email, "status": c.rstatus}, "fields": fields, "html": html, "kind": doc_kind, "pdf_pages": pdf_pages,
        "blocks": render::to_plain_text(&content, vars.as_object().unwrap_or(&Map::new())),
        "consent_text": "I agree to use electronic records and signatures for this document. I understand that my electronic signature is legally binding to the same extent as a handwritten signature where permitted by law (e.g. eIDAS Regulation (EU) No 910/2014, ESIGN Act). I may request a paper copy or withdraw consent by contacting the sender before signing."
    })))
}
use serde_json::Map;

fn mask(e: &str) -> String { match e.split_once('@') { Some((u, d)) => format!("{}***@{}", &u[..u.len().min(1)], d), None => "***".into() } }

async fn send_otp(State(st): State<AppState>, headers: HeaderMap, Path(token): Path<String>) -> AppResult<Json<Value>> {
    let c = resolve_token(&st, &token, &headers).await?;
    if c.auth_method != "email_otp" && c.auth_method != "sms_otp" { return Err(AppError::BadRequest("this recipient does not use one-time codes".into())); }
    if !st.login_limiter.check(&format!("otp:{}", c.rid)) { return Err(AppError::RateLimited); }
    let code: String = (0..6).map(|_| char::from(b'0' + rand::random::<u8>() % 10)).collect();
    sqlx::query("UPDATE recipients SET otp_hash=$2, otp_expires_at=now() + interval '10 minutes' WHERE id=$1").bind(c.rid).bind(sha256_hex(format!("{}:{code}", c.rid).as_bytes())).execute(&st.pool).await?;
    if c.auth_method == "sms_otp" {
        let phone: Option<String> = sqlx::query_scalar("SELECT phone FROM recipients WHERE id=$1").bind(c.rid).fetch_one(&st.pool).await?;
        let phone = phone.ok_or(AppError::BadRequest("no phone number on file for this recipient".into()))?;
        crate::sms::send(&st, c.org, &phone, &format!("Your Wigmore Doc signing code is {code}. It expires in 10 minutes. Never share it.")).await?;
        return Ok(Json(json!({"sent_to": crate::sms::mask_phone(&phone), "channel": "sms"})));
    }
    super::email(&st.pool, Some(c.org), &c.email, "Your Wigmore Doc verification code", &format!("Your code is {code}. It expires in 10 minutes.")).await?;
    Ok(Json(json!({"sent_to": mask(&c.email), "channel": "email"})))
}

async fn verify_identity(State(st): State<AppState>, headers: HeaderMap, Path(token): Path<String>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    let c = resolve_token(&st, &token, &headers).await?;
    if !st.login_limiter.check(&format!("verify:{}", c.rid)) { return Err(AppError::RateLimited); }
    let mut idv_evidence = json!(null);
    let ok = match c.auth_method.as_str() {
        "email_otp" | "sms_otp" => {
            let r: (Option<String>, Option<chrono::DateTime<chrono::Utc>>) = sqlx::query_as("SELECT otp_hash, otp_expires_at FROM recipients WHERE id=$1").bind(c.rid).fetch_one(&st.pool).await?;
            r.1.map(|e| e > chrono::Utc::now()).unwrap_or(false) && r.0.as_deref() == Some(&sha256_hex(format!("{}:{}", c.rid, req_s(&b, "code")?).as_bytes()))
        }
        "id_verification" => { let (ok, ev) = super::signing_ext::idv_check(&st, c.org, c.doc, c.rid).await?; idv_evidence = ev; ok }
        "access_code" => { let h: Option<String> = sqlx::query_scalar("SELECT access_code_hash FROM recipients WHERE id=$1").bind(c.rid).fetch_one(&st.pool).await?; h.map(|h| verify_password(&req_s(&b, "code").unwrap_or_default(), &h)).unwrap_or(false) }
        _ => true,
    };
    let mut tx = st.pool.begin().await?;
    audit::record(&mut tx, c.org, Some(c.doc), &format!("recipient:{}<{}>", c.rid, c.email), if ok { "recipient.identity_verified" } else { "recipient.identity_failed" }, json!({"method": c.auth_method, "id_verification": idv_evidence}), audit::Ctx { ip: Some(&client_ip(&headers)), ua: None }).await?;
    tx.commit().await?;
    if !ok { return Err(AppError::Unauthorized); }
    sqlx::query("UPDATE recipients SET otp_hash='verified' WHERE id=$1").bind(c.rid).execute(&st.pool).await?;
    Ok(Json(json!({"verified": true})))
}

fn valid_signature(method: &str, value: &str) -> Result<(), String> {
    match method {
        "typed" => if value.trim().len() >= 2 && value.len() <= 120 { Ok(()) } else { Err("typed signature must be 2–120 characters".into()) },
        "drawn" | "uploaded" => {
            let data = value.strip_prefix("data:image/png;base64,").or_else(|| value.strip_prefix("data:image/jpeg;base64,")).ok_or("signature image must be a PNG or JPEG data URL")?;
            if data.len() > 700_000 { return Err("signature image too large".into()); }
            use base64::Engine;
            let bytes = base64::engine::general_purpose::STANDARD.decode(data).map_err(|_| "invalid base64 image".to_string())?;
            match sniff_mime(&bytes) { Some("image/png") | Some("image/jpeg") => Ok(()), _ => Err("signature image content is not PNG/JPEG".into()) }
        }
        _ => Err("signature method must be typed, drawn or uploaded".into()),
    }
}

async fn complete(State(st): State<AppState>, headers: HeaderMap, Path(token): Path<String>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    let c = resolve_token(&st, &token, &headers).await?;
    if !verified(&c) { return Err(AppError::Forbidden("identity verification required".into())); }
    if b.get("consent").and_then(|x| x.as_bool()) != Some(true) { return Err(AppError::BadRequest("consent to electronic signing is required".into())); }
    super::quote_selection::signing_gate(&st, c.doc).await?;
    let sig = b.get("signature").cloned().unwrap_or(json!({}));
    let method = s(&sig, "method").unwrap_or_default(); let value = s(&sig, "value").unwrap_or_default();
    let initials = s(&b, "initials");
    let provided = b.get("fields").and_then(|f| f.as_object()).cloned().unwrap_or_default();
    let fields: Vec<(Uuid, String, String, bool, Vec<String>, Option<String>, Option<i32>)> = sqlx::query_as("SELECT id, kind, label, required, options, group_name, max_length FROM signature_fields WHERE recipient_id=$1").bind(c.rid).fetch_all(&st.pool).await?;
    let mut radio_groups: std::collections::HashMap<String, (bool, usize)> = Default::default();
    let ip = client_ip(&headers);
    let ua = headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).unwrap_or("").chars().take(300).collect::<String>();
    let mut tx = st.pool.begin().await?;
    // Lock the recipient row: prevents double-submission / replay races.
    let rs: String = sqlx::query_scalar("SELECT status FROM recipients WHERE id=$1 FOR UPDATE").bind(c.rid).fetch_one(&mut *tx).await?;
    if rs == "signed" { return Err(AppError::Conflict("already signed".into())); }
    let mut sig_hash = String::new();
    for (fid, kind, label, required, options, group, max_len) in &fields {
        let v: Option<String> = match kind.as_str() {
            "signature" => { if value.is_empty() { None } else { valid_signature(&method, &value).map_err(AppError::BadRequest)?; sig_hash = sha256_hex(value.as_bytes()); Some(value.clone()) } }
            "initials" => initials.clone().filter(|i| !i.trim().is_empty() && i.len() <= 8),
            "date" => Some(chrono::Utc::now().format("%Y-%m-%d").to_string()),
            "name" => Some(c.name.clone()),
            "email" => Some(c.email.clone()),
            "radio" => { let on = provided.get(&fid.to_string()).map(|x| x == &json!("true") || x == &json!(true)).unwrap_or(false);
                let e = radio_groups.entry(group.clone().unwrap_or_default()).or_insert((false, 0)); e.0 |= *required; if on { e.1 += 1; }
                Some(on.to_string()) }
            "multiple" => match provided.get(&fid.to_string()) {
                Some(Value::Array(items)) => { let picked: Vec<String> = items.iter().filter_map(|x| x.as_str().map(String::from)).collect();
                    if let Some(bad) = picked.iter().find(|p| !options.contains(p)) { return Err(AppError::BadRequest(format!("'{label}': invalid option '{bad}'"))); }
                    if picked.is_empty() { None } else { Some(picked.join(", ")) } }
                Some(Value::String(v)) if !v.is_empty() => { if !options.contains(v) { return Err(AppError::BadRequest(format!("'{label}': invalid option"))); } Some(v.clone()) }
                _ => None,
            },
            "image" | "stamp" => match provided.get(&fid.to_string()).and_then(|x| x.as_str()).filter(|v| !v.is_empty()) {
                Some(v) => { if !v.starts_with("data:image/png;base64,") { return Err(AppError::BadRequest(format!("'{label}' must be a PNG image"))); }
                    valid_signature("uploaded", v).map_err(|e| AppError::BadRequest(format!("'{label}': {}", e.replace("signature image", "image"))))?; Some(v.to_string()) }
                None => None,
            },
            "file" => match provided.get(&fid.to_string()) {
                Some(Value::Object(o)) => {
                    let data = o.get("data").and_then(|x| x.as_str()).unwrap_or("");
                    let fname: String = o.get("name").and_then(|x| x.as_str()).unwrap_or("attachment").chars().filter(|c| !c.is_control() && *c != '/' && *c != '\\').take(120).collect();
                    let b64 = data.split_once(";base64,").map(|x| x.1).ok_or(AppError::BadRequest(format!("'{label}': attach a file")))?;
                    use base64::Engine;
                    let bytes = base64::engine::general_purpose::STANDARD.decode(b64).map_err(|_| AppError::BadRequest(format!("'{label}': invalid file data")))?;
                    if bytes.len() > 5 * 1024 * 1024 { return Err(AppError::BadRequest(format!("'{label}' exceeds 5 MB"))); }
                    let mime = sniff_mime(&bytes).filter(|m| ["application/pdf", "image/png", "image/jpeg"].contains(m)).ok_or(AppError::BadRequest(format!("'{label}': PDF, PNG or JPEG only")))?;
                    scan_upload(&bytes).await.map_err(AppError::BadRequest)?;
                    let (file_id, _) = super::documents::put_object(&st, c.org, &fname, mime, &bytes).await?;
                    Some(format!("file:{file_id}:{fname}"))
                }
                _ => None,
            },
            "number" => match provided.get(&fid.to_string()) {
                Some(Value::Number(n)) => Some(n.to_string()),
                Some(Value::String(v)) if !v.trim().is_empty() => { let t = v.trim().replace(',', ""); if t.parse::<f64>().map(|f| f.is_finite()).unwrap_or(false) { Some(v.trim().to_string()) } else { return Err(AppError::BadRequest(format!("'{label}' must be a number"))); } }
                _ => None,
            },
            "phone" => match provided.get(&fid.to_string()).and_then(|x| x.as_str()).map(|v| v.trim().to_string()).filter(|v| !v.is_empty()) {
                Some(v) => { let digits = v.chars().filter(|c| c.is_ascii_digit()).count();
                    if !(7..=15).contains(&digits) || !v.chars().all(|c| c.is_ascii_digit() || " +()-.".contains(c)) { return Err(AppError::BadRequest(format!("'{label}' must be a phone number"))); }
                    Some(v) }
                None => None,
            },
            _ => provided.get(&fid.to_string()).and_then(|x| match x { Value::String(s) => Some(s.clone()), Value::Bool(b) => Some(b.to_string()), _ => None }).filter(|s| !s.is_empty()),
        };
        if kind == "dropdown" { if let Some(val) = &v { if !options.contains(val) { return Err(AppError::BadRequest(format!("'{label}': invalid option"))); } } }
        if kind == "checkbox" && *required && v.as_deref() != Some("true") { return Err(AppError::BadRequest(format!("'{label}' must be checked"))); }
        if kind == "text" { if let (Some(val), Some(m)) = (&v, max_len) { if val.chars().count() > *m as usize { return Err(AppError::BadRequest(format!("'{label}' is longer than {m} characters"))); } } }
        if *required && v.is_none() && kind != "radio" { return Err(AppError::BadRequest(format!("required field '{}' is missing", if label.is_empty() { kind } else { label }))); }
        if let Some(v) = v { if v.len() > 800_000 { return Err(AppError::BadRequest("field value too large".into())); }
            sqlx::query("UPDATE signature_fields SET value=$2, signature_method=CASE WHEN kind='signature' THEN $3 ELSE NULL END, filled_at=now() WHERE id=$1").bind(fid).bind(&v).bind(if kind == "signature" { Some(method.clone()) } else { None }).execute(&mut *tx).await?; }
    }
    for (g, (req, n)) in &radio_groups { if *n > 1 { return Err(AppError::BadRequest(format!("choose only one option in '{g}'"))); } if *req && *n == 0 { return Err(AppError::BadRequest(format!("choose an option in '{g}'"))); } }
    sqlx::query("UPDATE recipients SET status='signed', signed_at=now(), consent_at=now(), token_hash=NULL WHERE id=$1").bind(c.rid).execute(&mut *tx).await?;
    let hash: String = sqlx::query_scalar("SELECT frozen_hash FROM documents WHERE id=$1").bind(c.doc).fetch_one(&mut *tx).await?;
    let host: Option<(Uuid, String)> = sqlx::query_as("SELECT u.id, u.email FROM recipients r JOIN users u ON u.id=r.in_person_host WHERE r.id=$1").bind(c.rid).fetch_optional(&mut *tx).await?;
    audit::record(&mut tx, c.org, Some(c.doc), &format!("recipient:{}<{}>", c.rid, c.email), "recipient.signed",
        json!({"document_hash": hash, "signature_method": method, "signature_hash": sig_hash, "consent": true, "auth_method": c.auth_method, "in_person": host.as_ref().map(|(id, e)| json!({"host_user_id": id, "host_email": e}))}), audit::Ctx { ip: Some(&ip), ua: Some(&ua) }).await?;
    tx.commit().await?;
    activity(&st.pool, c.org, Some(c.doc), Some(c.rid), "signed").await?;
    crate::worker::emit(&st.pool, c.org, "document.signed", json!({"document_id": c.doc, "recipient": c.email})).await?;
    let remaining: i64 = sqlx::query_scalar("SELECT count(*) FROM recipients WHERE document_id=$1 AND role IN ('signer','approver') AND status<>'signed'").bind(c.doc).fetch_one(&st.pool).await?;
    if remaining == 0 {
        // Render the signed PDF inline when the renderer is healthy; otherwise hand it to the
        // durable job queue (retries with backoff) so the signer is never left waiting or failed.
        match tokio::time::timeout(std::time::Duration::from_secs(25), finalize(&st, c.org, c.doc)).await {
            Ok(Ok(())) => {
                let t = download_link(&st, c.org, c.doc, c.rid).await?;
                return Ok(Json(json!({"status": "completed", "download_url": format!("/api/v1/public/completed/{t}"), "download_token": t})));
            }
            Ok(Err(e)) => tracing::warn!(error=%e, "finalize failed; queued for retry"),
            Err(_) => tracing::warn!("finalize timed out; queued for retry"),
        }
        crate::worker::enqueue(&st.pool, Some(c.org), "finalize_document", json!({"document_id": c.doc}), 5, Some(format!("finalize:{}", c.doc))).await?;
        return Ok(Json(json!({"status": "signed", "finalizing": true})));
    }
    let ds: String = sqlx::query_scalar("SELECT status FROM documents WHERE id=$1").bind(c.doc).fetch_one(&st.pool).await?;
    super::documents::set_status(&st, c.org, c.doc, "partially_signed", "system", json!({"remaining": remaining, "previous": ds})).await?;
    dispatch_next(&st, c.org, c.doc, "It's your turn to sign.").await?;
    Ok(Json(json!({"status": "partially_signed", "remaining": remaining})))
}

/// Completion: render the frozen revision + certificate into the signed PDF, store it,
/// record its SHA-256, and distribute short-lived download links.
pub async fn finalize(st: &AppState, org: Uuid, doc: Uuid) -> AppResult<()> {
    let d = super::documents::load_doc(st, org, doc).await?;
    if d["status"] == "completed" { return Ok(()); } // idempotent: a retried job after success is a no-op
    let rev = d["frozen_revision"].as_i64().unwrap_or(1) as i32;
    let (content, vars): (Value, Value) = sqlx::query_as("SELECT content, variables FROM document_versions WHERE document_id=$1 AND revision=$2 AND immutable").bind(doc).bind(rev).fetch_one(&st.pool).await?;
    let mut full = content.clone();
    // Recipient-adjusted commercial terms (if any) are frozen and replace the sent pricing table.
    let frozen_terms = super::quote_selection::freeze_terms(st, org, doc).await?;
    if let Some((attrs, _, _)) = &frozen_terms { super::quote_selection::replace_pricing(&mut full, attrs); }
    // Stamp signer evidence into signature fields (document order <-> signing order).
    let signers: Vec<(String, Option<String>, chrono::DateTime<chrono::Utc>)> = sqlx::query_as("SELECT r.name, (SELECT f.signature_method FROM signature_fields f WHERE f.recipient_id=r.id AND f.kind='signature' AND f.filled_at IS NOT NULL LIMIT 1), r.signed_at FROM recipients r WHERE r.document_id=$1 AND r.org_id=$2 AND r.signed_at IS NOT NULL ORDER BY r.signing_order, r.signed_at").bind(doc).bind(org).fetch_all(&st.pool).await?;
    stamp_signatures(&mut full, &signers, &mut 0);
    let mut cert = certificate_nodes(st, org, doc, &d).await?;
    if let Some((_, hash, qid)) = &frozen_terms { cert.insert(5, json!({"type":"paragraph","content":[{"type":"text","text": format!("Commercial terms: adjusted by the recipient and recalculated by the quote engine; accepted quote {qid}; terms SHA-256 {hash}")}]})); }
    if d["kind"] == "pdf" { cert.insert(1.min(cert.len()), json!({"type":"paragraph","content":[{"type":"text","text": format!("Original PDF SHA-256: {} · Field layout SHA-256: {}", d["source_sha256"].as_str().unwrap_or("—"), d["fields_hash"].as_str().unwrap_or("—"))}]})); }
    if let Some(arr) = full.get_mut("content").and_then(|c| c.as_array_mut()) { arr.extend(cert.clone()); }
    let pdf = if d["kind"] == "pdf" {
        // Uploaded PDF: flatten every value into the original at its stored coordinates, then
        // append the completion certificate pages.
        let flat = super::pdf_fields::flatten(st, org, doc).await?;
        let cert_doc = json!({"type": "doc", "content": cert});
        let cert_pdf = super::documents::render_pdf(st, org, &d, &cert_doc, &vars, None).await?;
        crate::pdffields::append(&flat, &cert_pdf).map_err(|e| AppError::Other(anyhow::anyhow!(e)))?
    } else { super::documents::render_pdf(st, org, &d, &full, &vars, None).await? };
    let pdf_hash = sha256_hex(&pdf);
    let (_fid, key) = super::documents::put_object(st, org, &format!("{}-signed.pdf", d["title"].as_str().unwrap_or("document")), "application/pdf", &pdf).await?;
    sqlx::query("UPDATE documents SET file_key=$3 WHERE id=$1 AND org_id=$2").bind(doc).bind(org).bind(&key).execute(&st.pool).await?;
    super::documents::set_status(st, org, doc, "completed", "system", json!({"signed_pdf_sha256": pdf_hash, "document_hash": d["frozen_hash"]})).await?;
    activity(&st.pool, org, Some(doc), None, "completed").await?;
    let recips: Vec<(Uuid, String, String)> = sqlx::query_as("SELECT id, name, email FROM recipients WHERE document_id=$1").bind(doc).fetch_all(&st.pool).await?;
    for (rid, name, email) in recips {
        let t = download_link(st, org, doc, rid).await?;
        super::email(&st.pool, Some(org), &email, &format!("Completed: “{}”", d["title"].as_str().unwrap_or("")), &format!("Hi {name},\n\nAll parties have signed. Download your copy (valid 7 days): {}/api/v1/public/completed/{t}", st.cfg.public_app_url)).await?;
    }
    if let Some(o) = d["owner_id"].as_str().and_then(|o| Uuid::parse_str(o).ok()) { notify(&st.pool, org, Some(o), "Document completed", d["title"].as_str().unwrap_or(""), Some(&format!("/documents/{doc}"))).await?; }
    crate::worker::emit(&st.pool, org, "document.completed", json!({"document_id": doc})).await?;
    Ok(())
}

async fn certificate_nodes(st: &AppState, org: Uuid, doc: Uuid, d: &Value) -> AppResult<Vec<Value>> {
    let p = |t: String| json!({"type":"paragraph","content":[{"type":"text","text": t}]});
    let cell = |t: String| json!({"type":"tableCell","content":[{"type":"paragraph","content":[{"type":"text","text": t}]}]});
    let row = |cells: Vec<String>| json!({"type":"tableRow","content": cells.into_iter().map(cell).collect::<Vec<_>>()});
    let recips: Vec<(String, String, String, Option<chrono::DateTime<chrono::Utc>>, Option<String>)> = sqlx::query_as(
        "SELECT r.name, r.email, r.auth_method, r.signed_at, (SELECT f.signature_method FROM signature_fields f WHERE f.recipient_id=r.id AND f.kind='signature' LIMIT 1) FROM recipients r WHERE r.document_id=$1 ORDER BY r.signing_order").bind(doc).fetch_all(&st.pool).await?;
    let events: Vec<(String, String, Option<String>, chrono::DateTime<chrono::Utc>, String)> = sqlx::query_as("SELECT actor, action, ip, created_at, hash FROM audit_events WHERE org_id=$1 AND document_id=$2 ORDER BY id").bind(org).bind(doc).fetch_all(&st.pool).await?;
    let mut rows = vec![row(vec!["Signer".into(), "Email".into(), "Authentication".into(), "Method".into(), "Signed (UTC)".into()])];
    for (n, e, am, at, m) in recips { rows.push(row(vec![n, e, am, m.unwrap_or_else(|| "—".into()), at.map(|t| t.format("%Y-%m-%d %H:%M:%S").to_string()).unwrap_or_else(|| "—".into())])); }
    let mut ev = vec![row(vec!["Time (UTC)".into(), "Event".into(), "Actor".into(), "IP".into(), "Hash".into()])];
    for (actor, action, ip, at, h) in events { ev.push(row(vec![at.format("%Y-%m-%d %H:%M:%S").to_string(), action, actor.split('<').nth(1).map(|x| x.trim_end_matches('>').to_string()).unwrap_or(actor), ip.unwrap_or_default(), h[..16].to_string()])); }
    Ok(vec![
        json!({"type":"pageBreak"}),
        json!({"type":"heading","attrs":{"level":1},"content":[{"type":"text","text":"Certificate of completion"}]}),
        p(format!("Document: {}", d["title"].as_str().unwrap_or(""))),
        p(format!("Document ID: {doc}")),
        p(format!("Signed revision: {} · SHA-256: {}", d["frozen_revision"], d["frozen_hash"].as_str().unwrap_or(""))),
        p(format!("Signature level: {} (simple/standard electronic signature unless a QTSP is configured). Wigmore Doc does not claim certification of AES or QES.", d["signature_level"].as_str().unwrap_or("SES"))),
        json!({"type":"heading","attrs":{"level":2},"content":[{"type":"text","text":"Signers"}]}),
        json!({"type":"table","content": rows}),
        json!({"type":"heading","attrs":{"level":2},"content":[{"type":"text","text":"Audit trail (hash-chained)"}]}),
        json!({"type":"table","content": ev}),
    ])
}

async fn decline(State(st): State<AppState>, headers: HeaderMap, Path(token): Path<String>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    let c = resolve_token(&st, &token, &headers).await?;
    let reason = req_s(&b, "reason")?;
    sqlx::query("UPDATE recipients SET status='declined', declined_at=now(), decline_reason=$2, token_hash=NULL WHERE id=$1").bind(c.rid).bind(&reason).execute(&st.pool).await?;
    let mut tx = st.pool.begin().await?;
    audit::record(&mut tx, c.org, Some(c.doc), &format!("recipient:{}<{}>", c.rid, c.email), "recipient.declined", json!({"reason": reason}), audit::Ctx { ip: Some(&client_ip(&headers)), ua: None }).await?;
    tx.commit().await?;
    super::documents::set_status(&st, c.org, c.doc, "declined", "system", json!({"by": c.email})).await?;
    sqlx::query("UPDATE recipients SET token_hash=NULL WHERE document_id=$1").bind(c.doc).execute(&st.pool).await?;
    activity(&st.pool, c.org, Some(c.doc), Some(c.rid), "declined").await?;
    let owner: Option<Uuid> = sqlx::query_scalar("SELECT owner_id FROM documents WHERE id=$1").bind(c.doc).fetch_one(&st.pool).await?;
    notify(&st.pool, c.org, owner, &format!("{} declined to sign", c.name), &reason, Some(&format!("/documents/{}", c.doc))).await?;
    Ok(Json(json!({"status": "declined"})))
}

/// A 7-day download link for the completed PDF (one row per link; emailed and on-screen links coexist).
pub async fn download_link(st: &AppState, org: Uuid, doc: Uuid, rid: Uuid) -> AppResult<String> {
    let t = random_token(48);
    sqlx::query("INSERT INTO download_links (token_hash, org_id, document_id, recipient_id, expires_at) VALUES ($1,$2,$3,$4, now() + interval '7 days')")
        .bind(sha256_hex(format!("dl:{t}").as_bytes())).bind(org).bind(doc).bind(rid).execute(&st.pool).await?;
    Ok(t)
}

/// "Send copy via email": mails a fresh download link to the recipient the link belongs to.
async fn email_completed(State(st): State<AppState>, headers: HeaderMap, Path(token): Path<String>) -> AppResult<Json<Value>> {
    if !st.public_limiter.check(&format!("dlm:{}", client_ip(&headers))) { return Err(AppError::RateLimited); }
    let row: Option<(Uuid, Uuid, Uuid, String, String, String)> = sqlx::query_as("SELECT l.org_id, l.document_id, r.id, r.name, r.email, d.title FROM download_links l JOIN recipients r ON r.id=l.recipient_id JOIN documents d ON d.id=l.document_id WHERE l.token_hash=$1 AND l.expires_at>now() AND d.status='completed'")
        .bind(sha256_hex(format!("dl:{token}").as_bytes())).fetch_optional(&st.pool).await?;
    let (org, doc, rid, name, email, title) = row.ok_or(AppError::NotFound)?;
    let recent: i64 = sqlx::query_scalar("SELECT count(*) FROM download_links WHERE recipient_id=$1 AND created_at > now() - interval '10 minutes'").bind(rid).fetch_one(&st.pool).await?;
    if recent > 5 { return Err(AppError::RateLimited); }
    let t = download_link(&st, org, doc, rid).await?;
    super::email(&st.pool, Some(org), &email, &format!("Your signed copy: “{title}”"), &format!("Hi {name},\n\nHere is your copy of the signed document (link valid 7 days): {}/api/v1/public/completed/{t}", st.cfg.public_app_url)).await?;
    Ok(Json(json!({"sent_to": email})))
}

async fn download_completed(State(st): State<AppState>, headers: HeaderMap, Path(token): Path<String>) -> AppResult<impl IntoResponse> {
    if !st.public_limiter.check(&format!("dl:{}", client_ip(&headers))) { return Err(AppError::RateLimited); }
    let row: Option<(Uuid, Option<String>, String)> = sqlx::query_as("SELECT d.org_id, d.file_key, d.title FROM recipients r JOIN documents d ON d.id=r.document_id WHERE r.token_hash=$1 AND r.token_expires_at>now() AND d.status='completed'")
        .bind(sha256_hex(format!("dl:{token}").as_bytes())).fetch_optional(&st.pool).await?;
    let row = match row { Some(r) => Some(r), None => sqlx::query_as("SELECT d.org_id, d.file_key, d.title FROM download_links l JOIN documents d ON d.id=l.document_id WHERE l.token_hash=$1 AND l.expires_at>now() AND d.status='completed'")
        .bind(sha256_hex(format!("dl:{token}").as_bytes())).fetch_optional(&st.pool).await? };
    let (org, key, title) = row.ok_or(AppError::NotFound)?;
    let bytes = super::documents::read_object(&st, org, &key.ok_or(AppError::NotFound)?).await?;
    Ok(([(header::CONTENT_TYPE, "application/pdf".to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{}-signed.pdf\"", title.replace('"', "")))], bytes))
}

async fn certificate(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let d = super::documents::load_doc(&st, a.org_id, id).await?;
    let recips: Value = sqlx::query_scalar(&list_sql("SELECT r.name, r.email, r.role, r.auth_method, r.status, r.viewed_at, r.signed_at, r.consent_at, r.decline_reason,
        (SELECT f.signature_method FROM signature_fields f WHERE f.recipient_id=r.id AND f.kind='signature' LIMIT 1) AS signature_method FROM recipients r WHERE r.document_id=$1 AND r.org_id=$2 ORDER BY r.signing_order")).bind(id).bind(a.org_id).fetch_one(&st.pool).await?;
    let events: Value = sqlx::query_scalar(&list_sql("SELECT id, actor, action, ip, user_agent, details, prev_hash, hash, created_at FROM audit_events WHERE org_id=$1 AND document_id=$2 ORDER BY id")).bind(a.org_id).bind(id).fetch_one(&st.pool).await?;
    Ok(Json(json!({"document": {"id": id, "title": d["title"], "status": d["status"], "frozen_revision": d["frozen_revision"], "document_hash": d["frozen_hash"], "signature_level": d["signature_level"], "completed_at": d["completed_at"]}, "recipients": recips, "audit_trail": events})))
}

async fn verify(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let d = super::documents::load_doc(&st, a.org_id, id).await?;
    let mut checks = vec![];
    if let Some(rev) = d["frozen_revision"].as_i64() {
        let (content, vars, stored): (Value, Value, String) = sqlx::query_as("SELECT content, variables, content_hash FROM document_versions WHERE document_id=$1 AND revision=$2").bind(id).bind(rev as i32).fetch_one(&st.pool).await?;
        let recomputed = super::documents::content_hash(&content, &vars);
        checks.push(json!({"check":"frozen revision content matches recorded hash", "ok": recomputed == stored && Some(stored.as_str()) == d["frozen_hash"].as_str()}));
    }
    if let Some(k) = d["file_key"].as_str() {
        let bytes = super::documents::read_object(&st, a.org_id, k).await?;
        let recorded: Option<String> = sqlx::query_scalar("SELECT details->>'signed_pdf_sha256' FROM audit_events WHERE org_id=$1 AND document_id=$2 AND action='document.status_changed' AND details->>'to'='completed' ORDER BY id DESC LIMIT 1").bind(a.org_id).bind(id).fetch_optional(&st.pool).await?.flatten();
        if let Some(r) = recorded { checks.push(json!({"check":"signed PDF matches recorded SHA-256", "ok": sha256_hex(&bytes) == r})); }
    }
    if d["kind"] == "pdf" {
        if let (Some(k), Some(h)) = (d["source_file_key"].as_str(), d["source_sha256"].as_str()) {
            let src = super::documents::read_object(&st, a.org_id, k).await?;
            checks.push(json!({"check":"original uploaded PDF matches its recorded SHA-256", "ok": sha256_hex(&src) == h}));
        }
        if let Some(fh) = d["fields_hash"].as_str() { checks.push(json!({"check":"signature field layout unchanged since sending", "ok": super::pdf_fields::layout_hash(&st, id).await? == fh})); }
    }
    let (ok, n, bad) = audit::verify_chain(&st.pool, a.org_id).await?;
    checks.push(json!({"check":"organisation audit chain intact", "ok": ok, "events": n, "first_invalid_event": bad}));
    let all = checks.iter().all(|c| c["ok"] == true);
    Ok(Json(json!({"valid": all, "status": d["status"], "locked": !lifecycle::editable(d["status"].as_str().unwrap_or("")), "checks": checks})))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn sig_typed() { assert!(valid_signature("typed", "Jane Doe").is_ok()); assert!(valid_signature("typed", "J").is_err()); }
    #[test] fn sig_drawn_png() { use base64::Engine; let png = [0x89u8, b'P', b'N', b'G', 0, 0]; let v = format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(png)); assert!(valid_signature("drawn", &v).is_ok()); }
    #[test] fn sig_rejects_svg() { assert!(valid_signature("drawn", "data:image/svg+xml;base64,PHN2Zz4=").is_err()); }
    #[test] fn sig_rejects_fake_png() { assert!(valid_signature("uploaded", "data:image/png;base64,PHNjcmlwdD4=").is_err()); }
    #[test] fn sig_bad_method() { assert!(valid_signature("stamp", "x").is_err()); }
    #[test] fn masks() { assert_eq!(mask("jane@acme.eu"), "j***@acme.eu"); }
}

/// Walks a ProseMirror tree and attaches `signedBy`/`signedDetail` to signatureField nodes in document order.
pub fn stamp_signatures(node: &mut Value, signers: &[(String, Option<String>, chrono::DateTime<chrono::Utc>)], i: &mut usize) {
    if node.get("type").and_then(|t| t.as_str()) == Some("signatureField") {
        if let Some((name, method, at)) = signers.get(*i) {
            if let Some(attrs) = node.as_object_mut().map(|o| o.entry("attrs").or_insert_with(|| json!({}))) {
                attrs["signedBy"] = json!(name);
                attrs["signedDetail"] = json!(format!("signed electronically ({}) {}", method.clone().unwrap_or_else(|| "typed".into()), at.format("%Y-%m-%d %H:%M UTC")));
            }
        }
        *i += 1;
        return;
    }
    if let Some(arr) = node.get_mut("content").and_then(|c| c.as_array_mut()) { for c in arr { stamp_signatures(c, signers, i); } }
}
