//! Payments. Providers: `sandbox` (built-in, for development and automated tests — moves no
//! money) and `stripe` (Checkout Sessions API; enabled when STRIPE_SECRET_KEY is set; not
//! verified against a live Stripe account in this build). Amounts always come from the CPQ
//! engine output, never from the client. Webhooks are HMAC-verified (Stripe-compatible
//! `t=…,v1=…` scheme) and de-duplicated by event id; checkouts are idempotent.
use super::*;
use crate::{audit, auth::{client_ip, Auth}, security::*};
use axum::{body::Bytes, extract::{Path, State}, http::{HeaderMap, StatusCode}, routing::{get, post}};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/payments", get(list))
        .route("/payments/checkout", post(checkout))
        .route("/public/payments/{reference}", get(public_payment))
        .route("/public/payments/{reference}/sandbox-complete", post(sandbox_complete))
        .route("/webhooks/payments/{provider}", post(webhook))
}

async fn list(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT p.*, q.number AS quote_number, d.title AS document_title FROM payments p LEFT JOIN quotes q ON q.id=p.quote_id LEFT JOIN documents d ON d.id=p.document_id WHERE p.org_id=$1 ORDER BY p.created_at DESC LIMIT 200")).bind(a.org_id).fetch_one(&st.pool).await?))
}

async fn checkout(State(st): State<AppState>, a: Auth, headers: HeaderMap, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("send")?;
    let idem = headers.get("idempotency-key").and_then(|v| v.to_str().ok()).map(String::from).ok_or(AppError::BadRequest("Idempotency-Key header is required".into()))?;
    if let Some(existing) = sqlx::query_scalar::<_, Value>(&one_sql("SELECT id, provider, provider_ref, amount, currency, status FROM payments WHERE org_id=$1 AND idempotency_key=$2")).bind(a.org_id).bind(&idem).fetch_optional(&st.pool).await? {
        let mut e = existing; e["checkout_url"] = json!(format!("{}/pay/{}", st.cfg.public_app_url, e["provider_ref"].as_str().unwrap_or(""))); e["idempotent_replay"] = json!(true);
        return Ok((StatusCode::OK, Json(e)));
    }
    let quote = s(&b, "quote_id").map(|q| parse_uuid(&q)).transpose()?;
    let doc = s(&b, "document_id").map(|q| parse_uuid(&q)).transpose()?;
    let (quote, amount, currency): (Option<Uuid>, String, String) = match (quote, doc) {
        (Some(q), _) => { let r: Option<(Value, String)> = sqlx::query_as("SELECT totals, currency FROM quotes WHERE id=$1 AND org_id=$2").bind(q).bind(a.org_id).fetch_optional(&st.pool).await?; let (t, c) = r.ok_or(AppError::NotFound)?;
            let first = t["payment_schedule"].get(0).map(|e| e["amount"].clone()).unwrap_or(t["total"].clone()); (Some(q), first.as_str().map(String::from).unwrap_or(first.to_string()), c) }
        (None, Some(d)) => { let r: Option<(Value, String)> = sqlx::query_as("SELECT q.totals, q.currency FROM quotes q WHERE q.document_id=$1 AND q.org_id=$2 ORDER BY q.version DESC LIMIT 1").bind(d).bind(a.org_id).fetch_optional(&st.pool).await?;
            let (t, c) = r.ok_or(AppError::BadRequest("document has no linked quote; amounts must come from the pricing engine".into()))?; let first = t["payment_schedule"].get(0).map(|e| e["amount"].clone()).unwrap_or(t["total"].clone());
            let q: Option<Uuid> = sqlx::query_scalar("SELECT id FROM quotes WHERE document_id=$1 ORDER BY version DESC LIMIT 1").bind(d).fetch_optional(&st.pool).await?; (q, first.as_str().map(String::from).unwrap_or(first.to_string()), c) }
        _ => return Err(AppError::BadRequest("quote_id or document_id required".into())),
    };
    let provider = if std::env::var("STRIPE_SECRET_KEY").map(|k| !k.is_empty()).unwrap_or(false) && s(&b, "provider").as_deref() == Some("stripe") { "stripe" } else { "sandbox" };
    let reference = format!("{}_{}", if provider == "stripe" { "pending" } else { "sbx" }, random_token(24));
    let id: Uuid = sqlx::query_scalar("INSERT INTO payments (org_id, document_id, quote_id, provider, provider_ref, amount, currency, idempotency_key) VALUES ($1,$2,$3,$4,$5,$6::numeric,$7,$8) RETURNING id")
        .bind(a.org_id).bind(doc).bind(quote).bind(provider).bind(&reference).bind(&amount).bind(&currency).bind(&idem).fetch_one(&st.pool).await?;
    let url = if provider == "stripe" { stripe_session(&st, id, &amount, &currency).await? } else { format!("{}/pay/{reference}", st.cfg.public_app_url) };
    audit::record_pool(&st.pool, a.org_id, doc, &a.actor(), "payment.checkout_created", json!({"payment": id, "amount": amount, "currency": currency, "provider": provider})).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id, "provider": provider, "provider_ref": reference, "amount": amount, "currency": currency, "checkout_url": url, "sandbox": provider == "sandbox"}))))
}

