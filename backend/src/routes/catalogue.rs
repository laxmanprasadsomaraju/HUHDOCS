use super::*;
use crate::{audit, auth::Auth, cpq};
use axum::{extract::{Path, Query, State}, http::StatusCode, routing::{get, post, put}};
use std::collections::HashMap;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/products", get(list_products).post(create_product))
        .route("/products/export.csv", get(export_products_csv))
        .route("/products/{id}", put(update_product).delete(archive_product))
        .route("/price-books", get(list_books).post(create_book))
        .route("/price-books/{id}/entries", get(book_entries).put(upsert_entry))
        .route("/quotes", get(list_quotes).post(create_quote))
        .route("/quotes/calculate", post(calculate))
        .route("/quotes/build-lines", post(build_lines_ep))
        .route("/quotes/{id}", get(get_quote).put(update_quote))
        .route("/quotes/{id}/versions", post(new_version))
        .route("/quotes/{id}/submit", post(submit_quote))
        .route("/quotes/{id}/decision", post(decide_quote))
        .route("/quotes/{id}/document", post(quote_to_document))
        .route("/quotes/{id}/pricing-table", get(pricing_table))
        .route("/approvals", get(list_approvals))
}

async fn list_products(State(st): State<AppState>, a: Auth, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let like = format!("%{}%", q.get("q").cloned().unwrap_or_default());
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT p.*, (SELECT e.unit_price FROM price_book_entries e JOIN price_books b ON b.id=e.price_book_id WHERE e.product_id=p.id AND b.is_default LIMIT 1) AS list_price,
        (SELECT e.tiers FROM price_book_entries e JOIN price_books b ON b.id=e.price_book_id WHERE e.product_id=p.id AND b.is_default LIMIT 1) AS tiers
        FROM products p WHERE p.org_id=$1 AND (p.name ILIKE $2 OR p.sku ILIKE $2 OR p.category ILIKE $2) ORDER BY p.category, p.name")).bind(a.org_id).bind(&like).fetch_one(&st.pool).await?))
}

fn dec(v: &Value, k: &str, d: &str) -> AppResult<rust_decimal::Decimal> {
    let raw = match v.get(k) { Some(Value::String(s)) => s.clone(), Some(Value::Number(n)) => n.to_string(), _ => d.to_string() };
    raw.parse().map_err(|_| AppError::BadRequest(format!("'{k}' must be a decimal number")))
}

async fn create_product(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let ct = s(&b, "charge_type").unwrap_or_else(|| "one_time".into());
    let pm = s(&b, "pricing_model").unwrap_or_else(|| "flat".into());
    let strs = |k: &str| -> Vec<String> { b.get(k).and_then(|x| x.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default() };
    let max_qty = match b.get("max_qty") { Some(Value::Null) | None => None, _ => Some(dec(&b, "max_qty", "0")?) };
    let mut tx = st.pool.begin().await?;
    let id: Uuid = sqlx::query_scalar("INSERT INTO products (org_id, sku, name, description, category, charge_type, billing_period_months, pricing_model, unit_cost, tax_rate, min_qty, max_qty, requires_skus, bundle_skus)
        VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14) RETURNING id")
        .bind(a.org_id).bind(req_s(&b, "sku")?).bind(req_s(&b, "name")?).bind(s(&b, "description").unwrap_or_default()).bind(s(&b, "category").unwrap_or_else(|| "General".into()))
        .bind(&ct).bind(b.get("billing_period_months").and_then(|x| x.as_i64()).unwrap_or(if ct == "recurring" { 1 } else { 1 }) as i32).bind(&pm)
        .bind(dec(&b, "unit_cost", "0")?).bind(dec(&b, "tax_rate", "0")?).bind(dec(&b, "min_qty", "1")?).bind(max_qty).bind(strs("requires_skus")).bind(strs("bundle_skus"))
        .fetch_one(&mut *tx).await.map_err(|e| match e { sqlx::Error::Database(d) if d.is_check_violation() => AppError::BadRequest("invalid charge_type or pricing_model".into()), other => other.into() })?;
    let book: Uuid = sqlx::query_scalar("SELECT id FROM price_books WHERE org_id=$1 AND is_default LIMIT 1").bind(a.org_id).fetch_one(&mut *tx).await?;
    sqlx::query("INSERT INTO price_book_entries (org_id, price_book_id, product_id, unit_price, tiers) VALUES ($1,$2,$3,$4,$5)")
        .bind(a.org_id).bind(book).bind(id).bind(dec(&b, "unit_price", "0")?).bind(b.get("tiers").cloned().unwrap_or(json!([]))).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id}))))
}

