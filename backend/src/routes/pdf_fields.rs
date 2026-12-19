//! Positioned fields on uploaded PDFs: editor API, recipient source access, and flattening.
use super::*;
use crate::{auth::Auth, pdffields, security::*};
use axum::{extract::{Path, State}, http::{header, HeaderMap}, response::IntoResponse, routing::get};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/documents/{id}/source.pdf", get(source_pdf))
        .route("/documents/{id}/fields", get(list_fields).put(put_fields))
        .route("/public/sign/{token}/source.pdf", get(public_source))
}

pub const KINDS: [&str; 15] = ["signature", "initials", "date", "text", "checkbox", "radio", "dropdown", "name", "email", "number", "phone", "multiple", "image", "stamp", "file"];
const FIELD_COLS: &str = "id, recipient_id, kind, label, required, options, page, x::float8 AS x, y::float8 AS y, w::float8 AS w, h::float8 AS h, group_name, option_value, default_value, max_length, font_size::float8 AS font_size, value, filled_at";

fn pdf_response(bytes: Vec<u8>) -> axum::response::Response {
    ([(header::CONTENT_TYPE, "application/pdf"), (header::CACHE_CONTROL, "private, no-store"), (header::HeaderName::from_static("x-content-type-options"), "nosniff")], bytes).into_response()
}

async fn source_key(st: &AppState, org: Uuid, id: Uuid) -> AppResult<String> {
    let k: Option<(String, Option<String>)> = sqlx::query_as("SELECT kind, source_file_key FROM documents WHERE id=$1 AND org_id=$2 AND deleted_at IS NULL").bind(id).bind(org).fetch_optional(&st.pool).await?;
    match k { Some((kind, Some(key))) if kind == "pdf" => Ok(key), Some(_) => Err(AppError::BadRequest("this document is not an uploaded PDF".into())), None => Err(AppError::NotFound) }
}

async fn source_pdf(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<axum::response::Response> {
    a.require("read")?;
    let key = source_key(&st, a.org_id, id).await?;
    Ok(pdf_response(super::documents::read_object(&st, a.org_id, &key).await?))
}

async fn public_source(State(st): State<AppState>, headers: HeaderMap, Path(token): Path<String>) -> AppResult<axum::response::Response> {
    let c = super::signing::resolve_public(&st, &token, &headers).await?;
    let (doc, org, _) = c;
    let key = source_key(&st, org, doc).await?;
    Ok(pdf_response(super::documents::read_object(&st, org, &key).await?))
}

pub async fn fields_json(st: &AppState, doc: Uuid) -> AppResult<Value> {
    Ok(sqlx::query_scalar(&list_sql(&format!("SELECT {FIELD_COLS} FROM signature_fields WHERE document_id=$1 ORDER BY page NULLS LAST, sort, y, x"))).bind(doc).fetch_one(&st.pool).await?)
}

async fn list_fields(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let pages: Option<Option<Value>> = sqlx::query_scalar("SELECT pdf_pages FROM documents WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let pages = pages.ok_or(AppError::NotFound)?;
    Ok(Json(json!({"items": fields_json(&st, id).await?, "pages": pages})))
}

/// Validated, normalised field geometry and settings.
#[derive(Debug, Clone, PartialEq)]
pub struct FieldIn { pub recipient: Uuid, pub kind: String, pub label: String, pub required: bool, pub options: Vec<String>, pub page: i32, pub x: f64, pub y: f64, pub w: f64, pub h: f64,
    pub group: Option<String>, pub option_value: Option<String>, pub default_value: Option<String>, pub max_length: Option<i32>, pub font_size: f64 }

pub fn validate_field(f: &Value, pages: usize) -> Result<FieldIn, String> {
    let g = |k: &str| f.get(k).and_then(|v| v.as_f64()).ok_or(format!("field.{k} must be a number"));
    let kind = f.get("kind").and_then(|v| v.as_str()).unwrap_or("");
    if !KINDS.contains(&kind) { return Err(format!("unknown field kind '{kind}'")); }
    let page = f.get("page").and_then(|v| v.as_i64()).ok_or("field.page required")? as i32;
    if page < 1 || page as usize > pages { return Err(format!("field page {page} is outside the document (1–{pages})")); }
    let (x, y, w, h) = (g("x")?, g("y")?, g("w")?, g("h")?);
    for v in [x, y, w, h] { if !v.is_finite() { return Err("coordinates must be finite".into()); } }
    if w < 0.004 || h < 0.004 { return Err("field is too small".into()); }
    if x < 0.0 || y < 0.0 || x + w > 1.000001 || y + h > 1.000001 { return Err("field must lie within its page".into()); }
    let r = |v: f64| (v * 1e6).round() / 1e6;
    let options: Vec<String> = f.get("options").and_then(|o| o.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.trim().chars().take(120).collect::<String>())).filter(|s| !s.is_empty()).take(100).collect()).unwrap_or_default();
    if kind == "dropdown" && options.is_empty() { return Err("a dropdown needs at least one option".into()); }
    if kind == "multiple" && options.is_empty() { return Err("a multiple-choice field needs at least one option".into()); }
    let text = |k: &str, n: usize| f.get(k).and_then(|v| v.as_str()).map(|s| s.trim().chars().take(n).collect::<String>()).filter(|s| !s.is_empty());
    let group = text("group_name", 80); let option_value = text("option_value", 120);
    if kind == "radio" && (group.is_none() || option_value.is_none()) { return Err("radio buttons need a group and a value".into()); }
    let recipient = f.get("recipient_id").and_then(|v| v.as_str()).and_then(|s| Uuid::parse_str(s).ok()).ok_or("field.recipient_id required")?;
    Ok(FieldIn { recipient, kind: kind.into(), label: text("label", 120).unwrap_or_else(|| kind.into()), required: f.get("required").and_then(|v| v.as_bool()).unwrap_or(true), options,
        page, x: r(x), y: r(y), w: r(w.min(1.0 - x)), h: r(h.min(1.0 - y)), group, option_value, default_value: text("default_value", 500),
        max_length: f.get("max_length").and_then(|v| v.as_i64()).map(|n| n.clamp(1, 2000) as i32), font_size: f.get("font_size").and_then(|v| v.as_f64()).unwrap_or(11.0).clamp(6.0, 24.0) })
}

