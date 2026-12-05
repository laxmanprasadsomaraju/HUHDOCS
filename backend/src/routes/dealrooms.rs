//! Digital sales rooms. Note: download restrictions and watermarks deter casual copying;
//! no browser-based control can prevent screenshots, photos or copying of rendered content.
use super::*;
use crate::{auth::{client_ip, Auth}, render, security::*};
use axum::{extract::{Path, Query, State}, http::{HeaderMap, StatusCode}, routing::{get, post, put}};
use std::collections::HashMap;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/deal-rooms", get(list).post(create))
        .route("/deal-rooms/{id}", get(get_one).put(update))
        .route("/deal-rooms/{id}/documents", post(add_document))
        .route("/deal-rooms/{id}/stakeholders", post(add_stakeholder))
        .route("/deal-rooms/{id}/milestones", post(add_milestone))
        .route("/deal-room-milestones/{id}", put(toggle_milestone))
        .route("/deal-rooms/{id}/comments", post(internal_comment))
        .route("/public/rooms/{slug}", get(public_meta))
        .route("/public/rooms/{slug}/unlock", post(unlock))
        .route("/public/rooms/{slug}/content", get(content))
        .route("/public/rooms/{slug}/comments", post(public_comment))
        .route("/public/rooms/{slug}/milestones/{mid}", post(public_milestone))
}

async fn list(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT r.id, r.name, r.slug, r.status, r.expires_at, r.created_at, c.name AS company_name,
        (SELECT count(*) FROM deal_room_documents x WHERE x.deal_room_id=r.id) AS documents, (SELECT count(*) FROM deal_room_stakeholders x WHERE x.deal_room_id=r.id) AS stakeholders,
        (SELECT count(*) FROM deal_room_views x WHERE x.deal_room_id=r.id) AS views, (SELECT max(occurred_at) FROM deal_room_views x WHERE x.deal_room_id=r.id) AS last_viewed
        FROM deal_rooms r LEFT JOIN companies c ON c.id=r.company_id WHERE r.org_id=$1 ORDER BY r.created_at DESC")).bind(a.org_id).fetch_one(&st.pool).await?))
}

async fn create(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    check_feature(&st.pool, a.org_id, "deal_rooms").await?;
    let slug = random_token(14).to_lowercase();
    let pw = s(&b, "password").filter(|p| !p.is_empty()).map(|p| hash_password(&p)).transpose()?;
    let expires: Option<chrono::DateTime<chrono::Utc>> = s(&b, "expires_at").map(|e| e.parse()).transpose().map_err(|_| AppError::BadRequest("expires_at must be RFC 3339".into()))?;
    let id: Uuid = sqlx::query_scalar("INSERT INTO deal_rooms (org_id, name, company_id, welcome_message, video_url, slug, password_hash, expires_at, allow_download, watermark) VALUES ($1,$2,(SELECT id FROM companies WHERE id=$3 AND org_id=$1),$4,$5,$6,$7,$8,$9,$10) RETURNING id")
        .bind(a.org_id).bind(req_s(&b, "name")?).bind(s(&b, "company_id").map(|c| parse_uuid(&c)).transpose()?).bind(s(&b, "welcome_message").unwrap_or_default())
        .bind(s(&b, "video_url").filter(|v| v.starts_with("https://"))).bind(&slug).bind(pw).bind(expires)
        .bind(b.get("allow_download").and_then(|x| x.as_bool()).unwrap_or(false)).bind(b.get("watermark").and_then(|x| x.as_bool()).unwrap_or(true)).fetch_one(&st.pool).await?;
    for (i, t) in ["Review proposal", "Security & legal review", "Sign agreement", "Kick-off"].iter().enumerate() {
        sqlx::query("INSERT INTO deal_room_milestones (org_id, deal_room_id, title, owner_side, position) VALUES ($1,$2,$3,$4,$5)").bind(a.org_id).bind(id).bind(t).bind(if i == 3 { "seller" } else { "buyer" }).bind(i as i32).execute(&st.pool).await?;
    }
    Ok((StatusCode::CREATED, Json(json!({"id": id, "slug": slug, "url": format!("{}/room/{slug}", st.cfg.public_app_url)}))))
}