async fn update_product(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let n = sqlx::query("UPDATE products SET name=coalesce($3,name), description=coalesce($4,description), category=coalesce($5,category), active=coalesce($6,active) WHERE id=$1 AND org_id=$2")
        .bind(id).bind(a.org_id).bind(s(&b, "name")).bind(s(&b, "description")).bind(s(&b, "category")).bind(b.get("active").and_then(|x| x.as_bool())).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    if b.get("unit_price").is_some() || b.get("tiers").is_some() {
        sqlx::query("UPDATE price_book_entries e SET unit_price=coalesce($3, e.unit_price), tiers=coalesce($4, e.tiers) FROM price_books b WHERE b.id=e.price_book_id AND b.is_default AND e.product_id=$1 AND e.org_id=$2")
            .bind(id).bind(a.org_id).bind(if b.get("unit_price").is_some() { Some(dec(&b, "unit_price", "0")?) } else { None }).bind(b.get("tiers").cloned()).execute(&st.pool).await?;
    }
    Ok(Json(json!({"ok": true})))
}

async fn archive_product(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let n = sqlx::query("UPDATE products SET active=false WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    Ok(Json(json!({"ok": true})))
}

async fn list_books(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT b.*, c.name AS company_name, (SELECT count(*) FROM price_book_entries e WHERE e.price_book_id=b.id) AS entries FROM price_books b LEFT JOIN companies c ON c.id=b.company_id WHERE b.org_id=$1 ORDER BY b.is_default DESC, b.name")).bind(a.org_id).fetch_one(&st.pool).await?))
}

async fn create_book(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let company = match s(&b, "company_id") { Some(c) => { let c = parse_uuid(&c)?; let ok: Option<Uuid> = sqlx::query_scalar("SELECT id FROM companies WHERE id=$1 AND org_id=$2").bind(c).bind(a.org_id).fetch_optional(&st.pool).await?; Some(ok.ok_or(AppError::BadRequest("company not found".into()))?) } None => None };
    let cur = s(&b, "currency").unwrap_or_else(|| "EUR".into()).to_uppercase();
    if cur.len() != 3 { return Err(AppError::BadRequest("currency must be an ISO 4217 code".into())); }
    let id: Uuid = sqlx::query_scalar("INSERT INTO price_books (org_id, name, currency, company_id) VALUES ($1,$2,$3,$4) RETURNING id").bind(a.org_id).bind(req_s(&b, "name")?).bind(cur).bind(company).fetch_one(&st.pool).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id}))))
}

async fn book_entries(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let ok: Option<Uuid> = sqlx::query_scalar("SELECT id FROM price_books WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?; ok.ok_or(AppError::NotFound)?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT e.*, p.sku, p.name FROM price_book_entries e JOIN products p ON p.id=e.product_id WHERE e.price_book_id=$1 AND e.org_id=$2 ORDER BY p.name")).bind(id).bind(a.org_id).fetch_one(&st.pool).await?))
}

async fn upsert_entry(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let product = parse_uuid(&req_s(&b, "product_id")?)?;
    let ok: Option<i64> = sqlx::query_scalar("SELECT 1::bigint FROM price_books pb, products p WHERE pb.id=$1 AND pb.org_id=$3 AND p.id=$2 AND p.org_id=$3").bind(id).bind(product).bind(a.org_id).fetch_optional(&st.pool).await?;
    if ok.is_none() { return Err(AppError::NotFound); }
    sqlx::query("INSERT INTO price_book_entries (org_id, price_book_id, product_id, unit_price, tiers) VALUES ($1,$2,$3,$4,$5) ON CONFLICT (price_book_id, product_id) DO UPDATE SET unit_price=EXCLUDED.unit_price, tiers=EXCLUDED.tiers")
        .bind(a.org_id).bind(id).bind(product).bind(dec(&b, "unit_price", "0")?).bind(b.get("tiers").cloned().unwrap_or(json!([]))).execute(&st.pool).await?;
    Ok(Json(json!({"ok": true})))
}