async fn put_fields(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let row: Option<(String, String, Option<Value>)> = sqlx::query_as("SELECT kind, status, pdf_pages FROM documents WHERE id=$1 AND org_id=$2 AND deleted_at IS NULL FOR UPDATE").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let (kind, status, pages) = row.ok_or(AppError::NotFound)?;
    if kind != "pdf" { return Err(AppError::BadRequest("positioned fields are for uploaded PDFs; use signature blocks in the editor".into())); }
    if !["draft", "approved", "awaiting_approval"].contains(&status.as_str()) { return Err(AppError::Conflict("fields are frozen once the document is sent".into())); }
    let n_pages = pages.as_ref().and_then(|p| p.as_array()).map(|a| a.len()).unwrap_or(0);
    let list = b.get("fields").and_then(|f| f.as_array()).cloned().ok_or(AppError::BadRequest("fields[] required".into()))?;
    if list.len() > 500 { return Err(AppError::BadRequest("at most 500 fields per document".into())); }
    let signers: Vec<Uuid> = sqlx::query_scalar("SELECT id FROM recipients WHERE document_id=$1 AND org_id=$2 AND role='signer'").bind(id).bind(a.org_id).fetch_all(&st.pool).await?;
    let mut parsed = vec![];
    for (i, f) in list.iter().enumerate() {
        let v = validate_field(f, n_pages).map_err(|e| AppError::BadRequest(format!("field {}: {e}", i + 1)))?;
        if !signers.contains(&v.recipient) { return Err(AppError::BadRequest(format!("field {}: recipient is not a signer on this document", i + 1))); }
        parsed.push(v);
    }
    let mut tx = st.pool.begin().await?;
    sqlx::query("DELETE FROM signature_fields WHERE document_id=$1 AND org_id=$2").bind(id).bind(a.org_id).execute(&mut *tx).await?;
    for (i, f) in parsed.iter().enumerate() {
        sqlx::query("INSERT INTO signature_fields (org_id, document_id, recipient_id, kind, label, required, options, page, x, y, w, h, group_name, option_value, default_value, max_length, font_size, sort)
                     VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9::float8,$10::float8,$11::float8,$12::float8,$13,$14,$15,$16,$17::float8,$18)")
            .bind(a.org_id).bind(id).bind(f.recipient).bind(&f.kind).bind(&f.label).bind(f.required).bind(&f.options).bind(f.page).bind(f.x).bind(f.y).bind(f.w).bind(f.h)
            .bind(&f.group).bind(&f.option_value).bind(&f.default_value).bind(f.max_length).bind(f.font_size).bind(i as i32).execute(&mut *tx).await?;
    }
    crate::audit::record(&mut tx, a.org_id, Some(id), &a.actor(), "document.fields_updated", json!({"fields": parsed.len()}), crate::audit::Ctx { ip: None, ua: None }).await?;
    tx.commit().await?;
    Ok(Json(json!({"items": fields_json(&st, id).await?})))
}

/// Canonical hash of the field layout (frozen at send and bound into the certificate).
pub async fn layout_hash(st: &AppState, doc: Uuid) -> AppResult<String> {
    let rows: Vec<(Uuid, String, i32, f64, f64, f64, f64, bool, Option<String>, Option<String>)> = sqlx::query_as(
        "SELECT recipient_id, kind, page, x::float8, y::float8, w::float8, h::float8, required, group_name, option_value FROM signature_fields WHERE document_id=$1 AND page IS NOT NULL ORDER BY page, sort, id").bind(doc).fetch_all(&st.pool).await?;
    let canon: Vec<String> = rows.iter().map(|r| format!("{}|{}|{}|{:.6}|{:.6}|{:.6}|{:.6}|{}|{}|{}", r.0, r.1, r.2, r.3, r.4, r.5, r.6, r.7, r.8.clone().unwrap_or_default(), r.9.clone().unwrap_or_default())).collect();
    Ok(sha256_hex(canon.join("\n").as_bytes()))
}

