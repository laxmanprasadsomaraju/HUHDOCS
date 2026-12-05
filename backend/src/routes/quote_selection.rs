//! Interactive quote selection by the recipient on the signing page.
//!
//! The recipient may only (a) switch optional lines on/off and (b) change quantities of lines
//! the seller marked `recipient_adjustable`, within `min_qty..=max_qty`. Every change is
//! recalculated by the CPQ engine (decimal arithmetic, `cpq::calculate`) — the browser never
//! supplies a price. If the recalculated quote trips the quote's commercial policy
//! (`requires_approval`), signing is blocked until an internal user with `approve` permission
//! approves the changed terms. At completion the accepted terms are frozen as a new, immutable
//! quote version (status `accepted`) and their SHA-256 is bound into the certificate.
use super::*;
use crate::{audit, auth::{client_ip, Auth}, cpq, security::sha256_hex};
use axum::{extract::{Path, State}, http::{header, HeaderMap, StatusCode}, routing::{get, post}};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/public/sign/{token}/quote", get(public_quote))
        .route("/public/sign/{token}/quote-selection", post(select))
        .route("/documents/{id}/quote-selections", get(list))
        .route("/documents/{id}/quote-selections/{sid}/decision", post(decide))
}

/// First pricing table in the frozen revision that is linked to a quote.
pub fn linked_quote(content: &Value) -> Option<Uuid> {
    fn walk(n: &Value) -> Option<Uuid> {
        if n.get("type").and_then(|t| t.as_str()) == Some("pricingTable") { if let Some(q) = n.pointer("/attrs/quote_id").and_then(|q| q.as_str()).and_then(|q| q.parse().ok()) { return Some(q); } }
        n.get("content").and_then(|c| c.as_array()).and_then(|a| a.iter().find_map(walk))
    }
    walk(content)
}

/// Apply the recipient's requested changes to an engine input; rejects anything not permitted.
pub fn apply_selections(input: &cpq::QuoteInput, sel: &[Value]) -> Result<cpq::QuoteInput, String> {
    let mut out = input.clone();
    for s in sel {
        let sku = s.get("sku").and_then(|v| v.as_str()).ok_or("each selection needs a sku")?;
        let line = out.lines.iter_mut().find(|l| l.sku == sku).ok_or_else(|| format!("{sku} is not on this quote"))?;
        if let Some(sel) = s.get("selected").and_then(|v| v.as_bool()) {
            if !line.optional && !sel { return Err(format!("{sku} is required and cannot be removed")); }
            if line.optional { line.selected = sel; }
        }
        if let Some(q) = s.get("quantity") {
            let q: rust_decimal::Decimal = q.as_str().map(String::from).unwrap_or_else(|| q.to_string()).parse().map_err(|_| format!("{sku}: invalid quantity"))?;
            if q != line.quantity {
                if !line.recipient_adjustable { return Err(format!("{sku}: quantity is fixed by the seller")); }
                if q.fract() != rust_decimal::Decimal::ZERO || q < rust_decimal::Decimal::ZERO { return Err(format!("{sku}: quantity must be a whole number")); }
                line.quantity = q;
            }
        }
    }
    Ok(out)
}

#[derive(Debug, PartialEq)]
pub enum Outcome { Accepted, NeedsApproval(Vec<String>) }
/// Commercial condition check: the quote's own policy, evaluated on the recalculated totals.
pub fn outcome(t: &cpq::QuoteTotals) -> Outcome { if t.requires_approval { Outcome::NeedsApproval(t.approval_reasons.clone()) } else { Outcome::Accepted } }

pub fn totals_hash(t: &Value) -> String { sha256_hex(serde_json::to_string(t).unwrap_or_default().as_bytes()) }