async fn stripe_session(st: &AppState, id: Uuid, amount: &str, currency: &str) -> AppResult<String> {
    let key = std::env::var("STRIPE_SECRET_KEY").unwrap_or_default();
    let cents: rust_decimal::Decimal = amount.parse::<rust_decimal::Decimal>().map_err(|_| AppError::BadRequest("amount".into()))? * rust_decimal::Decimal::from(100);
    let form = [("mode", "payment".to_string()), ("success_url", format!("{}/pay/success", st.cfg.public_app_url)), ("cancel_url", format!("{}/pay/cancelled", st.cfg.public_app_url)),
        ("client_reference_id", id.to_string()), ("line_items[0][quantity]", "1".into()), ("line_items[0][price_data][currency]", currency.to_lowercase()),
        ("line_items[0][price_data][unit_amount]", cents.round().to_string()), ("line_items[0][price_data][product_data][name]", "Wigmore Doc payment".into())];
    let res: Value = reqwest::Client::new().post("https://api.stripe.com/v1/checkout/sessions").basic_auth(key, Some("")).form(&form).send().await.map_err(|e| AppError::BadRequest(format!("stripe: {e}")))?.json().await.map_err(|e| AppError::BadRequest(format!("stripe: {e}")))?;
    let sid = res["id"].as_str().ok_or(AppError::BadRequest(format!("stripe error: {}", res["error"]["message"])))?;
    sqlx::query("UPDATE payments SET provider_ref=$2 WHERE id=$1").bind(id).bind(sid).execute(&st.pool).await?;
    Ok(res["url"].as_str().unwrap_or("").to_string())
}

async fn public_payment(State(st): State<AppState>, Path(reference): Path<String>) -> AppResult<Json<Value>> {
    let v: Option<Value> = sqlx::query_scalar(&one_sql("SELECT p.amount, p.currency, p.status, p.provider, o.name AS organization, o.brand_color, coalesce(q.number,'') AS reference FROM payments p JOIN organizations o ON o.id=p.org_id LEFT JOIN quotes q ON q.id=p.quote_id WHERE p.provider_ref=$1")).bind(&reference).fetch_optional(&st.pool).await?;
    v.map(Json).ok_or(AppError::NotFound)
}

/// Sandbox "card": builds a provider event, signs it like a real provider would and feeds it
/// through the exact same verified webhook path.
async fn sandbox_complete(State(st): State<AppState>, headers: HeaderMap, Path(reference): Path<String>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    if !st.public_limiter.check(&format!("pay:{}", client_ip(&headers))) { return Err(AppError::RateLimited); }
    let p: Option<String> = sqlx::query_scalar("SELECT provider FROM payments WHERE provider_ref=$1").bind(&reference).fetch_optional(&st.pool).await?;
    if p.as_deref() != Some("sandbox") { return Err(AppError::NotFound); }
    let outcome = if s(&b, "outcome").as_deref() == Some("fail") { "payment.failed" } else { "payment.succeeded" };
    let event = json!({"id": s(&b, "event_id").unwrap_or_else(|| format!("evt_{}", random_token(20))), "type": outcome, "data": {"reference": reference}});
    let raw = serde_json::to_vec(&event).unwrap();
    let ts = chrono::Utc::now().timestamp();
    let sig = format!("t={ts},v1={}", hmac_sha256_hex(st.cfg.payment_webhook_secret.as_bytes(), format!("{ts}.{}", String::from_utf8_lossy(&raw)).as_bytes()));
    process_webhook(&st, "sandbox", &sig, &raw).await
}

pub fn verify_signature(secret: &str, header: &str, raw: &[u8], tolerance_secs: i64) -> bool {
    let mut ts = None; let mut sigs = vec![];
    for part in header.split(',') { if let Some((k, v)) = part.trim().split_once('=') { match k { "t" => ts = v.parse::<i64>().ok(), "v1" => sigs.push(v.to_string()), _ => {} } } }
    let Some(t) = ts else { return false };
    if (chrono::Utc::now().timestamp() - t).abs() > tolerance_secs { return false; }
    let signed = [t.to_string().as_bytes(), b".", raw].concat();
    sigs.iter().any(|s| verify_hmac(secret.as_bytes(), &signed, s))
}

async fn webhook(State(st): State<AppState>, headers: HeaderMap, Path(provider): Path<String>, body: Bytes) -> AppResult<Json<Value>> {
    let sig = headers.get(if provider == "stripe" { "stripe-signature" } else { "x-wigmore-signature" }).and_then(|v| v.to_str().ok()).unwrap_or("").to_string();
    process_webhook(&st, &provider, &sig, &body).await
}