fn decode_image(data_url: &str) -> Option<Vec<u8>> {
    use base64::Engine;
    let b64 = data_url.split_once(";base64,")?.1;
    base64::engine::general_purpose::STANDARD.decode(b64).ok()
}

/// Flattens all filled values into the original PDF.
pub async fn flatten(st: &AppState, org: Uuid, doc: Uuid) -> AppResult<Vec<u8>> {
    let key = source_key(st, org, doc).await?;
    let src = super::documents::read_object(st, org, &key).await?;
    let rows: Vec<(String, i32, f64, f64, f64, f64, Option<String>, Option<String>, f64, String, String, Option<chrono::DateTime<chrono::Utc>>, Option<String>)> = sqlx::query_as(
        "SELECT f.kind, f.page, f.x::float8, f.y::float8, f.w::float8, f.h::float8, f.value, f.signature_method, f.font_size::float8, r.name, r.email, r.signed_at, f.option_value
         FROM signature_fields f JOIN recipients r ON r.id=f.recipient_id WHERE f.document_id=$1 AND f.page IS NOT NULL ORDER BY f.page, f.sort").bind(doc).fetch_all(&st.pool).await?;
    let mut stamps = vec![];
    for (kind, page, x, y, w, h, value, method, fs, name, email, signed_at, _opt) in rows {
        let v = match kind.as_str() {
            "signature" | "initials" => match (method.as_deref(), value) {
                (Some("drawn") | Some("uploaded"), Some(v)) => pdffields::Value::Signature { typed: None, png: decode_image(&v) },
                (_, Some(v)) => pdffields::Value::Signature { typed: Some(v), png: None },
                _ => continue,
            },
            "image" | "stamp" => match value.as_deref().and_then(decode_image) { Some(png) => pdffields::Value::Signature { typed: None, png: Some(png) }, None => continue },
            "file" => match value { Some(v) => pdffields::Value::Text(format!("Attached: {}", v.splitn(3, ':').nth(2).unwrap_or("file"))), None => continue },
            "checkbox" | "radio" => pdffields::Value::Check(value.as_deref() == Some("true")),
            "name" => pdffields::Value::Text(name),
            "email" => pdffields::Value::Text(email),
            "date" => match value.or(signed_at.map(|d| d.format("%Y-%m-%d").to_string())) { Some(v) => pdffields::Value::Text(v), None => continue },
            _ => match value { Some(v) if !v.is_empty() => pdffields::Value::Text(v), _ => continue },
        };
        stamps.push(pdffields::Stamp { page: page as u32, x, y, w, h, kind, value: v, font_size: fs });
    }
    pdffields::stamp(&src, &stamps).map_err(|e| AppError::Other(anyhow::anyhow!(e)))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn f(extra: Value) -> Value { let mut b = json!({"kind":"text","page":1,"x":0.1,"y":0.1,"w":0.2,"h":0.03,"recipient_id": Uuid::nil().to_string()}); for (k, v) in extra.as_object().unwrap() { b[k] = v.clone(); } b }
    #[test] fn accepts_valid() { assert!(validate_field(&f(json!({})), 2).is_ok()); }
    #[test] fn rejects_out_of_page() { assert!(validate_field(&f(json!({"x":0.9,"w":0.2})), 2).is_err()); assert!(validate_field(&f(json!({"page":3})), 2).is_err()); assert!(validate_field(&f(json!({"y":-0.1})), 2).is_err()); }
    #[test] fn rejects_bad_kind_and_tiny() { assert!(validate_field(&f(json!({"kind":"script"})), 1).is_err()); assert!(validate_field(&f(json!({"w":0.001})), 1).is_err()); }
    #[test] fn radio_needs_group() { assert!(validate_field(&f(json!({"kind":"radio"})), 1).is_err()); assert!(validate_field(&f(json!({"kind":"radio","group_name":"plan","option_value":"A"})), 1).is_ok()); }
    #[test] fn new_kinds() { assert!(validate_field(&f(json!({"kind":"multiple"})), 1).is_err()); assert!(validate_field(&f(json!({"kind":"multiple","options":["A","B"]})), 1).is_ok());
        for k in ["number", "phone", "image", "stamp", "file"] { assert!(validate_field(&f(json!({"kind": k})), 1).is_ok(), "{k}"); } }
    #[test] fn dropdown_needs_options() { assert!(validate_field(&f(json!({"kind":"dropdown"})), 1).is_err()); assert!(validate_field(&f(json!({"kind":"dropdown","options":["A"]})), 1).is_ok()); }
    #[test] fn rounds_and_clamps() { let v = validate_field(&f(json!({"x":0.1234567891,"font_size":99})), 1).unwrap(); assert_eq!(v.x, 0.123457); assert_eq!(v.font_size, 24.0); }
}