async fn signer_ctx(st: &AppState, token: &str, headers: &HeaderMap) -> AppResult<(Uuid, Uuid, Uuid, String, Uuid, cpq::QuoteInput, String)> {
    let c = super::signing::resolve_public(st, token, headers).await?;
    let (rev, role): (i32, String) = sqlx::query_as("SELECT d.frozen_revision, r.role FROM documents d JOIN recipients r ON r.document_id=d.id WHERE d.id=$1 AND r.id=$2").bind(c.0).bind(c.2).fetch_one(&st.pool).await?;
    let content: Value = sqlx::query_scalar("SELECT content FROM document_versions WHERE document_id=$1 AND revision=$2 AND immutable").bind(c.0).bind(rev).fetch_one(&st.pool).await?;
    let qid = linked_quote(&content).ok_or(AppError::NotFound)?;
    let (input, cur): (Value, String) = sqlx::query_as("SELECT input, currency FROM quotes WHERE id=$1 AND org_id=$2").bind(qid).bind(c.1).fetch_one(&st.pool).await?;
    let input: cpq::QuoteInput = serde_json::from_value(input).map_err(|e| AppError::BadRequest(format!("stored quote input invalid: {e}")))?;
    Ok((c.0, c.1, c.2, role, qid, input, cur))
}

async fn latest(st: &AppState, doc: Uuid) -> AppResult<Option<Value>> {
    Ok(sqlx::query_scalar("SELECT to_jsonb(s) - 'input' FROM quote_selections s WHERE document_id=$1 AND status<>'superseded' ORDER BY created_at DESC LIMIT 1").bind(doc).fetch_optional(&st.pool).await?)
}

async fn public_quote(State(st): State<AppState>, headers: HeaderMap, Path(token): Path<String>) -> AppResult<Json<Value>> {
    let (doc, _org, _rid, role, qid, input, cur) = signer_ctx(&st, &token, &headers).await?;
    let sel = latest(&st, doc).await?;
    let effective: cpq::QuoteInput = match &sel { Some(s) => { let i: Value = sqlx::query_scalar("SELECT input FROM quote_selections WHERE id=$1").bind(s["id"].as_str().and_then(|x| Uuid::parse_str(x).ok())).fetch_one(&st.pool).await?; serde_json::from_value(i).unwrap_or(input.clone()) } None => input.clone() };
    let totals = cpq::calculate(&effective).map_err(AppError::BadRequest)?;
    let lines: Vec<Value> = effective.lines.iter().map(|l| json!({"sku": l.sku, "name": l.name, "charge_type": l.charge_type, "optional": l.optional, "selected": !l.optional || l.selected,
        "quantity": l.quantity, "adjustable": l.recipient_adjustable && role == "signer", "min_qty": l.min_qty, "max_qty": l.max_qty, "requires": l.requires_skus})).collect();
    Ok(Json(json!({"quote_id": qid, "currency": cur, "term_months": effective.term_months, "lines": lines, "totals": totals, "selection": sel, "can_edit": role == "signer",
        "interactive": effective.lines.iter().any(|l| l.optional || l.recipient_adjustable)})))
}

