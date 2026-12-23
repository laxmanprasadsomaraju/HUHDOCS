//! Brand kits and branded email campaigns.
//!
//! - Brand kits hold the logo, colours, fonts, button style, email theme, postal address,
//!   footer text and social links. The default kit also brands signing pages and every
//!   transactional email.
//! - Campaigns are built from blocks (see `emailrender`), saved as templates or started from
//!   six ready designs. The audience comes from contact tags, companies or picked contacts.
//!   Consent is required by default, and suppressed addresses are always excluded.
//! - A campaign is sent now or scheduled. Every recipient gets a personal email with
//!   document links, optional PDF attachments, open/click tracking (each can be switched off)
//!   and a one-click unsubscribe (RFC 8058 headers).
//! - Sending is a resumable background job in batches, delivered through the same outbox as
//!   every other email.
use super::*;
use crate::{auth::{client_ip, Auth}, emailrender::{self as er, Brand}, render::esc, security::*};
use axum::{body::Bytes, extract::{Multipart, Path, Query, State}, http::{header, HeaderMap, StatusCode}, response::{Html, IntoResponse, Redirect, Response}, routing::{get, post}};
use std::collections::HashMap;

const MAX_RECIPIENTS: i64 = 10_000;
const BATCH: i64 = 100;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/brand-kits", get(list_kits).post(create_kit))
        .route("/brand-kits/{id}", get(get_kit).put(update_kit).delete(delete_kit))
        .route("/brand-kits/{id}/default", post(make_default))
        .route("/brand-kits/{id}/logo", post(upload_logo))
        .route("/public/brand-logo/{id}", get(public_logo))
        .route("/email-themes", get(themes))
        .route("/email-tags", get(tags))
        .route("/email-templates", get(list_templates).post(create_template))
        .route("/email-templates/library", get(library))
        .route("/email-templates/{id}", get(get_template).put(update_template).delete(archive_template))
        .route("/email-campaigns", get(list).post(create))
        .route("/email-campaigns/preview", post(preview))
        .route("/email-campaigns/audience/preview", post(audience_preview))
        .route("/email-campaigns/{id}", get(get_one).put(update).delete(archive))
        .route("/email-campaigns/{id}/duplicate", post(duplicate))
        .route("/email-campaigns/{id}/test", post(send_test))
        .route("/email-campaigns/{id}/schedule", post(schedule))
        .route("/email-campaigns/{id}/send", post(send_now))
        .route("/email-campaigns/{id}/cancel", post(cancel))
        .route("/email-campaigns/{id}/report", get(report))
        .route("/email-campaigns/{id}/recipients", get(recipients))
        .route("/email-campaigns/{id}/recipients.csv", get(recipients_csv))
        .route("/email-recipients/suggest", get(suggest_recipients))
        .route("/email-recipients/expand", post(expand_recipients))
        .route("/email-suppressions", get(list_suppressions).post(add_suppression))
        .route("/email-suppressions/{email}", axum::routing::delete(remove_suppression))
        .route("/documents/{id}/campaigns", get(campaigns_for_document))
        .route("/public/t/o/{file}", get(track_open))
        .route("/public/t/c/{token}", get(track_click))
        .route("/public/unsubscribe/{token}", get(unsubscribe_page).post(unsubscribe))
        .route("/public/campaign-doc/{token}/{doc}", get(campaign_document))
}

pub(crate) fn base(st: &AppState) -> String { st.cfg.public_app_url.trim_end_matches('/').to_string() }
pub(crate) fn tok_hash(t: &str) -> String { sha256_hex(format!("ec:{t}").as_bytes()) }
pub(crate) fn click_sig(st: &AppState, token: &str, url: &str) -> String { hmac_sha256_hex(st.cfg.credentials_key.as_bytes(), format!("click:{token}\n{url}").as_bytes()) }
fn color_ok(v: &str) -> bool { regex::Regex::new(r"^#[0-9a-fA-F]{6}$").unwrap().is_match(v) }
pub(crate) fn str_arr(v: &Value) -> Vec<String> { v.as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect()).unwrap_or_default() }
fn uuid_arr(v: &Value) -> Vec<Uuid> { str_arr(v).iter().filter_map(|x| Uuid::parse_str(x).ok()).collect() }

// ───────────────────────── brand kits ─────────────────────────

const KIT_COLS: &str = "id, name, is_default, logo_url, logo_width, primary_color, accent_color, text_color, background_color, font_family, heading_font, button_radius, email_theme, company_address, footer_text, social, updated_at";

/// The organisation's default kit, created from its current branding when missing.
pub async fn default_kit(pool: &PgPool, org: Uuid) -> AppResult<Value> {
    if let Some(k) = sqlx::query_scalar::<_, Value>(&one_sql(&format!("SELECT {KIT_COLS} FROM brand_kits WHERE org_id=$1 AND is_default"))).bind(org).fetch_optional(pool).await? { return Ok(k); }
    sqlx::query("INSERT INTO brand_kits (org_id, name, is_default, logo_url, primary_color) SELECT id, name, true, brand_logo_url, coalesce(nullif(brand_color,''),'#1f3a2e') FROM organizations WHERE id=$1 ON CONFLICT DO NOTHING").bind(org).execute(pool).await?;
    Ok(sqlx::query_scalar(&one_sql(&format!("SELECT {KIT_COLS} FROM brand_kits WHERE org_id=$1 AND is_default"))).bind(org).fetch_one(pool).await?)
}
pub(crate) async fn kit(st: &AppState, org: Uuid, id: Option<Uuid>) -> AppResult<Value> {
    match id {
        Some(id) => sqlx::query_scalar::<_, Value>(&one_sql(&format!("SELECT {KIT_COLS} FROM brand_kits WHERE id=$1 AND org_id=$2"))).bind(id).bind(org).fetch_optional(&st.pool).await?.ok_or(AppError::NotFound),
        None => default_kit(&st.pool, org).await,
    }
}
pub(crate) async fn org_name(pool: &PgPool, org: Uuid) -> AppResult<String> { Ok(sqlx::query_scalar("SELECT name FROM organizations WHERE id=$1").bind(org).fetch_one(pool).await?) }