pub async fn process_webhook(st: &AppState, provider: &str, sig: &str, raw: &[u8]) -> AppResult<Json<Value>> {
    let secret = match provider { "sandbox" => st.cfg.payment_webhook_secret.clone(), "stripe" => std::env::var("STRIPE_WEBHOOK_SECRET").unwrap_or_default(), _ => return Err(AppError::NotFound) };
    if secret.is_empty() || !verify_signature(&secret, sig, raw, 300) { return Err(AppError::Unauthorized); }
    let ev: Value = serde_json::from_slice(raw).map_err(|_| AppError::BadRequest("invalid JSON".into()))?;
    let event_id = ev["id"].as_str().ok_or(AppError::BadRequest("event id missing".into()))?.to_string();
    let mut tx = st.pool.begin().await?;
    let fresh = sqlx::query("INSERT INTO webhook_receipts (provider, event_id) VALUES ($1,$2) ON CONFLICT DO NOTHING").bind(provider).bind(&event_id).execute(&mut *tx).await?.rows_affected() == 1;
    if !fresh { return Ok(Json(json!({"received": true, "duplicate": true}))); }
    let (kind, reference) = match provider {
        "stripe" => (match ev["type"].as_str() { Some("checkout.session.completed") => "payment.succeeded", Some("checkout.session.expired") | Some("payment_intent.payment_failed") => "payment.failed", _ => "ignored" }, ev["data"]["object"]["id"].as_str().unwrap_or("").to_string()),
        _ => (ev["type"].as_str().unwrap_or("ignored"), ev["data"]["reference"].as_str().unwrap_or("").to_string()),
    };
    if kind == "ignored" { tx.commit().await?; return Ok(Json(json!({"received": true, "ignored": true}))); }
    let new_status = if kind == "payment.succeeded" { "succeeded" } else { "failed" };
    // Only pending → succeeded/failed, and never succeeded → anything: no double settlement.
    let row: Option<(Uuid, Uuid, Option<Uuid>, Option<Uuid>, rust_decimal::Decimal, String)> = sqlx::query_as("UPDATE payments SET status=$3 WHERE provider=$1 AND provider_ref=$2 AND status IN ('pending','failed') RETURNING id, org_id, quote_id, document_id, amount, currency")
        .bind(provider).bind(&reference).bind(new_status).fetch_optional(&mut *tx).await?;
    let Some((pid, org, quote, doc, amount, cur)) = row else { tx.commit().await?; return Ok(Json(json!({"received": true, "no_change": true}))); };
    if new_status == "succeeded" { if let Some(q) = quote { sqlx::query("UPDATE quotes SET status='accepted', updated_at=now() WHERE id=$1 AND status IN ('approved','sent')").bind(q).execute(&mut *tx).await?; } }
    audit::record(&mut tx, org, doc, &format!("provider:{provider}"), &format!("payment.{new_status}"), json!({"payment": pid, "amount": amount, "currency": cur, "event_id": event_id}), audit::Ctx { ip: None, ua: None }).await?;
    tx.commit().await?;
    if new_status == "succeeded" {
        activity(&st.pool, org, doc, None, "payment").await?;
        crate::worker::emit(&st.pool, org, "payment.received", json!({"payment_id": pid, "quote_id": quote, "document_id": doc, "amount": amount, "currency": cur, "event_id": format!("pay:{pid}")})).await?;
    }
    Ok(Json(json!({"received": true, "payment_id": pid, "status": new_status})))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn signature_ok() { let raw = b"{\"id\":\"e\"}"; let t = chrono::Utc::now().timestamp(); let h = format!("t={t},v1={}", hmac_sha256_hex(b"s", format!("{t}.{}", String::from_utf8_lossy(raw)).as_bytes())); assert!(verify_signature("s", &h, raw, 300)); }
    #[test] fn signature_wrong_secret() { let raw = b"x"; let t = chrono::Utc::now().timestamp(); let h = format!("t={t},v1={}", hmac_sha256_hex(b"s", format!("{t}.x").as_bytes())); assert!(!verify_signature("other", &h, raw, 300)); }
    #[test] fn signature_replay_window() { let raw = b"x"; let t = chrono::Utc::now().timestamp() - 3600; let h = format!("t={t},v1={}", hmac_sha256_hex(b"s", format!("{t}.x").as_bytes())); assert!(!verify_signature("s", &h, raw, 300)); }
    #[test] fn signature_tampered_body() { let t = chrono::Utc::now().timestamp(); let h = format!("t={t},v1={}", hmac_sha256_hex(b"s", format!("{t}.a").as_bytes())); assert!(!verify_signature("s", &h, b"b", 300)); }
    #[test] fn signature_garbage() { assert!(!verify_signature("s", "nonsense", b"x", 300)); assert!(!verify_signature("s", "", b"x", 300)); }
}