async fn select(State(st): State<AppState>, headers: HeaderMap, Path(token): Path<String>, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    let (doc, org, rid, role, qid, input, _cur) = signer_ctx(&st, &token, &headers).await?;
    if role != "signer" { return Err(AppError::Forbidden("only signers can change the quote".into())); }
    let sels = b.get("selections").and_then(|s| s.as_array()).cloned().ok_or(AppError::BadRequest("selections array required".into()))?;
    if sels.len() > 200 { return Err(AppError::BadRequest("too many selections".into())); }
    // Changes accumulate on top of the recipient's current selection (not the original quote).
    let base: Option<Value> = sqlx::query_scalar("SELECT input FROM quote_selections WHERE document_id=$1 AND status IN ('accepted','needs_approval','approved') ORDER BY created_at DESC LIMIT 1").bind(doc).fetch_optional(&st.pool).await?;
    let base: cpq::QuoteInput = match base { Some(b) => serde_json::from_value(b).unwrap_or(input), None => input };
    let new_input = apply_selections(&base, &sels).map_err(AppError::BadRequest)?;
    let totals = cpq::calculate(&new_input).map_err(AppError::BadRequest)?;
    let tv = serde_json::to_value(&totals).map_err(|e| AppError::Other(e.into()))?;
    let (status, reasons) = match outcome(&totals) { Outcome::Accepted => ("accepted", vec![]), Outcome::NeedsApproval(r) => ("needs_approval", r) };
    let mut tx = st.pool.begin().await?;
    sqlx::query("UPDATE quote_selections SET status='superseded' WHERE document_id=$1 AND status IN ('accepted','needs_approval','approved')").bind(doc).execute(&mut *tx).await?;
    let sid: Uuid = sqlx::query_scalar("INSERT INTO quote_selections (org_id, document_id, recipient_id, quote_id, selections, input, totals, totals_hash, status, reasons) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10) RETURNING id")
        .bind(org).bind(doc).bind(rid).bind(qid).bind(json!(sels)).bind(serde_json::to_value(&new_input).unwrap()).bind(&tv).bind(totals_hash(&tv)).bind(status).bind(&reasons).fetch_one(&mut *tx).await?;
    let ip = client_ip(&headers);
    audit::record(&mut tx, org, Some(doc), &format!("recipient:{rid}"), "quote.selection_changed", json!({"selection_id": sid, "status": status, "total": totals.total, "totals_sha256": totals_hash(&tv), "reasons": reasons}),
        audit::Ctx { ip: Some(&ip), ua: headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()) }).await?;
    tx.commit().await?;
    if status == "needs_approval" {
        let owner: Option<Uuid> = sqlx::query_scalar("SELECT owner_id FROM documents WHERE id=$1").bind(doc).fetch_one(&st.pool).await?;
        notify(&st.pool, org, owner, "Recipient changed the quote — approval needed", &reasons.join("; "), Some(&format!("/documents/{doc}"))).await?;
    }
    Ok((StatusCode::CREATED, Json(json!({"id": sid, "status": status, "reasons": reasons, "totals": tv}))))
}

async fn list(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT id, recipient_id, quote_id, selections, totals, totals_hash, status, reasons, decided_by, decided_at, accepted_quote_id, created_at FROM quote_selections WHERE document_id=$1 AND org_id=$2 ORDER BY created_at DESC")).bind(id).bind(a.org_id).fetch_one(&st.pool).await?))
}

async fn decide(State(st): State<AppState>, a: Auth, Path((id, sid)): Path<(Uuid, Uuid)>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("approve")?;
    let decision = match s(&b, "decision").as_deref() { Some("approved") => "approved", Some("rejected") => "rejected", _ => return Err(AppError::BadRequest("decision must be approved or rejected".into())) };
    let n = sqlx::query("UPDATE quote_selections SET status=$4, decided_by=$3, decided_at=now() WHERE id=$1 AND document_id=$2 AND org_id=$5 AND status='needs_approval'")
        .bind(sid).bind(id).bind(a.user_id).bind(decision).bind(a.org_id).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::Conflict("selection is not awaiting approval".into())); }
    audit::record_pool(&st.pool, a.org_id, Some(id), &a.actor(), &format!("quote.selection_{decision}"), json!({"selection_id": sid, "comment": s(&b, "comment")})).await?;
    Ok(Json(json!({"id": sid, "status": decision})))
}

/// Gate used by `complete`: signing is blocked while changed terms await (or failed) approval.
pub async fn signing_gate(st: &AppState, doc: Uuid) -> AppResult<()> {
    let s: Option<String> = sqlx::query_scalar("SELECT status FROM quote_selections WHERE document_id=$1 AND status<>'superseded' ORDER BY created_at DESC LIMIT 1").bind(doc).fetch_optional(&st.pool).await?;
    match s.as_deref() {
        Some("needs_approval") => Err(AppError::Conflict("the changed quote is awaiting the seller's approval; you can sign once it is approved".into())),
        Some("rejected") => Err(AppError::Conflict("the seller did not approve the changed quote; please revert your changes or contact the seller".into())),
        _ => Ok(()),
    }
}