async fn get_one(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let v: Option<Value> = sqlx::query_scalar(&one_sql("SELECT r.id, r.name, r.slug, r.status, r.welcome_message, r.video_url, r.expires_at, r.allow_download, r.watermark, r.password_hash IS NOT NULL AS password_protected, r.company_id, c.name AS company_name,
        (SELECT coalesce(json_agg(x),'[]') FROM (SELECT d.id, d.title, d.status, d.kind FROM deal_room_documents rd JOIN documents d ON d.id=rd.document_id WHERE rd.deal_room_id=r.id) x) AS documents,
        (SELECT coalesce(json_agg(x),'[]') FROM (SELECT id, name, email, side, created_at FROM deal_room_stakeholders WHERE deal_room_id=r.id) x) AS stakeholders,
        (SELECT coalesce(json_agg(x ORDER BY x.position),'[]') FROM deal_room_milestones x WHERE x.deal_room_id=r.id) AS milestones,
        (SELECT coalesce(json_agg(x ORDER BY x.created_at),'[]') FROM deal_room_comments x WHERE x.deal_room_id=r.id) AS comments,
        (SELECT coalesce(json_agg(x),'[]') FROM (SELECT viewer, count(*) AS views, max(occurred_at) AS last_seen, count(DISTINCT document_id) AS documents_opened FROM deal_room_views WHERE deal_room_id=r.id GROUP BY viewer ORDER BY max(occurred_at) DESC) x) AS analytics
        FROM deal_rooms r LEFT JOIN companies c ON c.id=r.company_id WHERE r.id=$1 AND r.org_id=$2")).bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let mut v = v.ok_or(AppError::NotFound)?;
    v["url"] = json!(format!("{}/room/{}", st.cfg.public_app_url, v["slug"].as_str().unwrap_or("")));
    v["notice"] = json!("Download restrictions and watermarks discourage copying but cannot prevent screenshots or other capture of content shown in a browser.");
    Ok(Json(v))
}

async fn update(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let pw = match b.get("password") { Some(Value::String(p)) if !p.is_empty() => Some(Some(hash_password(p)?)), Some(Value::String(_)) | Some(Value::Null) => Some(None), _ => None };
    let n = sqlx::query("UPDATE deal_rooms SET name=coalesce($3,name), welcome_message=coalesce($4,welcome_message), status=coalesce($5,status), allow_download=coalesce($6,allow_download), watermark=coalesce($7,watermark),
        password_hash=CASE WHEN $8 THEN $9 ELSE password_hash END WHERE id=$1 AND org_id=$2")
        .bind(id).bind(a.org_id).bind(s(&b, "name")).bind(s(&b, "welcome_message")).bind(s(&b, "status")).bind(b.get("allow_download").and_then(|x| x.as_bool())).bind(b.get("watermark").and_then(|x| x.as_bool()))
        .bind(pw.is_some()).bind(pw.flatten()).execute(&st.pool).await.map_err(|_| AppError::BadRequest("invalid status".into()))?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    Ok(Json(json!({"ok": true})))
}

async fn room_owned(st: &AppState, org: Uuid, id: Uuid) -> AppResult<()> {
    let ok: Option<Uuid> = sqlx::query_scalar("SELECT id FROM deal_rooms WHERE id=$1 AND org_id=$2").bind(id).bind(org).fetch_optional(&st.pool).await?;
    ok.map(|_| ()).ok_or(AppError::NotFound)
}

async fn add_document(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    room_owned(&st, a.org_id, id).await?;
    let doc = parse_uuid(&req_s(&b, "document_id")?)?;
    super::documents::load_doc(&st, a.org_id, doc).await?;
    sqlx::query("INSERT INTO deal_room_documents (deal_room_id, document_id, org_id) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING").bind(id).bind(doc).bind(a.org_id).execute(&st.pool).await?;
    Ok(Json(json!({"ok": true})))
}

async fn add_stakeholder(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    room_owned(&st, a.org_id, id).await?;
    let email = req_s(&b, "email")?.to_lowercase();
    if !valid_email(&email) { return Err(AppError::BadRequest("invalid email".into())); }
    let token = random_token(40);
    let sid: Uuid = sqlx::query_scalar("INSERT INTO deal_room_stakeholders (org_id, deal_room_id, name, email, side, access_token_hash) VALUES ($1,$2,$3,$4,$5,$6) RETURNING id")
        .bind(a.org_id).bind(id).bind(req_s(&b, "name")?).bind(&email).bind(s(&b, "side").unwrap_or_else(|| "buyer".into())).bind(sha256_hex(token.as_bytes())).fetch_one(&st.pool).await?;
    let (slug, name): (String, String) = sqlx::query_as("SELECT slug, name FROM deal_rooms WHERE id=$1").bind(id).fetch_one(&st.pool).await?;
    let link = format!("{}/room/{slug}?k={token}", st.cfg.public_app_url);
    super::email(&st.pool, Some(a.org_id), &email, &format!("You're invited to the “{name}” deal room"), &format!("{} invited you to review the proposal and next steps: {link}", a.name)).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": sid, "invite_url": link}))))
}

async fn add_milestone(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    room_owned(&st, a.org_id, id).await?;
    let due = s(&b, "due_date").map(|d| chrono::NaiveDate::parse_from_str(&d, "%Y-%m-%d")).transpose().map_err(|_| AppError::BadRequest("due_date must be YYYY-MM-DD".into()))?;
    let mid: Uuid = sqlx::query_scalar("INSERT INTO deal_room_milestones (org_id, deal_room_id, title, owner_side, due_date, position) VALUES ($1,$2,$3,$4,$5,(SELECT coalesce(max(position),0)+1 FROM deal_room_milestones WHERE deal_room_id=$2)) RETURNING id")
        .bind(a.org_id).bind(id).bind(req_s(&b, "title")?).bind(s(&b, "owner_side").unwrap_or_else(|| "buyer".into())).bind(due).fetch_one(&st.pool).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": mid}))))
}

async fn toggle_milestone(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let done: Option<bool> = sqlx::query_scalar("UPDATE deal_room_milestones SET done=NOT done WHERE id=$1 AND org_id=$2 RETURNING done").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    Ok(Json(json!({"done": done.ok_or(AppError::NotFound)?})))
}

async fn internal_comment(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    room_owned(&st, a.org_id, id).await?;
    sqlx::query("INSERT INTO deal_room_comments (org_id, deal_room_id, author, body) VALUES ($1,$2,$3,$4)").bind(a.org_id).bind(id).bind(format!("{} (seller)", a.name)).bind(req_s(&b, "body")?).execute(&st.pool).await?;
    Ok(Json(json!({"ok": true})))
}

// ───── public portal ─────
struct Room { id: Uuid, org: Uuid, name: String, password_hash: Option<String>, status: String }

async fn room_by_slug(st: &AppState, slug: &str) -> AppResult<Room> {
    let r: Option<(Uuid, Uuid, String, Option<String>, String, Option<chrono::DateTime<chrono::Utc>>)> = sqlx::query_as("SELECT id, org_id, name, password_hash, status, expires_at FROM deal_rooms WHERE slug=$1").bind(slug).fetch_optional(&st.pool).await?;
    let (id, org, name, password_hash, status, exp) = r.ok_or(AppError::NotFound)?;
    if exp.map(|e| e < chrono::Utc::now()).unwrap_or(false) { return Err(AppError::Conflict("this deal room has expired".into())); }
    Ok(Room { id, org, name, password_hash, status })
}

fn viewer_token(key: &str, room: Uuid, viewer: &str) -> String {
    let exp = chrono::Utc::now().timestamp() + 8 * 3600;
    let payload = format!("{room}|{viewer}|{exp}");
    use base64::Engine;
    format!("{}.{}", base64::engine::general_purpose::URL_SAFE_NO_PAD.encode(&payload), hmac_sha256_hex(key.as_bytes(), payload.as_bytes()))
}
fn check_viewer(key: &str, room: Uuid, tok: &str) -> Option<String> {
    use base64::Engine;
    let (p, sig) = tok.split_once('.')?;
    let payload = String::from_utf8(base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(p).ok()?).ok()?;
    if !verify_hmac(key.as_bytes(), payload.as_bytes(), sig) { return None; }
    let parts: Vec<&str> = payload.split('|').collect();
    if parts.len() != 3 || parts[0] != room.to_string() || parts[2].parse::<i64>().ok()? < chrono::Utc::now().timestamp() { return None; }
    Some(parts[1].to_string())
}

async fn public_meta(State(st): State<AppState>, headers: HeaderMap, Path(slug): Path<String>) -> AppResult<Json<Value>> {
    if !st.public_limiter.check(&format!("room:{}", client_ip(&headers))) { return Err(AppError::RateLimited); }
    let r = room_by_slug(&st, &slug).await?;
    let (org_name, brand): (String, String) = sqlx::query_as("SELECT name, brand_color FROM organizations WHERE id=$1").bind(r.org).fetch_one(&st.pool).await?;
    Ok(Json(json!({"name": r.name, "organization": org_name, "brand_color": brand, "password_required": r.password_hash.is_some(), "status": r.status})))
}

async fn unlock(State(st): State<AppState>, headers: HeaderMap, Path(slug): Path<String>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    let r = room_by_slug(&st, &slug).await?;
    if !st.login_limiter.check(&format!("unlock:{}:{}", r.id, client_ip(&headers))) { return Err(AppError::RateLimited); }
    // Stakeholder invite key, or name/email (+ password when protected)
    let viewer = if let Some(k) = s(&b, "key") {
        let e: Option<String> = sqlx::query_scalar("SELECT email FROM deal_room_stakeholders WHERE deal_room_id=$1 AND access_token_hash=$2").bind(r.id).bind(sha256_hex(k.as_bytes())).fetch_optional(&st.pool).await?;
        e.ok_or(AppError::Unauthorized)?
    } else {
        let email = req_s(&b, "email")?.to_lowercase();
        if !valid_email(&email) { return Err(AppError::BadRequest("invalid email".into())); }
        if let Some(h) = &r.password_hash { if !verify_password(&s(&b, "password").unwrap_or_default(), h) { return Err(AppError::Unauthorized); } }
        email
    };
    Ok(Json(json!({"token": viewer_token(&st.cfg.credentials_key, r.id, &viewer), "viewer": viewer})))
}

async fn content(State(st): State<AppState>, Path(slug): Path<String>, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    let r = room_by_slug(&st, &slug).await?;
    let viewer = check_viewer(&st.cfg.credentials_key, r.id, q.get("token").map(|s| s.as_str()).unwrap_or("")).ok_or(AppError::Unauthorized)?;
    let room: Value = sqlx::query_scalar(&one_sql("SELECT r.name, r.welcome_message, r.video_url, r.allow_download, r.watermark, r.status, o.name AS organization, o.brand_color,
        (SELECT coalesce(json_agg(x ORDER BY x.position),'[]') FROM (SELECT id, title, owner_side, due_date, done, position FROM deal_room_milestones WHERE deal_room_id=r.id) x) AS milestones,
        (SELECT coalesce(json_agg(x ORDER BY x.created_at),'[]') FROM (SELECT author, body, created_at FROM deal_room_comments WHERE deal_room_id=r.id) x) AS comments
        FROM deal_rooms r JOIN organizations o ON o.id=r.org_id WHERE r.id=$1")).bind(r.id).fetch_one(&st.pool).await?;
    let docs: Vec<(Uuid, String, String, Value, Value, Value, Option<i32>)> = sqlx::query_as("SELECT d.id, d.title, d.status, d.content, d.variables, d.page_settings, d.frozen_revision FROM deal_room_documents rd JOIN documents d ON d.id=rd.document_id WHERE rd.deal_room_id=$1 AND d.deleted_at IS NULL").bind(r.id).fetch_all(&st.pool).await?;
    let wm = if room["watermark"].as_bool().unwrap_or(true) { Some(format!("{viewer} · {}", chrono::Utc::now().format("%Y-%m-%d"))) } else { None };
    let mut out = vec![];
    for (id, title, status, mut content, mut vars, page, frozen) in docs {
        if let Some(rev) = frozen { if let Some((c, v)) = sqlx::query_as::<_, (Value, Value)>("SELECT content, variables FROM document_versions WHERE document_id=$1 AND revision=$2").bind(id).bind(rev).fetch_optional(&st.pool).await? { content = c; vars = v; } }
        let html = render::to_html(&title, &content, vars.as_object().unwrap_or(&Map::new()), &page, room["brand_color"].as_str().unwrap_or("#000"), wm.as_deref());
        // A signing link is issued only to the matching recipient, while it is their turn.
        let mut sign_url = None;
        let rec: Option<Uuid> = sqlx::query_scalar("SELECT id FROM recipients WHERE document_id=$1 AND email=$2 AND role='signer' AND status IN ('pending','sent','viewed')").bind(id).bind(&viewer).fetch_optional(&st.pool).await?;
        if let (Some(rid), true) = (rec, ["sent", "viewed", "partially_signed"].contains(&status.as_str())) {
            let token = random_token(48);
            sqlx::query("UPDATE recipients SET token_hash=$2, token_expires_at=now() + interval '2 hours', status=CASE WHEN status='pending' THEN 'sent' ELSE status END WHERE id=$1").bind(rid).bind(sha256_hex(token.as_bytes())).execute(&st.pool).await?;
            sign_url = Some(format!("/sign/{token}"));
        }
        sqlx::query("INSERT INTO deal_room_views (org_id, deal_room_id, viewer, document_id) VALUES ($1,$2,$3,$4)").bind(r.org).bind(r.id).bind(&viewer).bind(id).execute(&st.pool).await?;
        out.push(json!({"id": id, "title": title, "status": status, "html": html, "sign_url": sign_url}));
    }
    let mut room = room; room["documents"] = json!(out); room["viewer"] = json!(viewer);
    room["notice"] = json!("Watermarking and download restrictions discourage copying but cannot prevent screenshots.");
    Ok(Json(room))
}
use serde_json::Map;

async fn public_comment(State(st): State<AppState>, Path(slug): Path<String>, Query(q): Query<HashMap<String, String>>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    let r = room_by_slug(&st, &slug).await?;
    let viewer = check_viewer(&st.cfg.credentials_key, r.id, q.get("token").map(|s| s.as_str()).unwrap_or("")).ok_or(AppError::Unauthorized)?;
    let body = req_s(&b, "body")?;
    if body.len() > 4000 { return Err(AppError::BadRequest("comment too long".into())); }
    sqlx::query("INSERT INTO deal_room_comments (org_id, deal_room_id, author, body) VALUES ($1,$2,$3,$4)").bind(r.org).bind(r.id).bind(&viewer).bind(&body).execute(&st.pool).await?;
    let owner: Option<Uuid> = sqlx::query_scalar("SELECT user_id FROM memberships WHERE org_id=$1 AND role='owner' LIMIT 1").bind(r.org).fetch_optional(&st.pool).await?;
    notify(&st.pool, r.org, owner, &format!("New comment in {}", r.name), &format!("{viewer}: {}", body.chars().take(140).collect::<String>()), Some(&format!("/deal-rooms/{}", r.id))).await?;
    Ok(Json(json!({"ok": true})))
}

async fn public_milestone(State(st): State<AppState>, Path((slug, mid)): Path<(String, Uuid)>, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    let r = room_by_slug(&st, &slug).await?;
    check_viewer(&st.cfg.credentials_key, r.id, q.get("token").map(|s| s.as_str()).unwrap_or("")).ok_or(AppError::Unauthorized)?;
    let done: Option<bool> = sqlx::query_scalar("UPDATE deal_room_milestones SET done=NOT done WHERE id=$1 AND deal_room_id=$2 AND owner_side='buyer' RETURNING done").bind(mid).bind(r.id).fetch_optional(&st.pool).await?;
    Ok(Json(json!({"done": done.ok_or(AppError::Forbidden("only buyer-side milestones can be updated here".into()))?})))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn viewer_token_roundtrip() { let r = Uuid::new_v4(); let t = viewer_token("k", r, "a@b.co"); assert_eq!(check_viewer("k", r, &t).as_deref(), Some("a@b.co")); }
    #[test] fn viewer_token_wrong_room() { let t = viewer_token("k", Uuid::new_v4(), "a@b.co"); assert!(check_viewer("k", Uuid::new_v4(), &t).is_none()); }
    #[test] fn viewer_token_tampered() { let r = Uuid::new_v4(); let t = viewer_token("k", r, "a@b.co"); assert!(check_viewer("other", r, &t).is_none()); assert!(check_viewer("k", r, &format!("{}x", t)).is_none()); assert!(check_viewer("k", r, "garbage").is_none()); }
}