async fn list_kits(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?; default_kit(&st.pool, a.org_id).await?;
    Ok(Json(sqlx::query_scalar(&list_sql(&format!("SELECT {KIT_COLS} FROM brand_kits WHERE org_id=$1 ORDER BY is_default DESC, name"))).bind(a.org_id).fetch_one(&st.pool).await?))
}
async fn get_kit(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> { a.require("read")?; Ok(Json(kit(&st, a.org_id, Some(id)).await?)) }

/// Validates the editable fields of a kit. Returns the cleaned values to store.
fn clean_kit(b: &Value) -> AppResult<Value> {
    let mut out = serde_json::Map::new();
    for k in ["primary_color", "accent_color", "text_color", "background_color"] {
        if let Some(v) = b[k].as_str() { if !color_ok(v) { return Err(AppError::BadRequest(format!("{k} must be a hex colour like #1f3a2e"))); } out.insert(k.into(), json!(v.to_lowercase())); }
    }
    for k in ["font_family", "heading_font"] { if let Some(v) = b[k].as_str() { if !crate::richhtml::css_ok(v) || v.contains(['{', '}', ';']) { return Err(AppError::BadRequest(format!("{k} is not a valid font stack"))); } out.insert(k.into(), json!(v)); } }
    if let Some(v) = b["logo_url"].as_str() { if !v.is_empty() && !v.starts_with("https://") { return Err(AppError::BadRequest("logo URL must start with https://".into())); } out.insert("logo_url".into(), json!(v)); }
    if let Some(v) = b["email_theme"].as_str() { if !er::theme_ok(v) { return Err(AppError::BadRequest("unknown email theme".into())); } out.insert("email_theme".into(), json!(v)); }
    if let Some(v) = b["logo_width"].as_i64() { out.insert("logo_width".into(), json!(v.clamp(40, 400))); }
    if let Some(v) = b["button_radius"].as_i64() { out.insert("button_radius".into(), json!(v.clamp(0, 40))); }
    for (k, max) in [("name", 120), ("company_address", 400), ("footer_text", 600)] { if let Some(v) = b[k].as_str() { out.insert(k.into(), json!(v.chars().take(max).collect::<String>())); } }
    if let Some(so) = b["social"].as_object() {
        let mut m = serde_json::Map::new();
        for (k, v) in so { if let Some(u) = v.as_str().filter(|u| !u.is_empty()) { if !u.starts_with("https://") { return Err(AppError::BadRequest(format!("{k} link must start with https://"))); } m.insert(k.chars().take(20).collect(), json!(u.chars().take(300).collect::<String>())); } }
        out.insert("social".into(), Value::Object(m));
    }
    Ok(Value::Object(out))
}

async fn write_kit(st: &AppState, org: Uuid, id: Uuid, v: &Value) -> AppResult<()> {
    let txt = |k: &str| v.get(k).and_then(|x| x.as_str()).map(String::from);
    sqlx::query("UPDATE brand_kits SET name=coalesce($3,name), logo_url=CASE WHEN $4::text IS NULL THEN logo_url ELSE nullif($4,'') END, primary_color=coalesce($5,primary_color), accent_color=coalesce($6,accent_color),
        text_color=coalesce($7,text_color), background_color=coalesce($8,background_color), font_family=coalesce($9,font_family), heading_font=coalesce($10,heading_font), email_theme=coalesce($11,email_theme),
        company_address=coalesce($12,company_address), footer_text=coalesce($13,footer_text), social=coalesce($14,social), logo_width=coalesce($15,logo_width), button_radius=coalesce($16,button_radius), updated_at=now() WHERE id=$1 AND org_id=$2")
        .bind(id).bind(org).bind(txt("name")).bind(txt("logo_url")).bind(txt("primary_color")).bind(txt("accent_color")).bind(txt("text_color")).bind(txt("background_color"))
        .bind(txt("font_family")).bind(txt("heading_font")).bind(txt("email_theme")).bind(txt("company_address")).bind(txt("footer_text")).bind(v.get("social").cloned())
        .bind(v.get("logo_width").and_then(|x| x.as_i64()).map(|x| x as i32)).bind(v.get("button_radius").and_then(|x| x.as_i64()).map(|x| x as i32)).execute(&st.pool).await?;
    sync_org(st, org).await
}
/// Keep `organizations.brand_color/brand_logo_url` (signing pages, PDFs) equal to the default kit.
async fn sync_org(st: &AppState, org: Uuid) -> AppResult<()> {
    sqlx::query("UPDATE organizations o SET brand_color=k.primary_color, brand_logo_url=CASE WHEN k.logo_url LIKE 'https://%' THEN k.logo_url ELSE o.brand_logo_url END FROM brand_kits k WHERE k.org_id=o.id AND k.is_default AND o.id=$1").bind(org).execute(&st.pool).await?;
    Ok(())
}

async fn create_kit(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("settings")?;
    let v = clean_kit(&b)?; let name = v["name"].as_str().filter(|n| !n.trim().is_empty()).ok_or(AppError::BadRequest("name required".into()))?.to_string();
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM brand_kits WHERE org_id=$1").bind(a.org_id).fetch_one(&st.pool).await?;
    if n >= 20 { return Err(AppError::BadRequest("at most 20 brand kits".into())); }
    let id: Uuid = sqlx::query_scalar("INSERT INTO brand_kits (org_id, name, is_default) VALUES ($1,$2,$3) RETURNING id").bind(a.org_id).bind(&name).bind(n == 0).fetch_one(&st.pool).await?;
    write_kit(&st, a.org_id, id, &v).await?;
    crate::audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "brand_kit.created", json!({"id": id, "name": name})).await?;
    Ok((StatusCode::CREATED, Json(kit(&st, a.org_id, Some(id)).await?)))
}
async fn update_kit(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("settings")?; kit(&st, a.org_id, Some(id)).await?;
    let v = clean_kit(&b)?; write_kit(&st, a.org_id, id, &v).await?;
    crate::audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "brand_kit.updated", json!({"id": id, "fields": v.as_object().map(|m| m.keys().cloned().collect::<Vec<_>>())})).await?;
    Ok(Json(kit(&st, a.org_id, Some(id)).await?))
}
async fn delete_kit(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    a.require("settings")?;
    let k = kit(&st, a.org_id, Some(id)).await?;
    if k["is_default"] == true { return Err(AppError::BadRequest("make another kit the default before deleting this one".into())); }
    sqlx::query("DELETE FROM brand_kits WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).execute(&st.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}
async fn make_default(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("settings")?; kit(&st, a.org_id, Some(id)).await?;
    let mut tx = st.pool.begin().await?;
    sqlx::query("UPDATE brand_kits SET is_default=false WHERE org_id=$1").bind(a.org_id).execute(&mut *tx).await?;
    sqlx::query("UPDATE brand_kits SET is_default=true WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).execute(&mut *tx).await?;
    tx.commit().await?; sync_org(&st, a.org_id).await?;
    Ok(Json(kit(&st, a.org_id, Some(id)).await?))
}
async fn upload_logo(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, mut mp: Multipart) -> AppResult<Json<Value>> {
    a.require("settings")?; kit(&st, a.org_id, Some(id)).await?;
    let mut bytes: Option<Bytes> = None;
    while let Some(f) = mp.next_field().await.map_err(|e| AppError::BadRequest(e.to_string()))? { if f.name() == Some("file") { bytes = Some(f.bytes().await.map_err(|e| AppError::BadRequest(e.to_string()))?); } }
    let bytes = bytes.ok_or(AppError::BadRequest("multipart field 'file' required".into()))?;
    if bytes.len() > 1024 * 1024 { return Err(AppError::BadRequest("logo must be 1 MB or smaller".into())); }
    let mime = match sniff_mime(&bytes) { Some(m @ ("image/png" | "image/jpeg" | "image/gif")) => m, _ => return Err(AppError::BadRequest("logo must be PNG, JPEG or GIF (email clients do not show SVG)".into())) };
    scan_upload(&bytes).await.map_err(AppError::BadRequest)?;
    let (_, key) = super::documents::put_object(&st, a.org_id, "brand-logo", mime, &bytes).await?;
    let url = format!("{}/api/v1/public/brand-logo/{id}?v={}", base(&st), &sha256_hex(&bytes)[..10]);
    sqlx::query("UPDATE brand_kits SET logo_file_key=$3, logo_url=$4, updated_at=now() WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(&key).bind(&url).execute(&st.pool).await?;
    sync_org(&st, a.org_id).await?;
    Ok(Json(kit(&st, a.org_id, Some(id)).await?))
}
/// Logos must be reachable by mail clients, so this route is public (it serves only the logo).
async fn public_logo(State(st): State<AppState>, Path(id): Path<Uuid>) -> AppResult<impl IntoResponse> {
    let row: Option<(Uuid, Option<String>)> = sqlx::query_as("SELECT org_id, logo_file_key FROM brand_kits WHERE id=$1").bind(id).fetch_optional(&st.pool).await?;
    let (org, key) = row.ok_or(AppError::NotFound)?;
    let bytes = super::documents::read_object(&st, org, &key.ok_or(AppError::NotFound)?).await?;
    let mime = sniff_mime(&bytes).unwrap_or("application/octet-stream");
    Ok(([(header::CONTENT_TYPE, mime.to_string()), (header::CACHE_CONTROL, "public, max-age=86400".into()), (header::HeaderName::from_static("x-content-type-options"), "nosniff".into())], bytes))
}

async fn themes(a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(json!({"themes": er::THEMES.iter().map(|(id, n, d)| json!({"id": id, "name": n, "description": d})).collect::<Vec<_>>(),
        "merge_tags": er::MERGE_TAGS.iter().map(|(k, l)| json!({"tag": format!("{{{{{k}}}}}"), "label": l})).collect::<Vec<_>>(),
        "fonts": ["Helvetica, Arial, sans-serif", "Arial, Helvetica, sans-serif", "Verdana, Geneva, sans-serif", "Tahoma, Geneva, sans-serif", "'Trebuchet MS', Helvetica, sans-serif", "Georgia, 'Times New Roman', serif", "'Times New Roman', Times, serif", "'Courier New', Courier, monospace", "Inter, Helvetica, Arial, sans-serif"]})))
}
async fn tags(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    let rows: Vec<(String, i64)> = sqlx::query_as("SELECT t, count(*) FROM contacts c, unnest(c.tags) t WHERE c.org_id=$1 AND c.erased_at IS NULL GROUP BY t ORDER BY t").bind(a.org_id).fetch_all(&st.pool).await?;
    Ok(Json(json!(rows.into_iter().map(|(t, n)| json!({"tag": t, "contacts": n})).collect::<Vec<_>>())))
}

// ───────────────────────── templates ─────────────────────────

pub(crate) fn clean_design(v: &Value) -> AppResult<Value> {
    let blocks = v["blocks"].as_array().ok_or(AppError::BadRequest("design.blocks must be an array".into()))?;
    if blocks.len() > 80 { return Err(AppError::BadRequest("at most 80 blocks".into())); }
    const KINDS: [&str; 9] = ["heading", "text", "button", "image", "divider", "spacer", "columns", "document", "social"];
    for b in blocks { let k = b["type"].as_str().unwrap_or(""); if !KINDS.contains(&k) { return Err(AppError::BadRequest(format!("unknown block type '{k}'"))); } }
    if v.to_string().len() > 400_000 { return Err(AppError::BadRequest("design is too large".into())); }
    Ok(json!({"blocks": blocks}))
}

async fn library(a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(json!(er::library().into_iter().map(|(slug, name, subject, pre, theme, design)| json!({"slug": slug, "name": name, "subject": subject, "preheader": pre, "theme": theme, "design": design})).collect::<Vec<_>>())))
}
const TPL_COLS: &str = "id, name, subject, preheader, theme, design, library_slug, created_at, updated_at";
async fn list_templates(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(sqlx::query_scalar(&list_sql(&format!("SELECT {TPL_COLS} FROM email_templates WHERE org_id=$1 AND archived_at IS NULL ORDER BY updated_at DESC"))).bind(a.org_id).fetch_one(&st.pool).await?))
}
async fn get_template(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(sqlx::query_scalar::<_, Value>(&one_sql(&format!("SELECT {TPL_COLS} FROM email_templates WHERE id=$1 AND org_id=$2"))).bind(id).bind(a.org_id).fetch_optional(&st.pool).await?.ok_or(AppError::NotFound)?))
}
async fn create_template(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let name = req_s(&b, "name")?; let theme = s(&b, "theme").filter(|t| er::theme_ok(t)).unwrap_or("classic".into());
    let design = clean_design(&b["design"])?;
    let id: Uuid = sqlx::query_scalar("INSERT INTO email_templates (org_id, name, subject, preheader, theme, design, library_slug, created_by) VALUES ($1,$2,$3,$4,$5,$6,$7,$8) RETURNING id")
        .bind(a.org_id).bind(name.chars().take(160).collect::<String>()).bind(s(&b, "subject").unwrap_or_default()).bind(s(&b, "preheader").unwrap_or_default()).bind(theme).bind(design).bind(s(&b, "library_slug")).bind(a.user_id).fetch_one(&st.pool).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id}))))
}
async fn update_template(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let design = match b.get("design") { Some(d) => Some(clean_design(d)?), None => None };
    let n = sqlx::query("UPDATE email_templates SET name=coalesce($3,name), subject=coalesce($4,subject), preheader=coalesce($5,preheader), theme=coalesce($6,theme), design=coalesce($7,design), updated_at=now() WHERE id=$1 AND org_id=$2 AND archived_at IS NULL")
        .bind(id).bind(a.org_id).bind(s(&b, "name")).bind(s(&b, "subject")).bind(s(&b, "preheader")).bind(s(&b, "theme").filter(|t| er::theme_ok(t))).bind(design).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    Ok(Json(json!({"ok": true})))
}
async fn archive_template(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    a.require("write")?;
    sqlx::query("UPDATE email_templates SET archived_at=now() WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).execute(&st.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}

// ───────────────────────── campaigns ─────────────────────────

const CAMP_COLS: &str = "c.id, c.kind, c.to_emails, c.cc_emails, c.bcc_emails, c.journey_id, c.journey_step, c.name, c.subject, c.preheader, c.from_name, c.reply_to, c.brand_kit_id, c.theme, c.design, c.audience, c.tags, c.attach_documents, c.track_opens, c.track_clicks,
    c.status, c.scheduled_at, c.schedule_tz, c.started_at, c.sent_at, c.last_error, c.created_at, c.updated_at, u.name AS created_by_name,
    (SELECT json_build_object('total', count(*), 'pending', count(*) FILTER (WHERE r.status='pending'), 'queued', count(*) FILTER (WHERE r.status='queued'), 'sent', count(*) FILTER (WHERE r.status='sent'),
        'failed', count(*) FILTER (WHERE r.status='failed'), 'skipped', count(*) FILTER (WHERE r.status='skipped'), 'opened', count(*) FILTER (WHERE r.first_opened_at IS NOT NULL),
        'clicked', count(*) FILTER (WHERE r.first_clicked_at IS NOT NULL), 'unsubscribed', count(*) FILTER (WHERE r.unsubscribed_at IS NOT NULL)) FROM email_campaign_recipients r WHERE r.campaign_id=c.id) AS stats";

async fn load(st: &AppState, org: Uuid, id: Uuid) -> AppResult<Value> {
    sqlx::query_scalar::<_, Value>(&one_sql(&format!("SELECT {CAMP_COLS} FROM email_campaigns c LEFT JOIN users u ON u.id=c.created_by WHERE c.id=$1 AND c.org_id=$2 AND c.archived_at IS NULL"))).bind(id).bind(org).fetch_optional(&st.pool).await?.ok_or(AppError::NotFound)
}

async fn get_one(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> { a.require("read")?; Ok(Json(load(&st, a.org_id, id).await?)) }

async fn list(State(st): State<AppState>, a: Auth, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let items: Value = sqlx::query_scalar(&list_sql(&format!("SELECT {CAMP_COLS} FROM email_campaigns c LEFT JOIN users u ON u.id=c.created_by WHERE c.org_id=$1 AND c.archived_at IS NULL AND c.kind <> 'journey'
        AND ($2::text IS NULL OR c.status=$2) AND ($3::text IS NULL OR $3 = ANY(c.tags)) AND ($4::text IS NULL OR c.name ILIKE '%'||$4||'%' OR c.subject ILIKE '%'||$4||'%') ORDER BY coalesce(c.sent_at, c.scheduled_at, c.updated_at) DESC LIMIT 200")))
        .bind(a.org_id).bind(q.get("status").filter(|s| !s.is_empty())).bind(q.get("tag").filter(|s| !s.is_empty())).bind(q.get("q").filter(|s| !s.is_empty())).fetch_one(&st.pool).await?;
    Ok(Json(json!({"items": items})))
}

async fn create(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let k = default_kit(&st.pool, a.org_id).await?;
    let (mut subject, mut pre, mut theme, mut design) = (String::new(), String::new(), k["email_theme"].as_str().unwrap_or("classic").to_string(), json!({"blocks": []}));
    if let Some(slug) = s(&b, "library_slug") {
        let (_, _, su, p, th, d) = er::library().into_iter().find(|x| x.0 == slug).ok_or(AppError::BadRequest("unknown library template".into()))?;
        subject = su.into(); pre = p.into(); theme = th.into(); design = d;
    } else if let Some(tid) = s(&b, "template_id").and_then(|t| Uuid::parse_str(&t).ok()) {
        let t: Value = sqlx::query_scalar(&one_sql(&format!("SELECT {TPL_COLS} FROM email_templates WHERE id=$1 AND org_id=$2"))).bind(tid).bind(a.org_id).fetch_optional(&st.pool).await?.ok_or(AppError::NotFound)?;
        subject = t["subject"].as_str().unwrap_or("").into(); pre = t["preheader"].as_str().unwrap_or("").into(); theme = t["theme"].as_str().unwrap_or("classic").into(); design = t["design"].clone();
    }
    // document ids passed at creation fill empty document blocks (or add one)
    let docs = uuid_arr(&b["document_ids"]);
    for d in &docs { owned_doc(&st, a.org_id, *d).await?; }
    if !docs.is_empty() {
        let blocks = design["blocks"].as_array_mut().unwrap();
        let mut it = docs.iter();
        for blk in blocks.iter_mut().filter(|x| x["type"] == "document" && x["props"]["document_id"].as_str().unwrap_or("").is_empty()) { if let Some(d) = it.next() { blk["props"]["document_id"] = json!(d); } }
        for d in it { blocks.push(json!({"id": format!("doc-{}", &d.to_string()[..8]), "type": "document", "props": {"document_id": d, "label": "View document"}})); }
    }
    let kind = s(&b, "kind").unwrap_or_else(|| "broadcast".into());
    if kind != "broadcast" && kind != "direct" { return Err(AppError::BadRequest("kind must be 'broadcast' or 'direct'".into())); }
    let (to, cc, bcc) = (clean_emails(&b["to"], "To")?.unwrap_or_default(), clean_emails(&b["cc"], "Cc")?.unwrap_or_default(), clean_emails(&b["bcc"], "Bcc")?.unwrap_or_default());
    let name = s(&b, "name").filter(|n| !n.trim().is_empty()).unwrap_or_else(|| if subject.is_empty() { if kind == "direct" { "New email".into() } else { "Untitled campaign".into() } } else { subject.clone() });
    let id: Uuid = sqlx::query_scalar("INSERT INTO email_campaigns (org_id, name, subject, preheader, from_name, brand_kit_id, theme, design, tags, created_by, kind, to_emails, cc_emails, bcc_emails) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14) RETURNING id")
        .bind(a.org_id).bind(name.chars().take(160).collect::<String>()).bind(s(&b, "subject").unwrap_or(subject.clone())).bind(&pre).bind(k["name"].as_str().unwrap_or(""))
        .bind(k["id"].as_str().and_then(|x| Uuid::parse_str(x).ok())).bind(&theme).bind(clean_design(&design)?).bind(super::crm::clean_tags(&b["tags"]).unwrap_or_default()).bind(a.user_id)
        .bind(&kind).bind(&to).bind(&cc).bind(&bcc).fetch_one(&st.pool).await?;
    crate::audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "campaign.created", json!({"id": id, "name": name})).await?;
    Ok((StatusCode::CREATED, Json(load(&st, a.org_id, id).await?)))
}

pub(crate) async fn owned_doc(st: &AppState, org: Uuid, id: Uuid) -> AppResult<String> {
    sqlx::query_scalar("SELECT title FROM documents WHERE id=$1 AND org_id=$2 AND deleted_at IS NULL").bind(id).bind(org).fetch_optional(&st.pool).await?.ok_or(AppError::BadRequest("a document in this campaign no longer exists".into()))
}

/// A To/CC/BCC list: trimmed, lower-cased, de-duplicated, every address valid. None when absent.
pub(crate) fn clean_emails(v: &Value, what: &str) -> AppResult<Option<Vec<String>>> {
    let raw: Vec<String> = match v { Value::Array(a) => a.iter().filter_map(|x| x.as_str().map(String::from)).collect(), Value::String(s) => s.split([',', ';', ' ', '\n']).map(String::from).collect(), Value::Null => return Ok(None), _ => return Err(AppError::BadRequest(format!("{what} must be a list of emails"))) };
    let mut out: Vec<String> = vec![];
    for e in raw.into_iter().map(|e| e.trim().trim_matches(['<', '>']).to_lowercase()).filter(|e| !e.is_empty()) {
        if !valid_email(&e) { return Err(AppError::BadRequest(format!("{e} in {what} is not a valid email"))); }
        if !out.contains(&e) { out.push(e); }
    }
    if out.len() > 50 { return Err(AppError::BadRequest(format!("{what} can hold at most 50 addresses"))); }
    Ok(Some(out))
}

pub(crate) fn clean_audience(v: &Value) -> AppResult<Value> {
    let consent = v["consent"].as_str().unwrap_or("marketing");
    if !["marketing", "all"].contains(&consent) { return Err(AppError::BadRequest("consent must be 'marketing' or 'all'".into())); }
    let m = v["match"].as_str().unwrap_or("any"); if !["any", "all"].contains(&m) { return Err(AppError::BadRequest("match must be 'any' or 'all'".into())); }
    Ok(json!({"tags": super::crm::clean_tags(&v["tags"]).unwrap_or_default(), "match": m, "contact_ids": uuid_arr(&v["contact_ids"]), "company_ids": uuid_arr(&v["company_ids"]),
        "all_contacts": v["all_contacts"].as_bool().unwrap_or(false), "consent": consent, "lawful_basis_confirmed": v["lawful_basis_confirmed"].as_bool().unwrap_or(false)}))
}

async fn update(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let c = load(&st, a.org_id, id).await?;
    if c["status"] != "draft" { return Err(AppError::Conflict("only draft campaigns can be edited; cancel the schedule first".into())); }
    let design = match b.get("design") { Some(d) => Some(clean_design(d)?), None => None };
    let audience = match b.get("audience") { Some(d) => Some(clean_audience(d)?), None => None };
    if let Some(r) = s(&b, "reply_to").filter(|r| !r.is_empty()) { if !valid_email(&r) { return Err(AppError::BadRequest("reply-to must be an email address".into())); } }
    if let Some(t) = s(&b, "theme") { if !er::theme_ok(&t) { return Err(AppError::BadRequest("unknown theme".into())); } }
    let kit_id = match s(&b, "brand_kit_id") { Some(k) => { let k = parse_uuid(&k)?; kit(&st, a.org_id, Some(k)).await?; Some(k) } None => None };
    let clip = |k: &str, n: usize| s(&b, k).map(|v| v.chars().filter(|c| *c != '\r' && *c != '\n').take(n).collect::<String>());
    if let Some(k) = s(&b, "kind") { if k != "broadcast" && k != "direct" { return Err(AppError::BadRequest("kind must be 'broadcast' or 'direct'".into())); } }
    let (to, cc, bcc) = (clean_emails(&b["to"], "To")?, clean_emails(&b["cc"], "Cc")?, clean_emails(&b["bcc"], "Bcc")?);
    sqlx::query("UPDATE email_campaigns SET kind=coalesce($3,kind), to_emails=coalesce($4,to_emails), cc_emails=coalesce($5,cc_emails), bcc_emails=coalesce($6,bcc_emails) WHERE id=$1 AND org_id=$2")
        .bind(id).bind(a.org_id).bind(s(&b, "kind")).bind(to).bind(cc).bind(bcc).execute(&st.pool).await?;
    sqlx::query("UPDATE email_campaigns SET name=coalesce($3,name), subject=coalesce($4,subject), preheader=coalesce($5,preheader), from_name=coalesce($6,from_name), reply_to=CASE WHEN $7::text IS NULL THEN reply_to ELSE nullif($7,'') END,
        brand_kit_id=coalesce($8,brand_kit_id), theme=coalesce($9,theme), design=coalesce($10,design), audience=coalesce($11,audience), tags=coalesce($12,tags), attach_documents=coalesce($13,attach_documents),
        track_opens=coalesce($14,track_opens), track_clicks=coalesce($15,track_clicks), updated_at=now() WHERE id=$1 AND org_id=$2")
        .bind(id).bind(a.org_id).bind(clip("name", 160)).bind(clip("subject", 200)).bind(clip("preheader", 200)).bind(clip("from_name", 80)).bind(s(&b, "reply_to"))
        .bind(kit_id).bind(s(&b, "theme")).bind(design).bind(audience).bind(super::crm::clean_tags(&b["tags"]))
        .bind(b["attach_documents"].as_bool()).bind(b["track_opens"].as_bool()).bind(b["track_clicks"].as_bool()).execute(&st.pool).await?;
    Ok(Json(load(&st, a.org_id, id).await?))
}
async fn archive(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<StatusCode> {
    a.require("write")?;
    let c = load(&st, a.org_id, id).await?;
    if c["status"] == "sending" { return Err(AppError::Conflict("cancel the campaign before archiving it".into())); }
    sqlx::query("UPDATE email_campaigns SET archived_at=now(), status=CASE WHEN status='scheduled' THEN 'cancelled' ELSE status END WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).execute(&st.pool).await?;
    Ok(StatusCode::NO_CONTENT)
}
async fn duplicate(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?; load(&st, a.org_id, id).await?;
    let nid: Uuid = sqlx::query_scalar("INSERT INTO email_campaigns (org_id, name, subject, preheader, from_name, reply_to, brand_kit_id, theme, design, audience, tags, attach_documents, track_opens, track_clicks, created_by, kind, to_emails, cc_emails, bcc_emails)
        SELECT org_id, left(name || ' (copy)', 160), subject, preheader, from_name, reply_to, brand_kit_id, theme, design, audience - 'attachments', tags, attach_documents, track_opens, track_clicks, $3, CASE WHEN kind='journey' THEN 'broadcast' ELSE kind END, to_emails, cc_emails, bcc_emails FROM email_campaigns WHERE id=$1 AND org_id=$2 RETURNING id")
        .bind(id).bind(a.org_id).bind(a.user_id).fetch_one(&st.pool).await?;
    Ok((StatusCode::CREATED, Json(load(&st, a.org_id, nid).await?)))
}

// ── rendering ──

pub(crate) fn contact_vars(org_name: &str, sender: &str, c: &Value) -> serde_json::Map<String, Value> {
    let first = c["first_name"].as_str().unwrap_or(""); let last = c["last_name"].as_str().unwrap_or("");
    json!({"first_name": first, "last_name": last, "full_name": format!("{first} {last}").trim(), "email": c["email"], "company": c["company_name"].as_str().unwrap_or(""),
        "title": c["title"].as_str().unwrap_or(""), "org_name": org_name, "sender_name": sender}).as_object().unwrap().clone()
}
pub(crate) async fn doc_titles(st: &AppState, org: Uuid, design: &Value) -> AppResult<HashMap<String, String>> {
    let ids: Vec<Uuid> = er::document_ids(design).iter().filter_map(|x| Uuid::parse_str(x).ok()).collect();
    let rows: Vec<(Uuid, String)> = sqlx::query_as("SELECT id, title FROM documents WHERE org_id=$1 AND id = ANY($2) AND deleted_at IS NULL").bind(org).bind(&ids).fetch_all(&st.pool).await?;
    Ok(rows.into_iter().map(|(i, t)| (i.to_string(), t)).collect())
}

/// Preview for the editor: the exact renderer used for sending, without tracking.
async fn preview(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let design = clean_design(&b["design"])?;
    let k = kit(&st, a.org_id, s(&b, "brand_kit_id").and_then(|x| Uuid::parse_str(&x).ok())).await?;
    let on = org_name(&st.pool, a.org_id).await?; let brand = Brand::from_row(&on, &k);
    let contact: Value = match s(&b, "contact_id").and_then(|x| Uuid::parse_str(&x).ok()) {
        Some(cid) => sqlx::query_scalar(&one_sql("SELECT c.first_name, c.last_name, c.email, c.title, co.name AS company_name FROM contacts c LEFT JOIN companies co ON co.id=c.company_id WHERE c.id=$1 AND c.org_id=$2")).bind(cid).bind(a.org_id).fetch_optional(&st.pool).await?.unwrap_or(Value::Null),
        None => json!({"first_name": "Alex", "last_name": "Morgan", "email": "alex@example.com", "company_name": "Example Ltd", "title": "Operations lead"}),
    };
    let vars = contact_vars(&on, &a.name, &contact);
    let titles = doc_titles(&st, a.org_id, &design).await?;
    let theme = s(&b, "theme").unwrap_or_else(|| k["email_theme"].as_str().unwrap_or("classic").into());
    let (html, text) = {
        let link = |u: &str| u.to_string();
        // an unchosen (or deleted) document still shows as a placeholder card, so it can be clicked and set
        let docf = |id: &str| Some(match titles.get(id) { Some(t) => (format!("{}/documents/{id}", base(&st)), t.clone()), None => ("#".to_string(), "Choose a document in the block settings".to_string()) });
        let ctx = er::Ctx { vars: &vars, link: &link, document: &docf, unsubscribe_url: Some(format!("{}/unsubscribe-preview", base(&st))), open_pixel: None };
        er::render(&theme, &brand, &design, &s(&b, "subject").unwrap_or_default(), &s(&b, "preheader").unwrap_or_default(), &ctx)
    };
    Ok(Json(json!({"html": html, "text": text, "subject": er::merge(&s(&b, "subject").unwrap_or_default(), &vars), "missing_documents": er::document_ids(&design).iter().filter(|d| !titles.contains_key(*d)).collect::<Vec<_>>()})))
}

// ── audience ──

pub(crate) struct Audience { pub eligible: Vec<Value>, pub skipped: Vec<(Value, &'static str)>, pub matched: i64 }

pub(crate) async fn resolve_audience(pool: &PgPool, org: Uuid, aud: &Value) -> AppResult<Audience> {
    let aud = clean_audience(aud)?;
    let tags = str_arr(&aud["tags"]); let all_tags = aud["match"] == "all";
    let rows: Vec<Value> = sqlx::query_scalar("SELECT row_to_json(t) FROM (SELECT c.id, c.first_name, c.last_name, lower(c.email) AS email, c.title, c.marketing_consent, co.name AS company_name, c.tags,
            EXISTS (SELECT 1 FROM email_suppressions s WHERE s.org_id=c.org_id AND s.email=lower(c.email)) AS suppressed
        FROM contacts c LEFT JOIN companies co ON co.id=c.company_id WHERE c.org_id=$1 AND c.erased_at IS NULL AND (
            $2 OR c.id = ANY($3) OR c.company_id = ANY($4) OR (cardinality($5::text[]) > 0 AND (CASE WHEN $6 THEN c.tags @> $5::text[] ELSE c.tags && $5::text[] END)))
        ORDER BY c.created_at, c.id LIMIT 20001) t")
        .bind(org).bind(aud["all_contacts"].as_bool().unwrap_or(false)).bind(uuid_arr(&aud["contact_ids"])).bind(uuid_arr(&aud["company_ids"])).bind(&tags).bind(all_tags).fetch_all(pool).await?;
    let need_consent = aud["consent"] != "all";
    let mut seen = std::collections::HashSet::new(); let (mut eligible, mut skipped) = (vec![], vec![]);
    let matched = rows.len() as i64;
    for r in rows {
        let e = r["email"].as_str().unwrap_or("").to_string();
        if !seen.insert(e.clone()) { continue; }
        if !valid_email(&e) { skipped.push((r, "invalid_email")); }
        else if r["suppressed"] == true { skipped.push((r, "unsubscribed")); }
        else if need_consent && r["marketing_consent"] != true { skipped.push((r, "no_marketing_consent")); }
        else { eligible.push(r); }
    }
    Ok(Audience { eligible, skipped, matched })
}

async fn audience_preview(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let au = resolve_audience(&st.pool, a.org_id, &b["audience"]).await?;
    let count = |r: &str| au.skipped.iter().filter(|(_, x)| *x == r).count();
    Ok(Json(json!({"matched": au.matched, "eligible": au.eligible.len(), "skipped": {"no_marketing_consent": count("no_marketing_consent"), "unsubscribed": count("unsubscribed"), "invalid_email": count("invalid_email")},
        "sample": au.eligible.iter().take(25).map(|r| json!({"id": r["id"], "name": format!("{} {}", r["first_name"].as_str().unwrap_or(""), r["last_name"].as_str().unwrap_or("")).trim(), "email": r["email"], "company": r["company_name"], "tags": r["tags"]})).collect::<Vec<_>>(),
        "max": MAX_RECIPIENTS})))
}

// ── sending ──

/// Everything that must be true before a campaign may go out.
async fn ready_to_send(st: &AppState, org: Uuid, c: &Value) -> AppResult<i64> {
    if c["subject"].as_str().unwrap_or("").trim().is_empty() { return Err(AppError::BadRequest("add a subject line".into())); }
    if c["design"]["blocks"].as_array().map(|a| a.is_empty()).unwrap_or(true) { return Err(AppError::BadRequest("the email has no content yet".into())); }
    for d in er::document_ids(&c["design"]) {
        if d.is_empty() { return Err(AppError::BadRequest("a document block has no document chosen".into())); }
        owned_doc(st, org, parse_uuid(&d)?).await?;
    }
    if c["kind"] == "direct" {
        let n = |k: &str| c[k].as_array().map(|a| a.len()).unwrap_or(0);
        if n("to_emails") == 0 { return Err(AppError::BadRequest("add at least one address in To".into())); }
        if n("to_emails") + n("cc_emails") + n("bcc_emails") > 50 { return Err(AppError::BadRequest("a direct email can go to at most 50 addresses; use a campaign for more".into())); }
        return Ok((n("to_emails") + n("cc_emails") + n("bcc_emails")) as i64);
    }
    if c["bcc_emails"].as_array().map(|a| a.len()).unwrap_or(0) > 5 { return Err(AppError::BadRequest("a campaign can BCC at most 5 addresses (each gets a copy of every email)".into())); }
    let k = kit(st, org, c["brand_kit_id"].as_str().and_then(|x| Uuid::parse_str(x).ok())).await?;
    if k["company_address"].as_str().unwrap_or("").trim().len() < 8 { return Err(AppError::BadRequest("add your postal address to the brand kit; marketing emails must include it".into())); }
    if c["audience"]["consent"] == "all" && c["audience"]["lawful_basis_confirmed"] != true { return Err(AppError::BadRequest("confirm you have a lawful basis to email contacts who have not opted in".into())); }
    let au = resolve_audience(&st.pool, org, &c["audience"]).await?;
    if au.eligible.is_empty() { return Err(AppError::BadRequest("nobody in this audience can receive the campaign (check tags and marketing consent)".into())); }
    if au.eligible.len() as i64 > MAX_RECIPIENTS { return Err(AppError::BadRequest(format!("a campaign can go to at most {MAX_RECIPIENTS} people"))); }
    Ok(au.eligible.len() as i64)
}

async fn schedule(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("send")?;
    let c = load(&st, a.org_id, id).await?;
    if c["status"] != "draft" { return Err(AppError::Conflict(format!("campaign is {}", c["status"].as_str().unwrap_or("")))); }
    let at = chrono::DateTime::parse_from_rfc3339(&req_s(&b, "send_at")?).map_err(|_| AppError::BadRequest("send_at must be an ISO 8601 date-time with a timezone".into()))?.with_timezone(&chrono::Utc);
    if at < chrono::Utc::now() - chrono::Duration::minutes(1) { return Err(AppError::BadRequest("that time has already passed".into())); }
    if at > chrono::Utc::now() + chrono::Duration::days(366) { return Err(AppError::BadRequest("schedule within the next 12 months".into())); }
    let n = ready_to_send(&st, a.org_id, &c).await?;
    sqlx::query("UPDATE email_campaigns SET status='scheduled', scheduled_at=$3, schedule_tz=$4, updated_at=now() WHERE id=$1 AND org_id=$2 AND status='draft'").bind(id).bind(a.org_id).bind(at).bind(s(&b, "timezone").map(|t| t.chars().take(64).collect::<String>())).execute(&st.pool).await?;
    crate::audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "campaign.scheduled", json!({"id": id, "send_at": at, "recipients": n})).await?;
    Ok(Json(load(&st, a.org_id, id).await?))
}

async fn send_now(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("send")?;
    let c = load(&st, a.org_id, id).await?;
    if c["status"] != "draft" && c["status"] != "scheduled" { return Err(AppError::Conflict(format!("campaign is {}", c["status"].as_str().unwrap_or("")))); }
    let n = ready_to_send(&st, a.org_id, &c).await?;
    start(&st.pool, a.org_id, id).await?;
    crate::audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "campaign.sent", json!({"id": id, "recipients": n})).await?;
    Ok(Json(load(&st, a.org_id, id).await?))
}

pub async fn start(pool: &PgPool, org: Uuid, id: Uuid) -> AppResult<()> {
    let n = sqlx::query("UPDATE email_campaigns SET status='sending', scheduled_at=coalesce(scheduled_at, now()), updated_at=now() WHERE id=$1 AND org_id=$2 AND status IN ('draft','scheduled')").bind(id).bind(org).execute(pool).await?.rows_affected();
    if n == 1 { crate::worker::enqueue(pool, Some(org), "campaign_send", json!({"campaign_id": id}), 0, None).await?; }
    Ok(())
}

/// Scheduler hook (worker::scheduled): starts campaigns whose time has come.
pub async fn start_due(pool: &PgPool) -> AppResult<usize> {
    let due: Vec<(Uuid, Uuid)> = sqlx::query_as("SELECT id, org_id FROM email_campaigns WHERE status='scheduled' AND scheduled_at <= now() AND archived_at IS NULL LIMIT 50").fetch_all(pool).await?;
    for (id, org) in &due { start(pool, *org, *id).await?; }
    Ok(due.len())
}

async fn cancel(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("send")?;
    let c = load(&st, a.org_id, id).await?;
    match c["status"].as_str().unwrap_or("") {
        "scheduled" => { sqlx::query("UPDATE email_campaigns SET status='draft', scheduled_at=NULL, updated_at=now() WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).execute(&st.pool).await?; }
        "sending" => {
            sqlx::query("UPDATE email_campaign_recipients SET status='cancelled' WHERE campaign_id=$1 AND status='pending'").bind(id).execute(&st.pool).await?;
            sqlx::query("UPDATE email_campaigns SET status='cancelled', updated_at=now() WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).execute(&st.pool).await?;
        }
        s => return Err(AppError::Conflict(format!("a {s} campaign cannot be cancelled"))),
    }
    crate::audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "campaign.cancelled", json!({"id": id, "was": c["status"]})).await?;
    Ok(Json(load(&st, a.org_id, id).await?))
}

/// Renders the campaign's documents to PDF once (for attachments). Returns [(filename, storage key)].
async fn document_attachments(st: &AppState, org: Uuid, design: &Value) -> AppResult<Vec<Value>> {
    let mut out = vec![]; let mut total = 0usize;
    for d in er::document_ids(design) {
        let id = parse_uuid(&d)?;
        let doc = super::documents::load_doc(st, org, id).await?;
        let bytes = match doc["file_key"].as_str().filter(|_| doc["status"] == "completed" || doc["kind"] == "pdf") {
            Some(k) => super::documents::read_object(st, org, k).await?,
            None => super::documents::render_pdf(st, org, &doc, &doc["content"], &doc["variables"], None).await?,
        };
        total += bytes.len();
        if total > 15 * 1024 * 1024 { return Err(AppError::BadRequest("attachments exceed 15 MB; send document links instead".into())); }
        let fname = format!("{}.pdf", doc["title"].as_str().unwrap_or("document").chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-').collect::<String>().trim());
        let (_, key) = super::documents::put_object(st, org, &fname, "application/pdf", &bytes).await?;
        out.push(json!({"filename": fname, "content_type": "application/pdf", "key": key}));
    }
    Ok(out)
}

/// Job `campaign_send`: snapshot the audience once, then queue one personal email per recipient
/// in batches. Re-enqueues itself until nobody is pending, so a crash or restart resumes.
pub async fn run_send_job(st: &AppState, org: Uuid, payload: &Value) -> AppResult<()> {
    let id = payload["campaign_id"].as_str().and_then(|x| Uuid::parse_str(x).ok()).ok_or(AppError::BadRequest("campaign_id".into()))?;
    let c = match sqlx::query_scalar::<_, Value>(&one_sql(&format!("SELECT {CAMP_COLS} FROM email_campaigns c LEFT JOIN users u ON u.id=c.created_by WHERE c.id=$1 AND c.org_id=$2"))).bind(id).bind(org).fetch_optional(&st.pool).await? { Some(c) => c, None => return Ok(()) };
    if c["status"] != "sending" { return Ok(()); }
    if c["started_at"].is_null() {
        let au = if c["kind"] == "direct" {
            // one message to everyone in To/CC/BCC: one tracking row, named after the first To address
            let first = c["to_emails"][0].as_str().unwrap_or("").to_string();
            let contact: Option<Value> = sqlx::query_scalar("SELECT row_to_json(t) FROM (SELECT c.id, c.first_name, c.last_name, lower(c.email) AS email, c.title, co.name AS company_name FROM contacts c LEFT JOIN companies co ON co.id=c.company_id WHERE c.org_id=$1 AND lower(c.email)=$2 AND c.erased_at IS NULL LIMIT 1) t").bind(org).bind(&first).fetch_optional(&st.pool).await?;
            Audience { eligible: vec![contact.unwrap_or(json!({"email": first, "first_name": "", "last_name": ""}))], skipped: vec![], matched: 1 }
        } else { resolve_audience(&st.pool, org, &c["audience"]).await? };
        let mut tx = st.pool.begin().await?;
        for (r, status, reason) in au.eligible.iter().map(|r| (r, "pending", None)).chain(au.skipped.iter().map(|(r, why)| (r, "skipped", Some(*why)))) {
            let vars = json!({"contact_id": r["id"], "first_name": r["first_name"], "last_name": r["last_name"], "title": r["title"], "company_name": r["company_name"]});
            sqlx::query("INSERT INTO email_campaign_recipients (campaign_id, org_id, contact_id, email, name, vars, token_hash, status, skip_reason) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9) ON CONFLICT (campaign_id, email) DO NOTHING")
                .bind(id).bind(org).bind(r["id"].as_str().and_then(|x| Uuid::parse_str(x).ok())).bind(r["email"].as_str().unwrap_or("")).bind(format!("{} {}", r["first_name"].as_str().unwrap_or(""), r["last_name"].as_str().unwrap_or("")).trim())
                .bind(vars).bind(tok_hash(&random_token(32))).bind(status).bind(reason).execute(&mut *tx).await?;
        }
        let atts = if c["attach_documents"] == true { document_attachments(st, org, &c["design"]).await? } else { vec![] };
        sqlx::query("UPDATE email_campaigns SET started_at=now(), audience = audience || jsonb_build_object('attachments', $3::jsonb) WHERE id=$1 AND org_id=$2").bind(id).bind(org).bind(json!(atts)).execute(&mut *tx).await?;
        tx.commit().await?;
        return crate::worker::enqueue(&st.pool, Some(org), "campaign_send", json!({"campaign_id": id}), 0, None).await;
    }
    let k = kit(st, org, c["brand_kit_id"].as_str().and_then(|x| Uuid::parse_str(x).ok())).await?;
    let on = org_name(&st.pool, org).await?; let brand = Brand::from_row(&on, &k);
    let sender = c["from_name"].as_str().filter(|s| !s.is_empty()).unwrap_or(&brand.name).to_string();
    let titles = doc_titles(st, org, &c["design"]).await?;
    let atts = c["audience"]["attachments"].clone();
    let direct = c["kind"] == "direct";
    let batch: Vec<(Uuid, String, Value)> = sqlx::query_as("SELECT id, email, vars FROM email_campaign_recipients WHERE campaign_id=$1 AND status='pending' ORDER BY created_at, id LIMIT $2").bind(id).bind(BATCH).fetch_all(&st.pool).await?;
    for (rid, email, v) in &batch {
        let token = random_token(32);
        let b = base(st);
        let cv = json!({"first_name": v["first_name"], "last_name": v["last_name"], "email": email, "title": v["title"], "company_name": v["company_name"]});
        let vars = contact_vars(&on, &sender, &cv);
        let track = c["track_clicks"] == true;
        let unsub = format!("{b}/api/v1/public/unsubscribe/{token}");
        let (html, text) = {
            let link = |u: &str| if track { format!("{b}/api/v1/public/t/c/{token}?u={}&s={}", urlencoding::encode(u), click_sig(st, &token, u)) } else { u.to_string() };
            let docf = |d: &str| titles.get(d).map(|t| (format!("{b}/api/v1/public/campaign-doc/{token}/{d}"), t.clone()));
            let ctx = er::Ctx { vars: &vars, link: &link, document: &docf, unsubscribe_url: (!direct).then(|| unsub.clone()), open_pixel: (c["track_opens"] == true).then(|| format!("{b}/api/v1/public/t/o/{token}.gif")) };
            er::render(c["theme"].as_str().unwrap_or("classic"), &brand, &c["design"], c["subject"].as_str().unwrap_or(""), c["preheader"].as_str().unwrap_or(""), &ctx)
        };
        let subject = er::merge(c["subject"].as_str().unwrap_or(""), &vars);
        let headers = if direct { json!([{"name": "X-Wigmore-Campaign", "value": id.to_string()}]) } else { json!([{"name": "List-Unsubscribe", "value": format!("<{unsub}>")}, {"name": "List-Unsubscribe-Post", "value": "List-Unsubscribe=One-Click"}, {"name": "X-Wigmore-Campaign", "value": id.to_string()}]) };
        let to_extra: Vec<String> = if direct { str_arr(&c["to_emails"]).into_iter().skip(1).collect() } else { vec![] };
        let cc: Vec<String> = if direct { str_arr(&c["cc_emails"]) } else { vec![] }; let bcc = str_arr(&c["bcc_emails"]);
        let out = crate::mailer::queue_campaign(&st.pool, org, &crate::mailer::CampaignEmail { to: email, subject: &subject, text: &text, html: &html, from_name: &sender, reply_to: c["reply_to"].as_str(), headers: &headers, attachments: &atts, recipient_id: *rid, to_extra: &to_extra, cc: &cc, bcc: &bcc }).await;
        match out {
            Ok(oid) => { sqlx::query("UPDATE email_campaign_recipients SET status='queued', token_hash=$2, outbox_id=$3, queued_at=now() WHERE id=$1").bind(rid).bind(tok_hash(&token)).bind(oid).execute(&st.pool).await?; }
            Err(e) => { sqlx::query("UPDATE email_campaign_recipients SET status='failed', error=$2 WHERE id=$1").bind(rid).bind(e.to_string()).execute(&st.pool).await?; }
        }
    }
    let left: i64 = sqlx::query_scalar("SELECT count(*) FROM email_campaign_recipients WHERE campaign_id=$1 AND status='pending'").bind(id).fetch_one(&st.pool).await?;
    if left > 0 { crate::worker::enqueue(&st.pool, Some(org), "campaign_send", json!({"campaign_id": id}), 0, None).await?; }
    else {
        sqlx::query("UPDATE email_campaigns SET status='sent', sent_at=now(), updated_at=now() WHERE id=$1 AND status='sending'").bind(id).execute(&st.pool).await?;
        let owner: Option<Uuid> = sqlx::query_scalar("SELECT created_by FROM email_campaigns WHERE id=$1").bind(id).fetch_one(&st.pool).await?;
        notify(&st.pool, org, owner, &format!("Campaign sent: {}", c["name"].as_str().unwrap_or("")), "All emails are queued for delivery. Opens and clicks appear in the report.", Some(&format!("/campaigns/{id}"))).await?;
        crate::worker::emit(&st.pool, org, "campaign.sent", json!({"campaign_id": id, "name": c["name"], "kind": c["kind"], "event_id": format!("campaign.sent:{id}")})).await?;
    }
    Ok(())
}

async fn send_test(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("send")?;
    let c = load(&st, a.org_id, id).await?;
    let emails: Vec<String> = str_arr(&b["emails"]).into_iter().map(|e| e.trim().to_lowercase()).filter(|e| !e.is_empty()).collect();
    if emails.is_empty() || emails.len() > 5 { return Err(AppError::BadRequest("send a test to 1 to 5 addresses".into())); }
    for e in &emails { if !valid_email(e) { return Err(AppError::BadRequest(format!("{e} is not a valid email"))); } }
    let recent: i64 = sqlx::query_scalar("SELECT count(*) FROM outbox_emails WHERE org_id=$1 AND subject LIKE '[Test]%' AND created_at > now() - interval '1 hour'").bind(a.org_id).fetch_one(&st.pool).await?;
    if recent + emails.len() as i64 > 50 { return Err(AppError::RateLimited); }
    let k = kit(&st, a.org_id, c["brand_kit_id"].as_str().and_then(|x| Uuid::parse_str(x).ok())).await?;
    let on = org_name(&st.pool, a.org_id).await?; let brand = Brand::from_row(&on, &k);
    let titles = doc_titles(&st, a.org_id, &c["design"]).await?;
    let vars = contact_vars(&on, c["from_name"].as_str().unwrap_or(&a.name), &json!({"first_name": a.name.split(' ').next().unwrap_or(""), "last_name": a.name.split(' ').skip(1).collect::<Vec<_>>().join(" "), "email": a.email, "company_name": on}));
    let (html, text) = {
        let link = |u: &str| u.to_string();
        let docf = |d: &str| titles.get(d).map(|t| (format!("{}/documents/{d}", base(&st)), t.clone()));
        let ctx = er::Ctx { vars: &vars, link: &link, document: &docf, unsubscribe_url: Some(format!("{}/campaigns/{id}", base(&st))), open_pixel: None };
        er::render(c["theme"].as_str().unwrap_or("classic"), &brand, &c["design"], c["subject"].as_str().unwrap_or(""), c["preheader"].as_str().unwrap_or(""), &ctx)
    };
    let subject = format!("[Test] {}", er::merge(c["subject"].as_str().unwrap_or("(no subject)"), &vars));
    for e in &emails {
        crate::mailer::queue_campaign(&st.pool, a.org_id, &crate::mailer::CampaignEmail { to: e, subject: &subject, text: &text, html: &html, from_name: c["from_name"].as_str().unwrap_or(""), reply_to: c["reply_to"].as_str(), headers: &json!([]), attachments: &json!([]), recipient_id: Uuid::nil(), to_extra: &[], cc: &[], bcc: &[] }).await?;
    }
    Ok(Json(json!({"sent_to": emails})))
}

// ── reporting ──

async fn report(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let c = load(&st, a.org_id, id).await?;
    let links: Value = sqlx::query_scalar(&list_sql("SELECT url, count(*) AS clicks, count(DISTINCT recipient_id) AS people FROM email_campaign_events WHERE campaign_id=$1 AND kind IN ('click','document') GROUP BY url ORDER BY clicks DESC LIMIT 20")).bind(id).fetch_one(&st.pool).await?;
    let timeline: Value = sqlx::query_scalar(&list_sql("SELECT date_trunc('hour', created_at) AS hour, count(*) FILTER (WHERE kind='open') AS opens, count(*) FILTER (WHERE kind IN ('click','document')) AS clicks FROM email_campaign_events WHERE campaign_id=$1 GROUP BY 1 ORDER BY 1 LIMIT 500")).bind(id).fetch_one(&st.pool).await?;
    let st_ = &c["stats"]; let delivered = st_["sent"].as_i64().unwrap_or(0);
    let rate = |k: &str| if delivered > 0 { (st_[k].as_i64().unwrap_or(0) as f64 * 1000.0 / delivered as f64).round() / 10.0 } else { 0.0 };
    Ok(Json(json!({"campaign": c, "open_rate": rate("opened"), "click_rate": rate("clicked"), "unsubscribe_rate": rate("unsubscribed"), "top_links": links, "timeline": timeline,
        "note": "Opens are estimates: some mail apps block tracking pixels and others load them automatically."})))
}
async fn recipients(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("read")?; load(&st, a.org_id, id).await?;
    let limit: i64 = q.get("limit").and_then(|l| l.parse().ok()).unwrap_or(100).clamp(1, 500); let offset: i64 = q.get("offset").and_then(|l| l.parse().ok()).unwrap_or(0).max(0);
    let items: Value = sqlx::query_scalar(&list_sql("SELECT id, email, name, status, skip_reason, error, queued_at, sent_at, first_opened_at, open_count, first_clicked_at, click_count, unsubscribed_at FROM email_campaign_recipients WHERE campaign_id=$1 AND ($2::text IS NULL OR status=$2 OR ($2='opened' AND first_opened_at IS NOT NULL) OR ($2='clicked' AND first_clicked_at IS NOT NULL)) ORDER BY email LIMIT $3 OFFSET $4"))
        .bind(id).bind(q.get("status").filter(|s| !s.is_empty())).bind(limit).bind(offset).fetch_one(&st.pool).await?;
    Ok(Json(json!({"items": items})))
}
async fn recipients_csv(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<impl IntoResponse> {
    a.require("read")?; let c = load(&st, a.org_id, id).await?;
    let rows: Vec<(String, String, String, Option<String>, Option<chrono::DateTime<chrono::Utc>>, i32, i32, Option<chrono::DateTime<chrono::Utc>>)> = sqlx::query_as("SELECT email, name, status, skip_reason, sent_at, open_count, click_count, unsubscribed_at FROM email_campaign_recipients WHERE campaign_id=$1 ORDER BY email").bind(id).fetch_all(&st.pool).await?;
    let q = |s: &str| { let s = if s.starts_with(['=', '+', '-', '@']) { format!("'{s}") } else { s.to_string() }; format!("\"{}\"", s.replace('"', "\"\"")) };
    let mut out = String::from("email,name,status,skip_reason,sent_at,opens,clicks,unsubscribed_at\n");
    for (e, n, s, r, sa, o, cl, u) in rows { out.push_str(&format!("{},{},{},{},{},{o},{cl},{}\n", q(&e), q(&n), s, r.unwrap_or_default(), sa.map(|d| d.to_rfc3339()).unwrap_or_default(), u.map(|d| d.to_rfc3339()).unwrap_or_default())); }
    let fname = c["name"].as_str().unwrap_or("campaign").chars().filter(|c| c.is_alphanumeric() || *c == '-' || *c == ' ').collect::<String>();
    Ok(([(header::CONTENT_TYPE, "text/csv; charset=utf-8".to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{fname}-recipients.csv\""))], out))
}
async fn campaigns_for_document(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT c.id, c.name, c.status, c.sent_at, c.scheduled_at FROM email_campaigns c WHERE c.org_id=$1 AND c.archived_at IS NULL AND EXISTS (SELECT 1 FROM jsonb_array_elements(c.design->'blocks') b WHERE b->>'type'='document' AND b->'props'->>'document_id'=$2) ORDER BY c.updated_at DESC"))
        .bind(a.org_id).bind(id.to_string()).fetch_one(&st.pool).await?))
}

// ── recipients: suggestions and "everyone at this company / domain" ──

/// Contacts, companies and email domains matching `q`, for To/CC/BCC pickers.
async fn suggest_recipients(State(st): State<AppState>, a: Auth, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let term = q.get("q").map(|x| x.trim().to_lowercase()).unwrap_or_default();
    let like = format!("%{}%", term.replace(['%', '_'], ""));
    let contacts: Value = sqlx::query_scalar(&list_sql("SELECT c.id, trim(c.first_name || ' ' || c.last_name) AS name, lower(c.email) AS email, co.name AS company, c.company_id, c.marketing_consent FROM contacts c LEFT JOIN companies co ON co.id=c.company_id
        WHERE c.org_id=$1 AND c.erased_at IS NULL AND ($2 = '%%' OR lower(c.email) LIKE $2 OR lower(c.first_name || ' ' || c.last_name) LIKE $2 OR lower(co.name) LIKE $2) ORDER BY c.last_name, c.first_name LIMIT 12")).bind(a.org_id).bind(&like).fetch_one(&st.pool).await?;
    let companies: Value = sqlx::query_scalar(&list_sql("SELECT co.id, co.name, count(c.id) AS contacts FROM companies co JOIN contacts c ON c.company_id=co.id AND c.erased_at IS NULL WHERE co.org_id=$1 AND ($2 = '%%' OR lower(co.name) LIKE $2 OR lower(coalesce(co.domain,'')) LIKE $2) GROUP BY co.id, co.name ORDER BY co.name LIMIT 6")).bind(a.org_id).bind(&like).fetch_one(&st.pool).await?;
    let domains: Value = sqlx::query_scalar(&list_sql("SELECT split_part(lower(email), '@', 2) AS domain, count(*) AS contacts FROM contacts WHERE org_id=$1 AND erased_at IS NULL AND ($2 = '%%' OR split_part(lower(email), '@', 2) LIKE $2) GROUP BY 1 HAVING count(*) > 0 ORDER BY count(*) DESC, 1 LIMIT 6")).bind(a.org_id).bind(&like).fetch_one(&st.pool).await?;
    Ok(Json(json!({"contacts": contacts, "companies": companies, "domains": domains})))
}

/// Everyone at a company, an email domain or with a tag: the addresses to drop into To/CC/BCC.
async fn expand_recipients(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let company = s(&b, "company_id").and_then(|x| Uuid::parse_str(&x).ok());
    let domain = s(&b, "domain").map(|d| d.trim().trim_start_matches('@').to_lowercase()).filter(|d| d.contains('.') && !d.contains(['%', '_', ' ']));
    let tag = s(&b, "tag").map(|t| t.trim().to_lowercase()).filter(|t| !t.is_empty());
    if company.is_none() && domain.is_none() && tag.is_none() { return Err(AppError::BadRequest("give company_id, domain or tag".into())); }
    let only_consent = b["marketing_only"].as_bool().unwrap_or(false);
    let rows: Value = sqlx::query_scalar(&list_sql("SELECT c.id, trim(c.first_name || ' ' || c.last_name) AS name, lower(c.email) AS email, c.marketing_consent,
            EXISTS (SELECT 1 FROM email_suppressions s WHERE s.org_id=c.org_id AND s.email=lower(c.email)) AS unsubscribed
        FROM contacts c WHERE c.org_id=$1 AND c.erased_at IS NULL AND ($2::uuid IS NULL OR c.company_id=$2) AND ($3::text IS NULL OR split_part(lower(c.email), '@', 2)=$3) AND ($4::text IS NULL OR $4 = ANY(c.tags))
          AND (NOT $5 OR c.marketing_consent) ORDER BY c.last_name, c.first_name LIMIT 500"))
        .bind(a.org_id).bind(company).bind(&domain).bind(&tag).bind(only_consent).fetch_one(&st.pool).await?;
    Ok(Json(json!({"recipients": rows})))
}

/// Fires workflow triggers for campaign events, with the contact and company the email went to.
async fn emit_contact_event(pool: &PgPool, recipient: Uuid, trigger: &str, extra: Value) {
    let row: Option<(Uuid, Uuid, String, Option<Uuid>, Option<Uuid>)> = sqlx::query_as("SELECT r.org_id, r.campaign_id, r.email, r.contact_id, c.company_id FROM email_campaign_recipients r LEFT JOIN contacts c ON c.id=r.contact_id WHERE r.id=$1").bind(recipient).fetch_optional(pool).await.ok().flatten();
    if let Some((org, cid, email, contact, company)) = row {
        let mut p = json!({"campaign_id": cid, "email": email, "contact_id": contact, "company_id": company, "event_id": format!("{trigger}:{recipient}")});
        if let (Some(o), Some(e)) = (p.as_object_mut(), extra.as_object()) { for (k, v) in e { o.insert(k.clone(), v.clone()); } }
        let _ = crate::worker::emit(pool, org, trigger, p).await;
    }
}

// ── suppressions ──

async fn list_suppressions(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT email, reason, campaign_id, created_at FROM email_suppressions WHERE org_id=$1 ORDER BY created_at DESC LIMIT 5000")).bind(a.org_id).fetch_one(&st.pool).await?))
}
async fn add_suppression(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<StatusCode> {
    a.require("write")?; let e = req_s(&b, "email")?.trim().to_lowercase();
    if !valid_email(&e) { return Err(AppError::BadRequest("invalid email".into())); }
    sqlx::query("INSERT INTO email_suppressions (org_id, email, reason) VALUES ($1,$2,'manual') ON CONFLICT DO NOTHING").bind(a.org_id).bind(&e).execute(&st.pool).await?;
    Ok(StatusCode::CREATED)
}
/// Only manual entries can be lifted here; someone who unsubscribed must opt in again themselves.
async fn remove_suppression(State(st): State<AppState>, a: Auth, Path(email): Path<String>) -> AppResult<StatusCode> {
    a.require("settings")?;
    let n = sqlx::query("DELETE FROM email_suppressions WHERE org_id=$1 AND email=$2 AND reason='manual'").bind(a.org_id).bind(email.to_lowercase()).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::BadRequest("only manually added addresses can be removed; people who unsubscribed must opt in again".into())); }
    Ok(StatusCode::NO_CONTENT)
}

// ── public: tracking, unsubscribe, documents ──

async fn recipient_by_token(pool: &PgPool, token: &str) -> AppResult<Option<(Uuid, Uuid, Uuid, String)>> {
    Ok(sqlx::query_as("SELECT id, campaign_id, org_id, email FROM email_campaign_recipients WHERE token_hash=$1").bind(tok_hash(token)).fetch_optional(pool).await?)
}
const GIF: [u8; 43] = [71, 73, 70, 56, 57, 97, 1, 0, 1, 0, 128, 0, 0, 0, 0, 0, 255, 255, 255, 33, 249, 4, 1, 0, 0, 0, 0, 44, 0, 0, 0, 0, 1, 0, 1, 0, 0, 2, 2, 68, 1, 0, 59];
async fn track_open(State(st): State<AppState>, headers: HeaderMap, Path(file): Path<String>) -> Response {
    let token = file.trim_end_matches(".gif");
    if st.public_limiter.check(&format!("to:{}", client_ip(&headers))) {
        if let Ok(Some((rid, cid, _, _))) = recipient_by_token(&st.pool, token).await {
            let first: Option<bool> = sqlx::query_scalar("UPDATE email_campaign_recipients SET open_count=open_count+1, first_opened_at=coalesce(first_opened_at, now()) WHERE id=$1 RETURNING open_count=1").bind(rid).fetch_optional(&st.pool).await.ok().flatten();
            if first == Some(true) { emit_contact_event(&st.pool, rid, "email.opened", json!({})).await; }
            let _ = sqlx::query("INSERT INTO email_campaign_events (campaign_id, recipient_id, kind, user_agent) VALUES ($1,$2,'open',$3)").bind(cid).bind(rid).bind(headers.get(header::USER_AGENT).and_then(|v| v.to_str().ok()).map(|s| s.chars().take(200).collect::<String>())).execute(&st.pool).await;
        }
    }
    ([(header::CONTENT_TYPE, "image/gif"), (header::CACHE_CONTROL, "no-store, max-age=0")], GIF.to_vec()).into_response()
}
async fn track_click(State(st): State<AppState>, headers: HeaderMap, Path(token): Path<String>, Query(q): Query<HashMap<String, String>>) -> AppResult<Response> {
    let url = q.get("u").cloned().unwrap_or_default(); let sig = q.get("s").cloned().unwrap_or_default();
    // Only links we signed redirect, so this can never be an open redirect.
    if !verify_hmac(st.cfg.credentials_key.as_bytes(), format!("click:{token}\n{url}").as_bytes(), &sig) || !(url.starts_with("https://") || url.starts_with("http://")) { return Err(AppError::BadRequest("invalid link".into())); }
    if st.public_limiter.check(&format!("tc:{}", client_ip(&headers))) {
        if let Some((rid, cid, _, _)) = recipient_by_token(&st.pool, &token).await? {
            sqlx::query("UPDATE email_campaign_recipients SET click_count=click_count+1, first_clicked_at=coalesce(first_clicked_at, now()), first_opened_at=coalesce(first_opened_at, now()) WHERE id=$1").bind(rid).execute(&st.pool).await?;
            sqlx::query("INSERT INTO email_campaign_events (campaign_id, recipient_id, kind, url) VALUES ($1,$2,'click',$3)").bind(cid).bind(rid).bind(url.chars().take(1000).collect::<String>()).execute(&st.pool).await?;
            emit_contact_event(&st.pool, rid, "email.clicked", json!({"url": url, "event_id": format!("email.clicked:{rid}:{}", &sha256_hex(url.as_bytes())[..12])})).await;
        }
    }
    Ok(Redirect::to(&url).into_response())
}

fn page(brand: &Brand, title: &str, body: &str) -> Html<String> {
    Html(format!(r#"<!doctype html><html lang="en"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1"><title>{t}</title><meta name="robots" content="noindex"></head>
<body style="margin:0;background:{bg};font-family:{font};color:#1b1d1c"><main style="max-width:480px;margin:56px auto;background:#fff;border-radius:10px;border-top:4px solid {p};padding:28px 30px;box-shadow:0 1px 3px rgba(0,0,0,.07)">
<div style="font-weight:700;color:{p};margin-bottom:14px">{name}</div><h1 style="font-size:21px;margin:0 0 12px">{t}</h1>{body}</main></body></html>"#,
        t = esc(title), bg = brand.background, font = brand.font, p = brand.primary, name = esc(&brand.name)))
}
async fn brand_for(st: &AppState, org: Uuid, campaign: Uuid) -> Brand {
    let kid: Option<Uuid> = sqlx::query_scalar("SELECT brand_kit_id FROM email_campaigns WHERE id=$1").bind(campaign).fetch_optional(&st.pool).await.ok().flatten().flatten();
    let k = kit(st, org, kid).await.unwrap_or(Value::Null); let on = org_name(&st.pool, org).await.unwrap_or_default();
    Brand::from_row(&on, &k)
}
async fn unsubscribe_page(State(st): State<AppState>, Path(token): Path<String>) -> AppResult<Html<String>> {
    // GET never unsubscribes (mail scanners follow links); it shows a one-button form.
    let (rid, cid, org, email) = recipient_by_token(&st.pool, &token).await?.ok_or(AppError::NotFound)?;
    let done: Option<chrono::DateTime<chrono::Utc>> = sqlx::query_scalar("SELECT unsubscribed_at FROM email_campaign_recipients WHERE id=$1").bind(rid).fetch_one(&st.pool).await?;
    let b = brand_for(&st, org, cid).await;
    if done.is_some() { return Ok(page(&b, "You're unsubscribed", &format!("<p>{} will not receive marketing emails from {} again.</p>", esc(&email), esc(&b.name)))); }
    Ok(page(&b, "Unsubscribe", &format!(r#"<p style="line-height:1.55">Stop marketing emails from {} to <strong>{}</strong>? You'll still receive documents you're asked to sign.</p>
<form method="post"><input type="hidden" name="confirm" value="yes"><button type="submit" style="background:{p};color:{fg};border:0;border-radius:{r}px;padding:12px 20px;font-size:15px;font-weight:600;cursor:pointer">Unsubscribe</button></form>"#,
        esc(&b.name), esc(&email), p = b.primary, fg = er::on_color(&b.primary), r = b.radius)))
}
/// One-click (RFC 8058 `List-Unsubscribe=One-Click`) and the confirmation form both land here.
async fn unsubscribe(State(st): State<AppState>, Path(token): Path<String>) -> AppResult<Html<String>> {
    let (rid, cid, org, email) = recipient_by_token(&st.pool, &token).await?.ok_or(AppError::NotFound)?;
    let mut tx = st.pool.begin().await?;
    let first = sqlx::query("UPDATE email_campaign_recipients SET unsubscribed_at=now() WHERE id=$1 AND unsubscribed_at IS NULL").bind(rid).execute(&mut *tx).await?.rows_affected() == 1;
    sqlx::query("INSERT INTO email_suppressions (org_id, email, reason, campaign_id) VALUES ($1,$2,'unsubscribed',$3) ON CONFLICT (org_id, email) DO UPDATE SET reason='unsubscribed'").bind(org).bind(&email).bind(cid).execute(&mut *tx).await?;
    sqlx::query("UPDATE contacts SET marketing_consent=false, updated_at=now() WHERE org_id=$1 AND lower(email)=$2").bind(org).bind(&email).execute(&mut *tx).await?;
    if first { sqlx::query("INSERT INTO email_campaign_events (campaign_id, recipient_id, kind) VALUES ($1,$2,'unsubscribe')").bind(cid).bind(rid).execute(&mut *tx).await?; }
    tx.commit().await?;
    if first { crate::audit::record_pool(&st.pool, org, None, "recipient", "campaign.unsubscribed", json!({"campaign_id": cid, "email": email})).await?; emit_contact_event(&st.pool, rid, "contact.unsubscribed", json!({})).await; }
    let b = brand_for(&st, org, cid).await;
    Ok(page(&b, "You're unsubscribed", &format!("<p style=\"line-height:1.55\">{} will not receive marketing emails from {} again.</p>", esc(&email), esc(&b.name))))
}
async fn campaign_document(State(st): State<AppState>, headers: HeaderMap, Path((token, doc)): Path<(String, Uuid)>) -> AppResult<impl IntoResponse> {
    if !st.public_limiter.check(&format!("cd:{}", client_ip(&headers))) { return Err(AppError::RateLimited); }
    let (rid, cid, org, _) = recipient_by_token(&st.pool, &token).await?.ok_or(AppError::NotFound)?;
    let design: Value = sqlx::query_scalar("SELECT design FROM email_campaigns WHERE id=$1").bind(cid).fetch_one(&st.pool).await?;
    if !er::document_ids(&design).contains(&doc.to_string()) { return Err(AppError::NotFound); } // only documents this campaign shared
    let d = super::documents::load_doc(&st, org, doc).await?;
    let bytes = match d["file_key"].as_str().filter(|_| d["status"] == "completed" || d["kind"] == "pdf") {
        Some(k) => super::documents::read_object(&st, org, k).await?,
        None => super::documents::render_pdf(&st, org, &d, &d["content"], &d["variables"], None).await?,
    };
    sqlx::query("UPDATE email_campaign_recipients SET click_count=click_count+1, first_clicked_at=coalesce(first_clicked_at, now()), first_opened_at=coalesce(first_opened_at, now()) WHERE id=$1").bind(rid).execute(&st.pool).await?;
    sqlx::query("INSERT INTO email_campaign_events (campaign_id, recipient_id, kind, url) VALUES ($1,$2,'document',$3)").bind(cid).bind(rid).bind(format!("document: {}", d["title"].as_str().unwrap_or(""))).execute(&st.pool).await?;
    let fname = format!("{}.pdf", d["title"].as_str().unwrap_or("document").chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-').collect::<String>());
    Ok(([(header::CONTENT_TYPE, "application/pdf".to_string()), (header::CONTENT_DISPOSITION, format!("inline; filename=\"{fname}\"")), (header::CACHE_CONTROL, "private, no-store".into())], bytes))
}