/// At completion: freeze the accepted terms as a new immutable quote version and return the
/// pricing-table attrs + hash to stamp into the signed PDF/certificate.
pub async fn freeze_terms(st: &AppState, org: Uuid, doc: Uuid) -> AppResult<Option<(Value, String, Uuid)>> {
    let row: Option<(Uuid, Uuid, Value, Value, String, Option<Uuid>)> = sqlx::query_as("SELECT id, quote_id, input, totals, totals_hash, accepted_quote_id FROM quote_selections WHERE document_id=$1 AND org_id=$2 AND status IN ('accepted','approved') ORDER BY created_at DESC LIMIT 1").bind(doc).bind(org).fetch_optional(&st.pool).await?;
    let Some((sid, qid, input, totals, hash, already)) = row else { return Ok(None) };
    if let Some(done) = already { // idempotent on retried finalisation
        let cur: String = sqlx::query_scalar("SELECT currency FROM quotes WHERE id=$1").bind(done).fetch_one(&st.pool).await?;
        return Ok(Some((super::catalogue::pricing_attrs(&cur, &totals, done, &input), hash, done)));
    }
    let (number, version, company, contact, owner, book, cur): (String, i32, Option<Uuid>, Option<Uuid>, Option<Uuid>, Option<Uuid>, String) = sqlx::query_as("SELECT number, version, company_id, contact_id, owner_id, price_book_id, currency FROM quotes WHERE id=$1").bind(qid).fetch_one(&st.pool).await?;
    let mut tx = st.pool.begin().await?;
    let newq: Uuid = sqlx::query_scalar("INSERT INTO quotes (org_id, number, version, parent_quote_id, company_id, contact_id, owner_id, price_book_id, currency, status, input, totals, document_id) VALUES ($1,$2,(SELECT coalesce(max(version),0)+1 FROM quotes WHERE org_id=$1 AND number=$2),$3,$4,$5,$6,$7,$8,'accepted',$9,$10,$11) RETURNING id")
        .bind(org).bind(&number).bind(qid).bind(company).bind(contact).bind(owner).bind(book).bind(&cur).bind(&input).bind(&totals).bind(doc).fetch_one(&mut *tx).await?;
    sqlx::query("UPDATE quotes SET status='superseded' WHERE id=$1 AND status IN ('approved','sent')").bind(qid).execute(&mut *tx).await?;
    sqlx::query("UPDATE quote_selections SET accepted_quote_id=$2 WHERE id=$1").bind(sid).bind(newq).execute(&mut *tx).await?;
    audit::record(&mut tx, org, Some(doc), "system", "quote.terms_frozen", json!({"selection_id": sid, "accepted_quote_id": newq, "previous_quote_version": version, "totals_sha256": hash}), audit::Ctx { ip: None, ua: None }).await?;
    tx.commit().await?;
    Ok(Some((super::catalogue::pricing_attrs(&cur, &totals, newq, &input), hash, newq)))
}