/// Builds engine lines from catalogue references so prices always come from the price
/// book, never from the client. Line input: {product_id|sku, quantity, discount, selected, optional, usage_estimate}.
/// Price book precedence: customer-specific book (company) → requested book → default book.
pub async fn build_lines(st: &AppState, org: Uuid, body: &Value) -> AppResult<(cpq::QuoteInput, Option<Uuid>)> {
    let company = s(body, "company_id").map(|c| parse_uuid(&c)).transpose()?;
    let requested = s(body, "price_book_id").map(|c| parse_uuid(&c)).transpose()?;
    let default_book: Uuid = sqlx::query_scalar("SELECT id FROM price_books WHERE org_id=$1 AND is_default LIMIT 1").bind(org).fetch_one(&st.pool).await?;
    let customer_book: Option<Uuid> = match company { Some(c) => sqlx::query_scalar("SELECT id FROM price_books WHERE org_id=$1 AND company_id=$2 LIMIT 1").bind(org).bind(c).fetch_optional(&st.pool).await?, None => None };
    let currency: String = sqlx::query_scalar("SELECT currency FROM price_books WHERE id=$1 AND org_id=$2").bind(requested.unwrap_or(default_book)).bind(org).fetch_optional(&st.pool).await?.ok_or(AppError::BadRequest("price book not found".into()))?;
    let mut lines = vec![];
    for item in body.get("items").and_then(|i| i.as_array()).cloned().unwrap_or_default() {
        let key_id = s(&item, "product_id").map(|x| parse_uuid(&x)).transpose()?;
        let key_sku = s(&item, "sku");
        let p: Option<Value> = sqlx::query_scalar(&one_sql("SELECT p.*, coalesce(
              (SELECT json_build_object('unit_price', e.unit_price::text, 'tiers', e.tiers) FROM price_book_entries e WHERE e.product_id=p.id AND e.price_book_id=$3),
              (SELECT json_build_object('unit_price', e.unit_price::text, 'tiers', e.tiers) FROM price_book_entries e WHERE e.product_id=p.id AND e.price_book_id=$4),
              (SELECT json_build_object('unit_price', e.unit_price::text, 'tiers', e.tiers) FROM price_book_entries e WHERE e.product_id=p.id AND e.price_book_id=$5)) AS entry, p.unit_cost::text AS unit_cost_t, p.tax_rate::text AS tax_rate_t, p.min_qty::text AS min_qty_t, p.max_qty::text AS max_qty_t
            FROM products p WHERE p.org_id=$1 AND (p.id=$2 OR p.sku=$6) AND p.active"))
            .bind(org).bind(key_id).bind(customer_book).bind(requested).bind(default_book).bind(key_sku).fetch_optional(&st.pool).await?;
        let p = p.ok_or_else(|| AppError::BadRequest("unknown or inactive product in quote".into()))?;
        let entry = p.get("entry").cloned().filter(|e| !e.is_null()).ok_or_else(|| AppError::BadRequest(format!("product {} has no price in the selected price books", p["sku"])))?;
        let mut line = json!({
            "sku": p["sku"], "name": p["name"], "charge_type": p["charge_type"], "billing_period_months": p["billing_period_months"],
            "pricing_model": p["pricing_model"], "unit_price": entry["unit_price"], "tiers": entry["tiers"],
            "unit_cost": p["unit_cost_t"], "tax_rate": p["tax_rate_t"],
            "min_qty": p["min_qty_t"], "requires_skus": p["requires_skus"],
            "quantity": item.get("quantity").cloned().unwrap_or(json!("1")),
            "discount": item.get("discount").cloned().unwrap_or(json!({})),
            "optional": item.get("optional").cloned().unwrap_or(json!(false)),
            "selected": item.get("selected").cloned().unwrap_or(json!(true)),
            "recipient_adjustable": item.get("recipient_adjustable").cloned().unwrap_or(json!(false)),
        });
        if !p["max_qty_t"].is_null() { line["max_qty"] = p["max_qty_t"].clone(); }
        if let Some(u) = item.get("usage_estimate") { line["usage_estimate"] = u.clone(); }
        if let Some(q) = line.get("quantity").cloned() { if q.is_number() { line["quantity"] = json!(q.to_string()); } }
        lines.push(line);
        // bundles: auto-include bundle components at zero price
        if let Some(bs) = p["bundle_skus"].as_array() { for sku in bs { if let Some(sku) = sku.as_str() {
            let name: Option<String> = sqlx::query_scalar("SELECT name FROM products WHERE org_id=$1 AND sku=$2").bind(org).bind(sku).fetch_optional(&st.pool).await?;
            if let Some(n) = name { lines.push(json!({"sku": sku, "name": format!("{n} (bundled)"), "charge_type": "one_time", "unit_price": "0", "quantity": item.get("quantity").cloned().map(|q| if q.is_number() { json!(q.to_string()) } else { q }).unwrap_or(json!("1"))})); }
        } } }
    }
    let org_policy: Value = sqlx::query_scalar("SELECT coalesce(feature_flags->'quote_policy', '{}'::jsonb) FROM organizations WHERE id=$1").bind(org).fetch_one(&st.pool).await?;
    let input = json!({
        "currency": currency, "tax_mode": body.get("tax_mode").cloned().unwrap_or(json!("exclusive")),
        "term_months": body.get("term_months").cloned().unwrap_or(json!(12)), "annual_uplift_pct": body.get("annual_uplift_pct").cloned().unwrap_or(json!("0")),
        "proration_months": body.get("proration_months").cloned().unwrap_or(json!("0")),
        "deposit_pct": body.get("deposit_pct").cloned().unwrap_or(json!("0")),
        "quote_discount": body.get("quote_discount").cloned().unwrap_or(json!({})), "fx_rates": body.get("fx_rates").cloned().unwrap_or(json!({})),
        "policy": if org_policy.as_object().map(|o| o.is_empty()).unwrap_or(true) { json!({"max_discount_pct": "20", "min_margin_pct": "30", "approval_threshold": "100000"}) } else { org_policy },
        "lines": lines,
    });
    let input: cpq::QuoteInput = serde_json::from_value(input).map_err(|e| AppError::BadRequest(format!("invalid quote input: {e}")))?;
    Ok((input, company))
}

async fn calculate(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let (input, _) = build_lines(&st, a.org_id, &b).await?;
    let totals = cpq::calculate(&input).map_err(AppError::BadRequest)?;
    Ok(Json(json!({"input": input, "totals": totals})))
}

async fn build_lines_ep(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let (input, _) = build_lines(&st, a.org_id, &b).await?;
    Ok(Json(json!(input)))
}

async fn list_quotes(State(st): State<AppState>, a: Auth, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let status = q.get("status").cloned();
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT q.id, q.number, q.version, q.status, q.currency, q.totals->>'total' AS total, q.totals->>'tcv' AS tcv, q.totals->>'mrr' AS mrr,
        q.totals->>'gross_margin_pct' AS margin, q.approval_reasons, c.name AS company_name, u.name AS owner_name, q.created_at, q.document_id
        FROM quotes q LEFT JOIN companies c ON c.id=q.company_id LEFT JOIN users u ON u.id=q.owner_id
        WHERE q.org_id=$1 AND ($2::text IS NULL OR q.status=$2) AND q.status<>'superseded' ORDER BY q.created_at DESC LIMIT 200")).bind(a.org_id).bind(status).fetch_one(&st.pool).await?))
}

async fn create_quote(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let (input, company) = build_lines(&st, a.org_id, &b).await?;
    let totals = cpq::calculate(&input).map_err(AppError::BadRequest)?;
    let contact = s(&b, "contact_id").map(|c| parse_uuid(&c)).transpose()?;
    if let Some(c) = contact { let ok: Option<Uuid> = sqlx::query_scalar("SELECT id FROM contacts WHERE id=$1 AND org_id=$2").bind(c).bind(a.org_id).fetch_optional(&st.pool).await?; if ok.is_none() { return Err(AppError::BadRequest("contact not found".into())); } }
    if let Some(c) = company { let ok: Option<Uuid> = sqlx::query_scalar("SELECT id FROM companies WHERE id=$1 AND org_id=$2").bind(c).bind(a.org_id).fetch_optional(&st.pool).await?; if ok.is_none() { return Err(AppError::BadRequest("company not found".into())); } }
    let mut tx = st.pool.begin().await?;
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext('quote-number-' || $1::text))").bind(a.org_id.to_string()).execute(&mut *tx).await?;
    let n: i64 = sqlx::query_scalar("SELECT count(DISTINCT coalesce(parent_quote_id, id)) FROM quotes WHERE org_id=$1").bind(a.org_id).fetch_one(&mut *tx).await?;
    let number = format!("Q-{}-{:05}", chrono::Utc::now().format("%Y"), n + 1);
    let mut stored = serde_json::to_value(&input).unwrap();
    stored["request"] = b.clone();
    let id: Uuid = sqlx::query_scalar("INSERT INTO quotes (org_id, number, company_id, contact_id, owner_id, currency, input, totals, approval_reasons) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9) RETURNING id")
        .bind(a.org_id).bind(&number).bind(company).bind(contact).bind(a.user_id).bind(&input.currency).bind(&stored).bind(serde_json::to_value(&totals).unwrap()).bind(&totals.approval_reasons).fetch_one(&mut *tx).await?;
    audit::record(&mut tx, a.org_id, None, &a.actor(), "quote.created", json!({"quote": id, "number": number, "tcv": totals.tcv}), audit::Ctx { ip: None, ua: None }).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id, "number": number, "totals": totals}))))
}