/// Replace every linked pricing table in `content` with the frozen terms.
pub fn replace_pricing(content: &mut Value, attrs: &Value) {
    if content.get("type").and_then(|t| t.as_str()) == Some("pricingTable") { content["attrs"] = attrs.clone(); return; }
    if let Some(a) = content.get_mut("content").and_then(|c| c.as_array_mut()) { for c in a { replace_pricing(c, attrs); } }
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;
    fn input() -> cpq::QuoteInput {
        serde_json::from_value(json!({"currency":"EUR","term_months":12,"policy":{"max_discount_pct":"20"},"lines":[
            {"sku":"BASE","name":"Platform","charge_type":"recurring","unit_price":"100","quantity":"10","tax_rate":"0.23","min_qty":"5","max_qty":"50","recipient_adjustable":true},
            {"sku":"TRAIN","name":"Training","charge_type":"one_time","unit_price":"900","quantity":"1","optional":true,"selected":false},
            {"sku":"SUPPORT","name":"Premium support","charge_type":"recurring","unit_price":"50","quantity":"1","optional":true,"selected":true,"requires_skus":["BASE"]},
            {"sku":"SETUP","name":"Setup","charge_type":"one_time","unit_price":"500","quantity":"1"}]})).unwrap()
    }
    #[test] fn toggles_optional_and_recalculates() {
        let i = apply_selections(&input(), &[json!({"sku":"TRAIN","selected":true})]).unwrap();
        let before = cpq::calculate(&input()).unwrap(); let after = cpq::calculate(&i).unwrap();
        assert_eq!(after.one_time_revenue - before.one_time_revenue, dec!(900.00));
    }
    #[test] fn cannot_remove_required() { assert!(apply_selections(&input(), &[json!({"sku":"SETUP","selected":false})]).unwrap_err().contains("required")); }
    #[test] fn cannot_change_fixed_quantity() { assert!(apply_selections(&input(), &[json!({"sku":"SETUP","quantity":"3"})]).unwrap_err().contains("fixed")); }
    #[test] fn adjustable_quantity_within_bounds() {
        let i = apply_selections(&input(), &[json!({"sku":"BASE","quantity":20})]).unwrap(); assert_eq!(cpq::calculate(&i).unwrap().mrr, dec!(2050.00));
        let too_many = apply_selections(&input(), &[json!({"sku":"BASE","quantity":"60"})]).unwrap(); assert!(cpq::calculate(&too_many).unwrap_err().contains("maximum"));
        assert!(apply_selections(&input(), &[json!({"sku":"BASE","quantity":"2.5"})]).unwrap_err().contains("whole"));
    }
    #[test] fn unknown_sku_rejected() { assert!(apply_selections(&input(), &[json!({"sku":"HACK","selected":true})]).is_err()); }
    #[test] fn price_fields_are_ignored() {
        // A malicious client cannot inject a price: unknown keys are ignored, price stays engine-side.
        let i = apply_selections(&input(), &[json!({"sku":"BASE","unit_price":"0.01","total":"1"})]).unwrap(); assert_eq!(i.lines[0].unit_price, dec!(100));
    }
    #[test] fn dependency_enforced_by_engine() {
        let mut inp = input(); inp.lines[0].optional = true; inp.lines[0].selected = true;
        let i = apply_selections(&inp, &[json!({"sku":"BASE","selected":false})]).unwrap(); assert!(cpq::calculate(&i).unwrap_err().contains("requires BASE"));
    }
    #[test] fn policy_breach_requires_approval() {
        let mut inp = input(); inp.policy.approval_threshold = Some(dec!(15000));
        let i = apply_selections(&inp, &[json!({"sku":"BASE","quantity":"50"})]).unwrap();
        assert!(matches!(outcome(&cpq::calculate(&i).unwrap()), Outcome::NeedsApproval(_)));
        assert_eq!(outcome(&cpq::calculate(&inp).unwrap()), Outcome::Accepted);
    }
    #[test] fn linked_quote_found_nested() { let id = Uuid::new_v4(); assert_eq!(linked_quote(&json!({"type":"doc","content":[{"type":"columns","content":[{"type":"column","content":[{"type":"pricingTable","attrs":{"quote_id": id}}]}]}]})), Some(id)); }
    #[test] fn hash_is_stable() { let v = json!({"a":1,"b":[1,2]}); assert_eq!(totals_hash(&v), totals_hash(&v.clone())); assert_ne!(totals_hash(&v), totals_hash(&json!({"a":2}))); }
}