async fn get_quote(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let v: Option<Value> = sqlx::query_scalar(&one_sql("SELECT q.*, c.name AS company_name, ct.first_name || ' ' || ct.last_name AS contact_name, ct.email AS contact_email,
        (SELECT coalesce(json_agg(x ORDER BY x.version),'[]') FROM (SELECT id, version, status, totals->>'total' AS total, created_at FROM quotes WHERE coalesce(parent_quote_id,id)=coalesce(q.parent_quote_id,q.id) AND org_id=q.org_id) x) AS versions
        FROM quotes q LEFT JOIN companies c ON c.id=q.company_id LEFT JOIN contacts ct ON ct.id=q.contact_id WHERE q.id=$1 AND q.org_id=$2")).bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    v.map(Json).ok_or(AppError::NotFound)
}

async fn update_quote(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let status: Option<String> = sqlx::query_scalar("SELECT status FROM quotes WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    match status.as_deref() { None => return Err(AppError::NotFound), Some("draft") | Some("rejected") => {}, Some(s) => return Err(AppError::Conflict(format!("quote is {s}; create a new version to change it"))) }
    let (input, company) = build_lines(&st, a.org_id, &b).await?;
    let totals = cpq::calculate(&input).map_err(AppError::BadRequest)?;
    let mut stored = serde_json::to_value(&input).unwrap(); stored["request"] = b.clone();
    sqlx::query("UPDATE quotes SET input=$3, totals=$4, approval_reasons=$5, company_id=coalesce($6,company_id), status='draft', updated_at=now() WHERE id=$1 AND org_id=$2")
        .bind(id).bind(a.org_id).bind(&stored).bind(serde_json::to_value(&totals).unwrap()).bind(&totals.approval_reasons).bind(company).execute(&st.pool).await?;
    Ok(Json(json!({"totals": totals})))
}

async fn new_version(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let mut tx = st.pool.begin().await?;
    let row: Option<(Uuid, i32, String)> = sqlx::query_as("SELECT coalesce(parent_quote_id,id), version, status FROM quotes WHERE id=$1 AND org_id=$2 FOR UPDATE").bind(id).bind(a.org_id).fetch_optional(&mut *tx).await?;
    let (root, _, status) = row.ok_or(AppError::NotFound)?;
    if status == "accepted" { return Err(AppError::Conflict("accepted quotes cannot be revised".into())); }
    let max_v: i32 = sqlx::query_scalar("SELECT max(version) FROM quotes WHERE coalesce(parent_quote_id,id)=$1").bind(root).fetch_one(&mut *tx).await?;
    let new_id: Uuid = sqlx::query_scalar("INSERT INTO quotes (org_id, number, version, parent_quote_id, company_id, contact_id, owner_id, price_book_id, currency, input, totals, approval_reasons)
        SELECT org_id, number, $3, $4, company_id, contact_id, $5, price_book_id, currency, input, totals, approval_reasons FROM quotes WHERE id=$1 AND org_id=$2 RETURNING id")
        .bind(id).bind(a.org_id).bind(max_v + 1).bind(root).bind(a.user_id).fetch_one(&mut *tx).await?;
    sqlx::query("UPDATE quotes SET status='superseded' WHERE coalesce(parent_quote_id,id)=$1 AND id<>$2 AND status NOT IN ('accepted')").bind(root).bind(new_id).execute(&mut *tx).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({"id": new_id, "version": max_v + 1}))))
}

async fn submit_quote(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let row: Option<(String, Vec<String>, String)> = sqlx::query_as("SELECT status, approval_reasons, number FROM quotes WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let (status, reasons, number) = row.ok_or(AppError::NotFound)?;
    if status != "draft" && status != "rejected" { return Err(AppError::Conflict(format!("quote is {status}"))); }
    if reasons.is_empty() {
        sqlx::query("UPDATE quotes SET status='approved', approved_at=now() WHERE id=$1").bind(id).execute(&st.pool).await?;
        return Ok(Json(json!({"status": "approved", "auto_approved": true})));
    }
    sqlx::query("UPDATE quotes SET status='pending_approval' WHERE id=$1").bind(id).execute(&st.pool).await?;
    sqlx::query("INSERT INTO approvals (org_id, subject_type, subject_id, requested_by, reason) VALUES ($1,'quote',$2,$3,$4)").bind(a.org_id).bind(id).bind(a.user_id).bind(reasons.join("; ")).execute(&st.pool).await?;
    let approvers: Vec<Uuid> = sqlx::query_scalar("SELECT user_id FROM memberships WHERE org_id=$1 AND (role IN ('manager','admin','owner') OR 'approve'=ANY(permissions)) AND user_id<>$2").bind(a.org_id).bind(a.user_id).fetch_all(&st.pool).await?;
    for u in approvers { notify(&st.pool, a.org_id, Some(u), &format!("Approval needed: {number}"), &reasons.join("; "), Some(&format!("/quotes/{id}"))).await?; }
    crate::worker::emit(&st.pool, a.org_id, "approval.requested", json!({"quote_id": id, "reasons": reasons})).await?;
    Ok(Json(json!({"status": "pending_approval", "reasons": reasons})))
}

async fn decide_quote(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("approve")?;
    let decision = req_s(&b, "decision")?;
    if decision != "approved" && decision != "rejected" { return Err(AppError::BadRequest("decision must be approved or rejected".into())); }
    let mut tx = st.pool.begin().await?;
    let row: Option<(String, Option<Uuid>)> = sqlx::query_as("SELECT status, owner_id FROM quotes WHERE id=$1 AND org_id=$2 FOR UPDATE").bind(id).bind(a.org_id).fetch_optional(&mut *tx).await?;
    let (status, owner) = row.ok_or(AppError::NotFound)?;
    if status != "pending_approval" { return Err(AppError::Conflict(format!("quote is {status}"))); }
    if owner == Some(a.user_id) && a.role != "owner" { return Err(AppError::Forbidden("segregation of duties: you cannot approve your own quote".into())); }
    sqlx::query("UPDATE quotes SET status=$2, approved_by=$3, approved_at=now() WHERE id=$1").bind(id).bind(&decision).bind(a.user_id).execute(&mut *tx).await?;
    sqlx::query("UPDATE approvals SET status=$2, decided_by=$3, decided_at=now(), reason=coalesce($4, reason) WHERE subject_id=$1 AND status='pending' AND org_id=$5").bind(id).bind(&decision).bind(a.user_id).bind(s(&b, "comment")).bind(a.org_id).execute(&mut *tx).await?;
    audit::record(&mut tx, a.org_id, None, &a.actor(), &format!("quote.{decision}"), json!({"quote": id, "comment": s(&b, "comment")}), audit::Ctx { ip: None, ua: None }).await?;
    tx.commit().await?;
    if let Some(o) = owner { notify(&st.pool, a.org_id, Some(o), &format!("Quote {decision}"), &s(&b, "comment").unwrap_or_default(), Some(&format!("/quotes/{id}"))).await?; }
    Ok(Json(json!({"status": decision})))
}

async fn list_approvals(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT a.*, u.name AS requested_by_name, coalesce(q.number, d.title) AS label FROM approvals a LEFT JOIN users u ON u.id=a.requested_by LEFT JOIN quotes q ON q.id=a.subject_id LEFT JOIN documents d ON d.id=a.subject_id WHERE a.org_id=$1 ORDER BY a.created_at DESC LIMIT 100")).bind(a.org_id).fetch_one(&st.pool).await?))
}

/// Pricing-table node attributes from authoritative engine output (never from user input).
pub fn pricing_attrs(cur: &str, t: &Value, quote_id: Uuid, input: &Value) -> Value {
    let excluded: std::collections::HashSet<String> = input["lines"].as_array().map(|ls| ls.iter().filter(|l| l["optional"].as_bool().unwrap_or(false) && !l["selected"].as_bool().unwrap_or(true)).filter_map(|l| l["sku"].as_str().map(String::from)).collect()).unwrap_or_default();
    let mut rows: Vec<Value> = t["lines"].as_array().cloned().unwrap_or_default().iter().filter(|l| !excluded.contains(l["sku"].as_str().unwrap_or(""))).map(|l| json!([
        format!("{}{}", l["name"].as_str().unwrap_or(""), match l["charge_type"].as_str() { Some("recurring") => " (recurring)", Some("usage") => " (usage, estimate)", _ => "" }),
        l["quantity"].as_str().map(|q| if q.contains('.') { q.trim_end_matches('0').trim_end_matches('.').to_string() } else { q.to_string() }).unwrap_or_default(), fmt_money(cur, &l["effective_unit_price"]), fmt_money(cur, &l["net_ex_tax"])])).collect();
    rows.push(json!(["Subtotal", "", "", fmt_money(cur, &t["subtotal"])]));
    rows.push(json!(["Discount", "", "", format!("-{}", fmt_money(cur, &t["discount_total"]))]));
    rows.push(json!(["Tax", "", "", fmt_money(cur, &t["tax_total"])]));
    let optional: Vec<Value> = input["lines"].as_array().map(|ls| ls.iter().filter(|l| l["optional"].as_bool().unwrap_or(false)).map(|l| l["name"].clone()).collect()).unwrap_or_default();
    json!({"rows": rows, "total": fmt_money(cur, &t["total"]), "quote_id": quote_id, "optional": optional,
        "note": format!("Calculated by the quote engine ({}). Monthly recurring {} · total contract value {}.", t["engine_version"].as_str().unwrap_or(""), fmt_money(cur, &t["mrr"]), fmt_money(cur, &t["tcv"]))})
}

/// `GET /quotes/{id}/pricing-table`: attributes for the editor's pricing block.
async fn pricing_table(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let r: Option<(String, Value, Value, String)> = sqlx::query_as("SELECT currency, totals, input, status FROM quotes WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let (cur, t, input, status) = r.ok_or(AppError::NotFound)?;
    let mut v = pricing_attrs(&cur, &t, id, &input); v["status"] = json!(status);
    Ok(Json(v))
}

pub fn fmt_money(cur: &str, v: &Value) -> String {
    let n = v.as_str().map(String::from).unwrap_or_else(|| v.to_string());
    let sym = match cur { "EUR" => "€", "USD" => "$", "GBP" => "£", _ => "" };
    let d: rust_decimal::Decimal = n.parse().unwrap_or_default();
    let d = cpq::money(d);
    let s = format!("{:.2}", d);
    let (int, frac) = s.split_once('.').unwrap_or((&s, "00"));
    let neg = int.starts_with('-'); let int = int.trim_start_matches('-');
    let grouped: String = int.chars().rev().collect::<Vec<_>>().chunks(3).map(|c| c.iter().collect::<String>()).collect::<Vec<_>>().join(",").chars().rev().collect();
    format!("{}{sym}{grouped}.{frac}{}", if neg { "-" } else { "" }, if sym.is_empty() { format!(" {cur}") } else { String::new() })
}

/// Generates a proposal document from an approved quote. The pricing table is filled from
/// the engine's stored output — never recomputed client-side or by AI.
async fn quote_to_document(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    check_document_limit(&st.pool, a.org_id).await?;
    let q: Option<Value> = sqlx::query_scalar(&one_sql("SELECT q.*, c.name AS company_name, ct.first_name AS contact_first, ct.last_name AS contact_last, ct.email AS contact_email, ct.id AS cid, o.name AS org_name
        FROM quotes q LEFT JOIN companies c ON c.id=q.company_id LEFT JOIN contacts ct ON ct.id=q.contact_id JOIN organizations o ON o.id=q.org_id WHERE q.id=$1 AND q.org_id=$2")).bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let q = q.ok_or(AppError::NotFound)?;
    let status = q["status"].as_str().unwrap_or("");
    if !["approved", "sent"].contains(&status) { return Err(AppError::Conflict("quote must be approved before generating a proposal".into())); }
    let cur = q["currency"].as_str().unwrap_or("EUR").to_string();
    let t = &q["totals"];
    let pt = pricing_attrs(&cur, t, id, &q["input"]);
    let all_rows = pt["rows"].clone();
    let p = |text: &str| json!({"type":"paragraph","content":[{"type":"text","text": text}]});
    let h = |lvl: u8, text: &str| json!({"type":"heading","attrs":{"level":lvl},"content":[{"type":"text","text": text}]});
    let content = json!({"type":"doc","content":[
        h(1, &format!("Proposal for {}", q["company_name"].as_str().unwrap_or("{{client.company}}"))),
        p(&format!("Prepared by {} · Quote {} v{}", q["org_name"].as_str().unwrap_or(""), q["number"].as_str().unwrap_or(""), q["version"])),
        h(2, "Investment"),
        {"type":"pricingTable","attrs":{"rows": all_rows, "total": pt["total"], "quote_id": id, "optional": pt["optional"], "note": pt["note"]}},
        p(&format!("Contract term: {} months. Recurring charges, total contract value and the payment schedule are shown in the pricing table and are calculated by the quote engine.", q["input"]["term_months"])),
        h(2, "Acceptance"),
        p("By signing below, the client accepts this proposal and the pricing above."),
        {"type":"signatureField","attrs":{"role":"Client signature"}},
        {"type":"signatureField","attrs":{"role":"Provider signature"}},
        {"type":"paymentBlock","attrs":{"amount": t["payment_schedule"][0]["amount"]}}
    ]});
    let vars = json!({"client.company": q["company_name"], "client.first_name": q["contact_first"], "quote.number": q["number"], "quote.total": fmt_money(&cur, &t["total"])});
    let title = format!("Proposal {} – {}", q["number"].as_str().unwrap_or(""), q["company_name"].as_str().unwrap_or("Client"));
    let doc_id = super::documents::insert_document(&st, &a, &title, "proposal", content, vars, None).await?;
    sqlx::query("UPDATE quotes SET document_id=$2 WHERE id=$1").bind(id).bind(doc_id).execute(&st.pool).await?;
    Ok((StatusCode::CREATED, Json(json!({"document_id": doc_id}))))
}

/// Catalogue CSV export (products with cost, tax and quantity rules; prices live in price books), formula-injection safe.
async fn export_products_csv(State(st): State<AppState>, a: Auth) -> AppResult<impl axum::response::IntoResponse> {
    a.require("read")?;
    let rows: Vec<(String, String, String, String, String, i32, String, String, String, String, Option<String>, bool)> = sqlx::query_as("SELECT sku, name, description, category, charge_type, billing_period_months, pricing_model, unit_cost::text, tax_rate::text, min_qty::text, max_qty::text, active FROM products WHERE org_id=$1 ORDER BY sku").bind(a.org_id).fetch_all(&st.pool).await?;
    let mut w = csv::Writer::from_writer(vec![]);
    let safe = |c: &str| if c.starts_with(['=', '+', '-', '@', '\t', '\r']) { format!("'{c}") } else { c.to_string() };
    w.write_record(["sku", "name", "description", "category", "charge_type", "billing_period_months", "pricing_model", "unit_cost", "tax_rate", "min_qty", "max_qty", "active"]).map_err(|e| AppError::Other(anyhow::anyhow!(e)))?;
    for (sku, name, desc, cat, ct, bp, pm, uc, tax, minq, maxq, act) in rows { w.write_record([safe(&sku), safe(&name), safe(&desc), safe(&cat), ct, bp.to_string(), pm, uc, tax, minq, maxq.unwrap_or_default(), act.to_string()]).map_err(|e| AppError::Other(anyhow::anyhow!(e)))?; }
    let bytes = w.into_inner().map_err(|e| AppError::Other(anyhow::anyhow!(e.to_string())))?;
    Ok(([(axum::http::header::CONTENT_TYPE, "text/csv; charset=utf-8"), (axum::http::header::CONTENT_DISPOSITION, "attachment; filename=\"catalogue.csv\"")], bytes))
}
