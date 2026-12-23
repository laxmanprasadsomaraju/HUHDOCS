use super::*;
use crate::{audit, auth::Auth, lifecycle, pdf, render, security};
use axum::{body::Bytes, extract::{Multipart, Path, Query, State}, http::{header, StatusCode}, response::IntoResponse, routing::{get, post, put}};
use std::collections::HashMap;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/documents", get(list).post(create))
        .route("/documents/bulk", post(bulk))
        .route("/documents/upload", post(upload))
        .route("/documents/{id}", get(get_one).put(save).delete(trash))
        .route("/documents/{id}/duplicate", post(duplicate))
        .route("/documents/{id}/transition", post(transition))
        .route("/documents/{id}/restore", post(restore))
        .route("/documents/{id}/purge", post(purge))
        .route("/documents/{id}/archive", post(archive))
        .route("/documents/{id}/versions", get(versions))
        .route("/documents/{id}/versions/{rev}/restore", post(restore_version))
        .route("/documents/{id}/diff", get(diff))
        .route("/documents/{id}/compare", get(compare))
        .route("/documents/{id}/redline.pdf", get(redline_pdf))
        .route("/documents/{id}/negotiation", get(negotiation).post(log_negotiation))
        .route("/documents/{id}/activity", get(activity_timeline))
        .route("/documents/{id}/comments", get(comments).post(add_comment))
        .route("/documents/{id}/comments/{cid}/resolve", post(resolve_comment))
        .route("/documents/{id}/export.pdf", get(export_pdf))
        .route("/documents/{id}/export.html", get(export_html))
        .route("/documents/{id}/collab-auth", get(collab_auth))
        .route("/documents/{id}/request-approval", post(request_approval))
        .route("/documents/{id}/approval-decision", post(approval_decision))
        .route("/folders", get(folders).post(create_folder))
        .route("/templates", get(templates).post(create_template))
        .route("/templates/{id}", get(get_template).put(update_template))
        .route("/content-blocks", get(blocks).post(create_block))
        .route("/content-blocks/{id}", put(update_block))
        .route("/files/{id}", get(download_file))
        .route("/assets", post(upload_asset))
}

pub async fn insert_document(st: &AppState, a: &Auth, title: &str, kind: &str, content: Value, vars: Value, template: Option<Uuid>) -> AppResult<Uuid> {
    let mut tx = st.pool.begin().await?;
    let text = render::to_plain_text(&content, vars.as_object().unwrap_or(&Default::default()));
    let id: Uuid = sqlx::query_scalar("INSERT INTO documents (org_id, owner_id, title, kind, content, variables, template_id, search) VALUES ($1,$2,$3,$4,$5,$6,$7, to_tsvector('simple', $3 || ' ' || $8)) RETURNING id")
        .bind(a.org_id).bind(a.user_id).bind(title).bind(kind).bind(&content).bind(&vars).bind(template).bind(&text).fetch_one(&mut *tx).await?;
    sqlx::query("INSERT INTO document_versions (org_id, document_id, revision, content, variables, content_hash, author_id) VALUES ($1,$2,1,$3,$4,$5,$6)")
        .bind(a.org_id).bind(id).bind(&content).bind(&vars).bind(content_hash(&content, &vars)).bind(a.user_id).execute(&mut *tx).await?;
    audit::record(&mut tx, a.org_id, Some(id), &a.actor(), "document.created", json!({"title": title, "kind": kind, "template": template}), audit::Ctx { ip: None, ua: None }).await?;
    tx.commit().await?;
    activity(&st.pool, a.org_id, Some(id), None, "created").await?;
    meter(&st.pool, a.org_id, "documents_created", 1, "0.0020").await?;
    crate::worker::emit(&st.pool, a.org_id, "document.created", json!({"document_id": id, "title": title})).await?;
    Ok(id)
}

pub fn content_hash(content: &Value, vars: &Value) -> String {
    security::sha256_hex(format!("{}|{}", audit::canonical_json(content), audit::canonical_json(vars)).as_bytes())
}

pub async fn load_doc(st: &AppState, org: Uuid, id: Uuid) -> AppResult<Value> {
    let v: Option<Value> = sqlx::query_scalar(&one_sql("SELECT d.*, u.name AS owner_name, f.name AS folder_name FROM documents d LEFT JOIN users u ON u.id=d.owner_id LEFT JOIN folders f ON f.id=d.folder_id WHERE d.id=$1 AND d.org_id=$2")).bind(id).bind(org).fetch_optional(&st.pool).await?;
    v.ok_or(AppError::NotFound)
}

async fn list(State(st): State<AppState>, a: Auth, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let view = q.get("view").map(|s| s.as_str()).unwrap_or("active");
    let view_sql = match view { "trash" => "d.deleted_at IS NOT NULL", "archived" => "d.deleted_at IS NULL AND d.archived_at IS NOT NULL", "all" => "d.deleted_at IS NULL", _ => "d.deleted_at IS NULL AND d.archived_at IS NULL" };
    let sort = match q.get("sort").map(|s| s.as_str()) { Some("title") => "d.title ASC", Some("created") => "d.created_at DESC", Some("status") => "d.status ASC, d.updated_at DESC", _ => "d.updated_at DESC" };
    let limit: i64 = q.get("limit").and_then(|l| l.parse().ok()).unwrap_or(50).clamp(1, 200);
    let offset: i64 = q.get("offset").and_then(|l| l.parse().ok()).unwrap_or(0).max(0);
    let filters = format!("d.org_id=$1 AND {view_sql} AND ($2::text IS NULL OR d.status=$2) AND ($3::text IS NULL OR d.title ILIKE $3 OR d.search @@ plainto_tsquery('simple', $7)) AND ($4::text IS NULL OR $4 = ANY(d.tags)) AND ($5::uuid IS NULL OR d.folder_id=$5) AND ($6::text IS NULL OR d.kind=$6) AND ($8::uuid IS NULL OR d.owner_id=$8) AND ($9::uuid IS NULL OR d.workspace_id=$9)");
    let status = q.get("status").cloned().filter(|s| !s.is_empty());
    let term = q.get("q").cloned().filter(|s| !s.is_empty());
    let like = term.as_ref().map(|t| format!("%{t}%"));
    let tag = q.get("tag").cloned().filter(|s| !s.is_empty());
    let folder = q.get("folder_id").and_then(|f| Uuid::parse_str(f).ok());
    let kind = q.get("kind").cloned().filter(|s| !s.is_empty());
    let owner = q.get("owner").and_then(|o| if o == "me" { Some(a.user_id) } else { Uuid::parse_str(o).ok() });
    let ws = q.get("workspace_id").and_then(|w| Uuid::parse_str(w).ok());
    let sql = list_sql(&format!("SELECT d.id, d.title, d.kind, d.status, d.tags, d.updated_at, d.created_at, d.expires_at, d.folder_id, d.workspace_id, u.name AS owner_name,
        (SELECT count(*) FROM recipients r WHERE r.document_id=d.id AND r.role='signer') AS signers,
        (SELECT count(*) FROM recipients r WHERE r.document_id=d.id AND r.status='signed') AS signed
        FROM documents d LEFT JOIN users u ON u.id=d.owner_id WHERE {filters} ORDER BY {sort} LIMIT {limit} OFFSET {offset}"));
    let items: Value = sqlx::query_scalar(&sql).bind(a.org_id).bind(&status).bind(&like).bind(&tag).bind(folder).bind(&kind).bind(term.clone().unwrap_or_default()).bind(owner).bind(ws).fetch_one(&st.pool).await?;
    let total: i64 = sqlx::query_scalar(&format!("SELECT count(*) FROM documents d WHERE {filters}")).bind(a.org_id).bind(&status).bind(&like).bind(&tag).bind(folder).bind(&kind).bind(term.unwrap_or_default()).bind(owner).bind(ws).fetch_one(&st.pool).await?;
    let counts: Value = sqlx::query_scalar("SELECT coalesce(json_object_agg(status, n), '{}'::json) FROM (SELECT status, count(*) n FROM documents WHERE org_id=$1 AND deleted_at IS NULL AND archived_at IS NULL GROUP BY status) x").bind(a.org_id).fetch_one(&st.pool).await?;
    Ok(Json(json!({"items": items, "total": total, "status_counts": counts})))
}

async fn create(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    check_document_limit(&st.pool, a.org_id).await?;
    let (title, kind, content, mut vars, tpl) = if let Some(t) = s(&b, "template_id") {
        let tid = parse_uuid(&t)?;
        let tv: Option<Value> = sqlx::query_scalar(&one_sql("SELECT * FROM templates WHERE id=$1 AND (org_id=$2 OR org_id IS NULL)")).bind(tid).bind(a.org_id).fetch_optional(&st.pool).await?;
        let tv = tv.ok_or(AppError::NotFound)?;
        (s(&b, "title").unwrap_or_else(|| tv["name"].as_str().unwrap_or("Untitled").to_string()), tv["category"].as_str().map(|c| if c.contains("Proposal") { "proposal" } else if c.contains("Quote") { "quote" } else if ["NDA","Agreement","Contract"].iter().any(|k| c.contains(k)) { "contract" } else { "document" }).unwrap_or("document").to_string(), tv["content"].clone(), json!({}), Some(tid))
    } else {
        (s(&b, "title").unwrap_or_else(|| "Untitled document".into()), s(&b, "kind").unwrap_or_else(|| "document".into()), b.get("content").cloned().unwrap_or(json!({"type":"doc","content":[{"type":"heading","attrs":{"level":1},"content":[{"type":"text","text":"Untitled document"}]},{"type":"paragraph"}]})), json!({}), None)
    };
    if let Some(v) = b.get("variables").and_then(|v| v.as_object()) { for (k, x) in v { vars[k] = x.clone(); } }
    // Auto-fill merge fields from a contact / company
    if let Some(cid) = s(&b, "contact_id") {
        let c: Option<Value> = sqlx::query_scalar(&one_sql("SELECT c.first_name, c.last_name, c.email, co.name AS company FROM contacts c LEFT JOIN companies co ON co.id=c.company_id WHERE c.id=$1 AND c.org_id=$2")).bind(parse_uuid(&cid)?).bind(a.org_id).fetch_optional(&st.pool).await?;
        let c = c.ok_or(AppError::BadRequest("contact not found".into()))?;
        vars["client.first_name"] = c["first_name"].clone(); vars["client.last_name"] = c["last_name"].clone(); vars["client.email"] = c["email"].clone(); vars["client.company"] = c["company"].clone();
        vars["client.name"] = json!(format!("{} {}", c["first_name"].as_str().unwrap_or(""), c["last_name"].as_str().unwrap_or("")).trim().to_string());
    }
    let org_name: String = sqlx::query_scalar("SELECT name FROM organizations WHERE id=$1").bind(a.org_id).fetch_one(&st.pool).await?;
    if vars.get("sender.company").is_none() { vars["sender.company"] = json!(org_name); }
    if vars.get("sender.name").is_none() { vars["sender.name"] = json!(a.name); }
    if vars.get("date").is_none() { vars["date"] = json!(chrono::Utc::now().format("%-d %B %Y").to_string()); }
    let id = insert_document(&st, &a, &title, &kind, content, vars, tpl).await?;
    if let Some(t) = tpl { super::signing_ext::inherit_template_settings(&st, a.org_id, id, t).await?; }
    if let Some(w) = s(&b, "workspace_id") { sqlx::query("UPDATE documents SET workspace_id=(SELECT id FROM workspaces WHERE id=$3 AND org_id=$2) WHERE id=$1").bind(id).bind(a.org_id).bind(parse_uuid(&w)?).execute(&st.pool).await?; }
    if let Some(f) = s(&b, "folder_id") { sqlx::query("UPDATE documents SET folder_id=(SELECT id FROM folders WHERE id=$3 AND org_id=$2) WHERE id=$1").bind(id).bind(a.org_id).bind(parse_uuid(&f)?).execute(&st.pool).await?; }
    Ok((StatusCode::CREATED, Json(json!({"id": id}))))
}

async fn get_one(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let mut d = load_doc(&st, a.org_id, id).await?;
    let recips: Value = sqlx::query_scalar(&list_sql("SELECT id, name, email, role, signing_order, status, auth_method, viewed_at, signed_at, declined_at, decline_reason, deadline, reminder_count FROM recipients WHERE document_id=$1 AND org_id=$2 ORDER BY signing_order, created_at")).bind(id).bind(a.org_id).fetch_one(&st.pool).await?;
    let fields: Value = sqlx::query_scalar(&list_sql("SELECT id, recipient_id, kind, label, required, options, value IS NOT NULL AS filled FROM signature_fields WHERE document_id=$1 AND org_id=$2")).bind(id).bind(a.org_id).fetch_one(&st.pool).await?;
    d["recipients"] = recips; d["fields"] = fields;
    d["editable"] = json!(lifecycle::editable(d["status"].as_str().unwrap_or("")) && a.can("write"));
    d["detected_variables"] = json!(render::extract_variables(&d["content"]));
    Ok(Json(d))
}

/// Autosave / save. Optimistic concurrency via `base_revision` prevents lost updates when
/// two editors save without real-time sync. Only drafts can be edited.
async fn save(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let mut tx = st.pool.begin().await?;
    let row: Option<(String, i32, Value, Value)> = sqlx::query_as("SELECT status, revision, content, variables FROM documents WHERE id=$1 AND org_id=$2 AND deleted_at IS NULL FOR UPDATE").bind(id).bind(a.org_id).fetch_optional(&mut *tx).await?;
    let (status, rev, old_content, old_vars) = row.ok_or(AppError::NotFound)?;
    let touches_content = b.get("content").is_some() || b.get("variables").is_some() || b.get("page_settings").is_some();
    if touches_content && !lifecycle::editable(&status) { return Err(AppError::Conflict(format!("document is {status} and locked for editing"))); }
    if let Some(base) = b.get("base_revision").and_then(|x| x.as_i64()) { if base as i32 != rev && b.get("content").is_some() { return Err(AppError::Conflict(format!("document changed (server revision {rev}); reload to merge"))); } }
    let content = b.get("content").cloned().unwrap_or(old_content);
    let vars = b.get("variables").cloned().unwrap_or(old_vars);
    if serde_json::to_vec(&content).map(|v| v.len()).unwrap_or(0) > 5_000_000 { return Err(AppError::BadRequest("document too large".into())); }
    let new_rev = if touches_content { rev + 1 } else { rev };
    let tags: Option<Vec<String>> = b.get("tags").and_then(|t| t.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().map(|s| s.trim().to_lowercase())).filter(|s| !s.is_empty()).collect());
    let folder = match b.get("folder_id") { Some(Value::String(f)) => { let f = parse_uuid(f)?; let ok: Option<Uuid> = sqlx::query_scalar("SELECT id FROM folders WHERE id=$1 AND org_id=$2").bind(f).bind(a.org_id).fetch_optional(&mut *tx).await?; Some(ok.ok_or(AppError::BadRequest("folder not found".into()))?) } _ => None };
    let expires: Option<chrono::DateTime<chrono::Utc>> = s(&b, "expires_at").map(|e| e.parse()).transpose().map_err(|_| AppError::BadRequest("expires_at must be RFC 3339".into()))?;
    let text = render::to_plain_text(&content, vars.as_object().unwrap_or(&Default::default()));
    sqlx::query("UPDATE documents SET content=$3, variables=$4, revision=$5, title=coalesce($6,title), tags=coalesce($7,tags), folder_id=coalesce($8,folder_id), page_settings=coalesce($9,page_settings),
        signing_mode=coalesce($10,signing_mode), signature_level=coalesce($11,signature_level), expires_at=coalesce($12,expires_at), search=to_tsvector('simple', coalesce($6,title) || ' ' || $13), updated_at=now(),
        ydoc=CASE WHEN $14 THEN NULL ELSE ydoc END WHERE id=$1 AND org_id=$2")
        .bind(id).bind(a.org_id).bind(&content).bind(&vars).bind(new_rev).bind(s(&b, "title")).bind(tags).bind(folder).bind(b.get("page_settings").cloned())
        .bind(s(&b, "signing_mode")).bind(s(&b, "signature_level")).bind(expires).bind(&text).bind(b.get("content").is_some()).execute(&mut *tx).await
        .map_err(|e| match e { sqlx::Error::Database(d) if d.is_check_violation() => AppError::BadRequest("invalid signing_mode or signature_level".into()), o => o.into() })?;
    if touches_content && b.get("checkpoint").and_then(|c| c.as_bool()).unwrap_or(true) {
        sqlx::query("INSERT INTO document_versions (org_id, document_id, revision, content, variables, content_hash, author_id) VALUES ($1,$2,$3,$4,$5,$6,$7)")
            .bind(a.org_id).bind(id).bind(new_rev).bind(&content).bind(&vars).bind(content_hash(&content, &vars)).bind(a.user_id).execute(&mut *tx).await?;
    }
    tx.commit().await?;
    Ok(Json(json!({"revision": new_rev, "saved_at": chrono::Utc::now()})))
}

async fn duplicate(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    check_document_limit(&st.pool, a.org_id).await?;
    let d = load_doc(&st, a.org_id, id).await?;
    let nid = insert_document(&st, &a, &format!("{} (copy)", d["title"].as_str().unwrap_or("")), d["kind"].as_str().unwrap_or("document"), d["content"].clone(), d["variables"].clone(), None).await?;
    sqlx::query("UPDATE documents SET tags=$3, folder_id=$4, page_settings=$5 WHERE id=$1 AND org_id=$2").bind(nid).bind(a.org_id).bind(d["tags"].as_array().map(|a| a.iter().filter_map(|x| x.as_str().map(String::from)).collect::<Vec<_>>()).unwrap_or_default())
        .bind(d["folder_id"].as_str().and_then(|f| Uuid::parse_str(f).ok())).bind(&d["page_settings"]).execute(&st.pool).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": nid}))))
}

pub async fn set_status(st: &AppState, org: Uuid, id: Uuid, to: &str, actor: &str, details: Value) -> AppResult<String> {
    let mut tx = st.pool.begin().await?;
    let from: Option<String> = sqlx::query_scalar("SELECT status FROM documents WHERE id=$1 AND org_id=$2 FOR UPDATE").bind(id).bind(org).fetch_optional(&mut *tx).await?;
    let from = from.ok_or(AppError::NotFound)?;
    if !lifecycle::allowed(&from, to) { return Err(AppError::Conflict(format!("transition {from} → {to} is not allowed"))); }
    sqlx::query("UPDATE documents SET status=$3, updated_at=now(), completed_at=CASE WHEN $3='completed' THEN now() ELSE completed_at END, frozen_revision=CASE WHEN $3='draft' THEN NULL ELSE frozen_revision END, frozen_hash=CASE WHEN $3='draft' THEN NULL ELSE frozen_hash END WHERE id=$1 AND org_id=$2")
        .bind(id).bind(org).bind(to).execute(&mut *tx).await?;
    let mut d = details; d["from"] = json!(from); d["to"] = json!(to);
    audit::record(&mut tx, org, Some(id), actor, "document.status_changed", d, audit::Ctx { ip: None, ua: None }).await?;
    tx.commit().await?;
    Ok(from)
}

async fn transition(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    let to = req_s(&b, "to")?;
    // Signing-related states are driven only by the signing service.
    if ["sent", "viewed", "partially_signed", "completed", "declined", "approved"].contains(&to.as_str()) {
        return Err(AppError::BadRequest(format!("'{to}' is set by the signing/approval workflow, not directly")));
    }
    a.require(if to == "voided" { "send" } else { "write" })?;
    let from = set_status(&st, a.org_id, id, &to, &a.actor(), json!({"reason": s(&b, "reason")})).await?;
    if to == "voided" { sqlx::query("UPDATE recipients SET token_hash=NULL WHERE document_id=$1 AND org_id=$2").bind(id).bind(a.org_id).execute(&st.pool).await?; }
    Ok(Json(json!({"from": from, "to": to})))
}

async fn request_approval(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("write")?;
    set_status(&st, a.org_id, id, "awaiting_approval", &a.actor(), json!({})).await?;
    sqlx::query("INSERT INTO approvals (org_id, subject_type, subject_id, requested_by) VALUES ($1,'document',$2,$3)").bind(a.org_id).bind(id).bind(a.user_id).execute(&st.pool).await?;
    crate::worker::emit(&st.pool, a.org_id, "approval.requested", json!({"document_id": id})).await?;
    Ok(Json(json!({"status": "awaiting_approval"})))
}

async fn approval_decision(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("approve")?;
    let decision = req_s(&b, "decision")?;
    let to = match decision.as_str() { "approved" => "approved", "rejected" => "draft", _ => return Err(AppError::BadRequest("decision must be approved or rejected".into())) };
    let owner: Option<Uuid> = sqlx::query_scalar("SELECT owner_id FROM documents WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?.flatten();
    if owner == Some(a.user_id) && a.role != "owner" { return Err(AppError::Forbidden("segregation of duties: you cannot approve your own document".into())); }
    set_status(&st, a.org_id, id, to, &a.actor(), json!({"decision": decision, "comment": s(&b, "comment")})).await?;
    sqlx::query("UPDATE approvals SET status=$3, decided_by=$4, decided_at=now() WHERE subject_id=$1 AND org_id=$2 AND status='pending'").bind(id).bind(a.org_id).bind(&decision).bind(a.user_id).execute(&st.pool).await?;
    Ok(Json(json!({"status": to})))
}

async fn trash(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let n = sqlx::query("UPDATE documents SET deleted_at=now() WHERE id=$1 AND org_id=$2 AND deleted_at IS NULL").bind(id).bind(a.org_id).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    audit::record_pool(&st.pool, a.org_id, Some(id), &a.actor(), "document.trashed", json!({})).await?;
    Ok(Json(json!({"ok": true})))
}
async fn restore(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let n = sqlx::query("UPDATE documents SET deleted_at=NULL, archived_at=NULL WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    audit::record_pool(&st.pool, a.org_id, Some(id), &a.actor(), "document.restored", json!({})).await?;
    Ok(Json(json!({"ok": true})))
}
async fn archive(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let n = sqlx::query("UPDATE documents SET archived_at=now() WHERE id=$1 AND org_id=$2 AND deleted_at IS NULL").bind(id).bind(a.org_id).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    Ok(Json(json!({"ok": true})))
}
/// Permanent deletion: only trashed, non-completed documents (completed/signed records
/// are retained per the organisation's retention policy).
async fn purge(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("settings")?;
    let n = sqlx::query("DELETE FROM documents WHERE id=$1 AND org_id=$2 AND deleted_at IS NOT NULL AND status NOT IN ('completed','partially_signed')").bind(id).bind(a.org_id).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::Conflict("only trashed, unsigned documents can be purged".into())); }
    audit::record_pool(&st.pool, a.org_id, Some(id), &a.actor(), "document.purged", json!({})).await?;
    Ok(Json(json!({"ok": true})))
}

async fn bulk(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let ids: Vec<Uuid> = b.get("ids").and_then(|i| i.as_array()).map(|a| a.iter().filter_map(|x| x.as_str().and_then(|s| Uuid::parse_str(s).ok())).collect()).unwrap_or_default();
    if ids.is_empty() || ids.len() > 500 { return Err(AppError::BadRequest("provide 1–500 ids".into())); }
    let action = req_s(&b, "action")?;
    let n = match action.as_str() {
        "trash" => sqlx::query("UPDATE documents SET deleted_at=now() WHERE org_id=$1 AND id=ANY($2) AND deleted_at IS NULL").bind(a.org_id).bind(&ids).execute(&st.pool).await?.rows_affected(),
        "restore" => sqlx::query("UPDATE documents SET deleted_at=NULL, archived_at=NULL WHERE org_id=$1 AND id=ANY($2)").bind(a.org_id).bind(&ids).execute(&st.pool).await?.rows_affected(),
        "archive" => sqlx::query("UPDATE documents SET archived_at=now() WHERE org_id=$1 AND id=ANY($2) AND deleted_at IS NULL").bind(a.org_id).bind(&ids).execute(&st.pool).await?.rows_affected(),
        "tag" => sqlx::query("UPDATE documents SET tags=array(SELECT DISTINCT unnest(tags || $3::text[])) WHERE org_id=$1 AND id=ANY($2)").bind(a.org_id).bind(&ids).bind(vec![req_s(&b, "tag")?.to_lowercase()]).execute(&st.pool).await?.rows_affected(),
        "move" => { let f = parse_uuid(&req_s(&b, "folder_id")?)?; let ok: Option<Uuid> = sqlx::query_scalar("SELECT id FROM folders WHERE id=$1 AND org_id=$2").bind(f).bind(a.org_id).fetch_optional(&st.pool).await?; if ok.is_none() { return Err(AppError::NotFound); }
            sqlx::query("UPDATE documents SET folder_id=$3 WHERE org_id=$1 AND id=ANY($2)").bind(a.org_id).bind(&ids).bind(f).execute(&st.pool).await?.rows_affected() }
        "workspace" => { let w = parse_uuid(&req_s(&b, "workspace_id")?)?; let ok: Option<Uuid> = sqlx::query_scalar("SELECT id FROM workspaces WHERE id=$1 AND org_id=$2").bind(w).bind(a.org_id).fetch_optional(&st.pool).await?; if ok.is_none() { return Err(AppError::NotFound); }
            sqlx::query("UPDATE documents SET workspace_id=$3 WHERE org_id=$1 AND id=ANY($2)").bind(a.org_id).bind(&ids).bind(w).execute(&st.pool).await?.rows_affected() }
        _ => return Err(AppError::BadRequest("unknown bulk action".into())),
    };
    audit::record_pool(&st.pool, a.org_id, None, &a.actor(), "document.bulk", json!({"action": action, "count": n})).await?;
    Ok(Json(json!({"affected": n})))
}

async fn versions(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    load_doc(&st, a.org_id, id).await?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT v.revision, v.content_hash, v.immutable, v.created_at, u.name AS author FROM document_versions v LEFT JOIN users u ON u.id=v.author_id WHERE v.document_id=$1 AND v.org_id=$2 ORDER BY v.revision DESC LIMIT 100")).bind(id).bind(a.org_id).fetch_one(&st.pool).await?))
}

async fn restore_version(State(st): State<AppState>, a: Auth, Path((id, rev)): Path<(Uuid, i32)>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let v: Option<(Value, Value)> = sqlx::query_as("SELECT content, variables FROM document_versions WHERE document_id=$1 AND org_id=$2 AND revision=$3").bind(id).bind(a.org_id).bind(rev).fetch_optional(&st.pool).await?;
    let (content, vars) = v.ok_or(AppError::NotFound)?;
    save(State(st), a, Path(id), Json(json!({"content": content, "variables": vars}))).await
}

pub fn line_diff(a: &str, b: &str) -> Vec<Value> {
    let x: Vec<&str> = a.lines().collect(); let y: Vec<&str> = b.lines().collect();
    let (n, m) = (x.len(), y.len());
    let mut dp = vec![vec![0u32; m + 1]; n + 1];
    for i in (0..n).rev() { for j in (0..m).rev() { dp[i][j] = if x[i] == y[j] { dp[i + 1][j + 1] + 1 } else { dp[i + 1][j].max(dp[i][j + 1]) }; } }
    let (mut i, mut j) = (0, 0); let mut out = vec![];
    while i < n && j < m {
        if x[i] == y[j] { out.push(json!({"op":"same","text":x[i]})); i += 1; j += 1; }
        else if dp[i + 1][j] >= dp[i][j + 1] { out.push(json!({"op":"removed","text":x[i]})); i += 1; }
        else { out.push(json!({"op":"added","text":y[j]})); j += 1; }
    }
    while i < n { out.push(json!({"op":"removed","text":x[i]})); i += 1; }
    while j < m { out.push(json!({"op":"added","text":y[j]})); j += 1; }
    out
}

async fn diff(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let from: i32 = q.get("from").and_then(|x| x.parse().ok()).unwrap_or(1);
    let to: Option<i32> = q.get("to").and_then(|x| x.parse().ok());
    let get = |rev: Option<i32>| { let st = st.clone(); async move {
        let r: Option<(Value, Value)> = match rev { Some(r) => sqlx::query_as("SELECT content, variables FROM document_versions WHERE document_id=$1 AND org_id=$2 AND revision=$3").bind(id).bind(a.org_id).bind(r).fetch_optional(&st.pool).await?,
            None => sqlx::query_as("SELECT content, variables FROM documents WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).fetch_optional(&st.pool).await? };
        let (c, v) = r.ok_or(AppError::NotFound)?; Ok::<String, AppError>(render::to_plain_text(&c, v.as_object().unwrap_or(&Default::default()))) } };
    let (ta, tb) = (get(Some(from)).await?, get(to).await?);
    let d = line_diff(&ta, &tb);
    let added = d.iter().filter(|x| x["op"] == "added").count(); let removed = d.iter().filter(|x| x["op"] == "removed").count();
    Ok(Json(json!({"from": from, "to": to, "added": added, "removed": removed, "lines": d})))
}

async fn version_content(st: &AppState, org: Uuid, id: Uuid, rev: Option<i32>) -> AppResult<(Value, i32)> {
    let r: Option<(Value, i32)> = match rev {
        Some(r) => sqlx::query_as("SELECT content, revision FROM document_versions WHERE document_id=$1 AND org_id=$2 AND revision=$3").bind(id).bind(org).bind(r).fetch_optional(&st.pool).await?,
        None => sqlx::query_as("SELECT content, revision FROM documents WHERE id=$1 AND org_id=$2 AND deleted_at IS NULL").bind(id).bind(org).fetch_optional(&st.pool).await?,
    };
    r.ok_or(AppError::NotFound)
}

/// Visual comparison of two revisions (default: v1 → current) as a redlined document.
async fn compare(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let from = q.get("from").and_then(|x| x.parse().ok()).unwrap_or(1); let to = q.get("to").and_then(|x| x.parse().ok());
    let (old, fr) = version_content(&st, a.org_id, id, Some(from)).await?; let (new, tr) = version_content(&st, a.org_id, id, to).await?;
    let (doc, stats) = crate::redline::compare(&old, &new);
    Ok(Json(json!({"from": fr, "to": tr, "stats": stats, "doc": doc})))
}

async fn redline_pdf(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Query(q): Query<HashMap<String, String>>) -> AppResult<impl IntoResponse> {
    a.require("read")?;
    let d = load_doc(&st, a.org_id, id).await?;
    let from = q.get("from").and_then(|x| x.parse().ok()).unwrap_or(1); let to = q.get("to").and_then(|x| x.parse().ok());
    let (old, fr) = version_content(&st, a.org_id, id, Some(from)).await?; let (new, tr) = version_content(&st, a.org_id, id, to).await?;
    let (mut doc, stats) = crate::redline::compare(&old, &new);
    let head = json!({"type":"paragraph","content":[{"type":"text","text": format!("Redline: v{fr} → v{tr} · {} changed, {} added, {} removed blocks. Insertions are underlined in green, deletions struck through in red.", stats["blocks_changed"], stats["blocks_added"], stats["blocks_removed"]), "marks":[{"type":"italic"}]}]});
    if let Some(arr) = doc.get_mut("content").and_then(|c| c.as_array_mut()) { arr.insert(0, head); }
    let pdf = render_pdf(&st, a.org_id, &d, &doc, &d["variables"], Some("REDLINE")).await?;
    audit::record_pool(&st.pool, a.org_id, Some(id), &a.actor(), "document.redline_exported", json!({"from": fr, "to": tr})).await?;
    Ok(([(header::CONTENT_TYPE, "application/pdf".to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"redline-v{fr}-v{tr}.pdf\""))], pdf))
}

/// Negotiation history: accepted/rejected suggestions, redlines and versions, in one timeline.
async fn log_negotiation(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    load_doc(&st, a.org_id, id).await?;
    let action = req_s(&b, "action")?;
    if !["accepted", "rejected", "accepted_all", "rejected_all", "suggested"].contains(&action.as_str()) { return Err(AppError::BadRequest("unknown negotiation action".into())); }
    let clip = |k: &str, n: usize| s(&b, k).map(|v| v.chars().take(n).collect::<String>());
    audit::record_pool(&st.pool, a.org_id, Some(id), &a.actor(), &format!("negotiation.{action}"), json!({"change_id": clip("change_id", 64), "change_type": clip("change_type", 16), "author": clip("author", 120), "text": clip("text", 500)})).await?;
    Ok((StatusCode::CREATED, Json(json!({"ok": true}))))
}

async fn negotiation(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    load_doc(&st, a.org_id, id).await?;
    let events: Value = sqlx::query_scalar(&list_sql("SELECT id, actor, action, details, created_at FROM audit_events WHERE org_id=$1 AND document_id=$2 AND (action LIKE 'negotiation.%' OR action IN ('document.redline_exported','document.sent','document.restored','quote_selection.decided','recipient.signed')) ORDER BY id")).bind(a.org_id).bind(id).fetch_one(&st.pool).await?;
    let versions: Value = sqlx::query_scalar(&list_sql("SELECT revision, content_hash, immutable, created_at FROM document_versions WHERE document_id=$1 AND org_id=$2 ORDER BY revision")).bind(id).bind(a.org_id).fetch_one(&st.pool).await?;
    Ok(Json(json!({"events": events, "versions": versions})))
}

async fn activity_timeline(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    load_doc(&st, a.org_id, id).await?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT id, actor, action, details, ip, created_at, hash FROM audit_events WHERE org_id=$1 AND document_id=$2 ORDER BY id DESC LIMIT 200")).bind(a.org_id).bind(id).fetch_one(&st.pool).await?))
}

async fn comments(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    load_doc(&st, a.org_id, id).await?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT id, parent_id, author_label, body, mentions, anchor, anchor_text, resolved, created_at FROM document_comments WHERE document_id=$1 AND org_id=$2 ORDER BY created_at")).bind(id).bind(a.org_id).fetch_one(&st.pool).await?))
}

async fn add_comment(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("read")?;
    let d = load_doc(&st, a.org_id, id).await?;
    let body = req_s(&b, "body")?;
    if body.len() > 5000 { return Err(AppError::BadRequest("comment too long".into())); }
    let re = regex::Regex::new(r"@([A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,})").unwrap();
    let mentions: Vec<String> = re.captures_iter(&body).map(|c| c[1].to_lowercase()).collect();
    let parent = s(&b, "parent_id").map(|p| parse_uuid(&p)).transpose()?;
    let cid: Uuid = sqlx::query_scalar("INSERT INTO document_comments (org_id, document_id, parent_id, author_id, author_label, body, mentions, anchor, anchor_text) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9) RETURNING id")
        .bind(a.org_id).bind(id).bind(parent).bind(a.user_id).bind(&a.name).bind(&body).bind(&mentions).bind(s(&b, "anchor").map(|x| x.chars().take(64).collect::<String>())).bind(s(&b, "anchor_text").map(|x| x.chars().take(300).collect::<String>())).fetch_one(&st.pool).await?;
    for m in &mentions {
        let u: Option<Uuid> = sqlx::query_scalar("SELECT u.id FROM users u JOIN memberships m ON m.user_id=u.id WHERE m.org_id=$1 AND u.email=$2").bind(a.org_id).bind(m).fetch_optional(&st.pool).await?;
        if let Some(u) = u { notify(&st.pool, a.org_id, Some(u), &format!("{} mentioned you", a.name), &format!("in “{}”", d["title"].as_str().unwrap_or("")), Some(&format!("/documents/{id}"))).await?; }
    }
    Ok((StatusCode::CREATED, Json(json!({"id": cid, "mentions": mentions}))))
}

async fn resolve_comment(State(st): State<AppState>, a: Auth, Path((id, cid)): Path<(Uuid, Uuid)>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let n = sqlx::query("UPDATE document_comments SET resolved=NOT resolved WHERE id=$1 AND document_id=$2 AND org_id=$3").bind(cid).bind(id).bind(a.org_id).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    Ok(Json(json!({"ok": true})))
}

/// Load every image the document references from our own storage as data URIs, so the
/// HTML handed to Gotenberg is self-contained (no network access, no auth cookies needed).
pub async fn load_assets(st: &AppState, org: Uuid, content: &Value) -> AppResult<HashMap<String, String>> {
    use base64::Engine;
    let mut m = HashMap::new();
    for id in crate::richhtml::referenced_files(content).into_iter().take(100) {
        let Ok(uid) = Uuid::parse_str(&id) else { continue };
        let row: Option<(String, String)> = sqlx::query_as("SELECT key, mime FROM files WHERE id=$1 AND org_id=$2").bind(uid).bind(org).fetch_optional(&st.pool).await?;
        if let Some((key, mime)) = row { if mime.starts_with("image/") { if let Ok(b) = read_object(st, org, &key).await { m.insert(id, format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(b))); } } }
    }
    Ok(m)
}

/// Full print HTML for a document (images inlined). Used by previews, Gotenberg and signing.
pub async fn doc_html(st: &AppState, org: Uuid, title: &str, content: &Value, vars: &Value, page: &Value, watermark: Option<&str>) -> AppResult<String> {
    let brand: String = sqlx::query_scalar("SELECT brand_color FROM organizations WHERE id=$1").bind(org).fetch_one(&st.pool).await?;
    let assets = load_assets(st, org, content).await?;
    let empty = Map::new();
    Ok(crate::richhtml::document_html(title, content, &crate::richhtml::Ctx { vars: vars.as_object().unwrap_or(&empty), assets: &assets }, page, &brand, watermark))
}

pub async fn render_pdf(st: &AppState, org: Uuid, d: &Value, content: &Value, vars: &Value, watermark: Option<&str>) -> AppResult<Vec<u8>> {
    Ok(render_pdf_with(st, org, d, content, vars, watermark).await?.0)
}

/// Returns the PDF and which renderer produced it ("gotenberg" or "builtin").
/// With `PDF_RENDERER=gotenberg` the built-in fallback is refused, so a broken Gotenberg
/// can never silently degrade production output.
pub async fn render_pdf_with(st: &AppState, org: Uuid, d: &Value, content: &Value, vars: &Value, watermark: Option<&str>) -> AppResult<(Vec<u8>, &'static str)> {
    let org_name: String = sqlx::query_scalar("SELECT name FROM organizations WHERE id=$1").bind(org).fetch_one(&st.pool).await?;
    let empty = Map::new();
    let title = d["title"].as_str().unwrap_or("Document");
    let strict = std::env::var("PDF_RENDERER").map(|v| v == "gotenberg").unwrap_or(false);
    if let Some(g) = &st.cfg.gotenberg_url {
        let html = doc_html(st, org, title, content, vars, &d["page_settings"], watermark).await?;
        match pdf::gotenberg_pdf(g, &html).await {
            Ok(p) => { meter(&st.pool, org, "pdf_renders", 1, "0.0040").await?; return Ok((p, "gotenberg")); }
            Err(e) => { tracing::warn!(error=%e, "gotenberg failed"); if strict { return Err(AppError::Other(anyhow::anyhow!("PDF rendering service unavailable: {e}"))); } }
        }
    } else if strict { return Err(AppError::Other(anyhow::anyhow!("PDF_RENDERER=gotenberg but GOTENBERG_URL is not set"))); }
    let blocks = render::to_blocks(content, vars.as_object().unwrap_or(&empty));
    meter(&st.pool, org, "pdf_renders", 1, "0.0005").await?;
    Ok((pdf::builtin_pdf(title, &blocks, pdf::PageSpec::from_settings(&d["page_settings"]), &format!("{org_name} · {title}"), watermark.unwrap_or("Generated by Wigmore Doc")), "builtin"))
}
use serde_json::Map;

async fn export_pdf(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<impl IntoResponse> {
    a.require("read")?;
    let d = load_doc(&st, a.org_id, id).await?;
    let (bytes, renderer) = match d["file_key"].as_str().filter(|_| d["status"] == "completed" || d["kind"] == "pdf") {
        Some(k) => (read_object(&st, a.org_id, k).await?, "stored"),
        None => render_pdf_with(&st, a.org_id, &d, &d["content"], &d["variables"], None).await?,
    };
    audit::record_pool(&st.pool, a.org_id, Some(id), &a.actor(), "document.exported", json!({"format": "pdf"})).await?;
    let fname = format!("{}.pdf", d["title"].as_str().unwrap_or("document").chars().filter(|c| c.is_alphanumeric() || *c == ' ' || *c == '-').collect::<String>());
    Ok(([(header::CONTENT_TYPE, "application/pdf".to_string()), (header::CONTENT_DISPOSITION, format!("attachment; filename=\"{fname}\"")), (header::HeaderName::from_static("x-wigmore-renderer"), renderer.to_string())], bytes))
}

async fn export_html(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<impl IntoResponse> {
    a.require("read")?;
    let d = load_doc(&st, a.org_id, id).await?;
    let html = doc_html(&st, a.org_id, d["title"].as_str().unwrap_or(""), &d["content"], &d["variables"], &d["page_settings"], None).await?;
    Ok(([(header::CONTENT_TYPE, "text/html; charset=utf-8"), (header::CONTENT_SECURITY_POLICY, "default-src 'none'; style-src 'unsafe-inline'; img-src data: https:; frame-ancestors 'none'")], html))
}

/// Used by the collaboration server (Hocuspocus) to authorise a websocket connection:
/// returns whether the caller may read / write this document right now.
async fn collab_auth(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let d = load_doc(&st, a.org_id, id).await?;
    let writable = a.can("write") && lifecycle::editable(d["status"].as_str().unwrap_or("")) && d["deleted_at"].is_null();
    Ok(Json(json!({"document_id": id, "org_id": a.org_id, "user": {"id": a.user_id, "name": a.name}, "read": true, "write": writable})))
}

// ───── storage provider (local FS; S3/R2 via the same key layout) ─────
pub async fn put_object(st: &AppState, org: Uuid, filename: &str, mime: &str, bytes: &[u8]) -> AppResult<(Uuid, String)> {
    let key = format!("{org}/{}", Uuid::new_v4());
    st.storage.put(&key, bytes, mime).await?;
    let id: Uuid = sqlx::query_scalar("INSERT INTO files (org_id, key, filename, mime, size_bytes, sha256) VALUES ($1,$2,$3,$4,$5,$6) RETURNING id")
        .bind(org).bind(&key).bind(filename).bind(mime).bind(bytes.len() as i64).bind(security::sha256_hex(bytes)).fetch_one(&st.pool).await?;
    meter(&st.pool, org, "storage_bytes", bytes.len() as i64, "0.000000000015").await?;
    Ok((id, key))
}
pub async fn read_object(st: &AppState, org: Uuid, key: &str) -> AppResult<Vec<u8>> {
    // Keys are always prefixed with the owning org; reject anything else (path traversal / cross-tenant).
    if !key.starts_with(&format!("{org}/")) || key.contains("..") { return Err(AppError::NotFound); }
    let owned: Option<Uuid> = sqlx::query_scalar("SELECT id FROM files WHERE key=$1 AND org_id=$2").bind(key).bind(org).fetch_optional(&st.pool).await?;
    if owned.is_none() { return Err(AppError::NotFound); }
    st.storage.get(key).await.map_err(|_| AppError::NotFound)
}

async fn download_file(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<impl IntoResponse> {
    a.require("read")?;
    let row: Option<(String, String, String)> = sqlx::query_as("SELECT key, mime, filename FROM files WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let (key, mime, name) = row.ok_or(AppError::NotFound)?;
    let bytes = read_object(&st, a.org_id, &key).await?;
    let disp = if mime.starts_with("image/") { "inline" } else { "attachment" };
    Ok(([(header::CONTENT_TYPE, mime), (header::CONTENT_DISPOSITION, format!("{disp}; filename=\"{}\"", name.replace('"', ""))), (header::X_CONTENT_TYPE_OPTIONS, "nosniff".to_string()), (header::CACHE_CONTROL, "private, max-age=3600".to_string())], bytes))
}

/// Image upload for the editor (PNG, JPEG, GIF, WebP; magic-byte checked, scanned, ≤ 10 MB).
async fn upload_asset(State(st): State<AppState>, a: Auth, mut mp: Multipart) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let mut file: Option<(String, Bytes)> = None;
    while let Some(f) = mp.next_field().await.map_err(|e| AppError::BadRequest(e.to_string()))? {
        if f.name() == Some("file") { let name = f.file_name().unwrap_or("image").to_string(); file = Some((name, f.bytes().await.map_err(|e| AppError::BadRequest(e.to_string()))?)); }
    }
    let (name, bytes) = file.ok_or(AppError::BadRequest("multipart field 'file' required".into()))?;
    if bytes.len() > 10 * 1024 * 1024 { return Err(AppError::BadRequest("image exceeds the 10 MB limit".into())); }
    let mime = security::sniff_mime(&bytes).filter(|m| m.starts_with("image/")).ok_or(AppError::BadRequest("unsupported image type (PNG, JPEG, GIF or WebP)".into()))?;
    security::scan_upload(&bytes).await.map_err(AppError::BadRequest)?;
    let (id, _) = put_object(&st, a.org_id, &name, mime, &bytes).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id, "url": format!("/api/v1/files/{id}"), "mime": mime, "bytes": bytes.len()}))))
}

pub fn docx_to_content(bytes: &[u8]) -> Result<Value, String> {
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| "not a valid .docx file".to_string())?;
    let mut xml = String::new();
    { use std::io::Read; let mut f = zip.by_name("word/document.xml").map_err(|_| "word/document.xml missing".to_string())?; if f.size() > 50_000_000 { return Err("document.xml too large".into()); } f.read_to_string(&mut xml).map_err(|e| e.to_string())?; }
    let para_re = regex::Regex::new(r"(?s)<w:p[ >].*?</w:p>").unwrap();
    let style_re = regex::Regex::new(r#"<w:pStyle w:val="([^"]+)""#).unwrap();
    let text_re = regex::Regex::new(r"(?s)<w:t(?: [^>]*)?>(.*?)</w:t>").unwrap();
    let list_re = regex::Regex::new(r"<w:numPr>").unwrap();
    let mut nodes = vec![];
    for p in para_re.find_iter(&xml) {
        let p = p.as_str();
        let text: String = text_re.captures_iter(p).map(|c| c[1].replace("&amp;", "&").replace("&lt;", "<").replace("&gt;", ">").replace("&quot;", "\"").replace("&apos;", "'")).collect();
        let style = style_re.captures(p).map(|c| c[1].to_string()).unwrap_or_default();
        if text.trim().is_empty() { nodes.push(json!({"type":"paragraph"})); continue; }
        let t = json!([{"type":"text","text": text}]);
        if let Some(l) = style.strip_prefix("Heading").and_then(|n| n.parse::<u8>().ok()) { nodes.push(json!({"type":"heading","attrs":{"level": l.min(4)},"content": t})); }
        else if style == "Title" { nodes.push(json!({"type":"heading","attrs":{"level":1},"content": t})); }
        else if list_re.is_match(p) { nodes.push(json!({"type":"bulletList","content":[{"type":"listItem","content":[{"type":"paragraph","content": t}]}]})); }
        else { nodes.push(json!({"type":"paragraph","content": t})); }
    }
    Ok(json!({"type":"doc","content": nodes}))
}

/// Upload a PDF (stored as-is for signing) or a .docx (converted to editable content).
async fn upload(State(st): State<AppState>, a: Auth, mut mp: Multipart) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    check_document_limit(&st.pool, a.org_id).await?;
    let mut file: Option<(String, Bytes)> = None;
    while let Some(f) = mp.next_field().await.map_err(|e| AppError::BadRequest(e.to_string()))? {
        if f.name() == Some("file") { let name = f.file_name().unwrap_or("upload").to_string(); file = Some((name, f.bytes().await.map_err(|e| AppError::BadRequest(e.to_string()))?)); }
    }
    let (name, bytes) = file.ok_or(AppError::BadRequest("multipart field 'file' required".into()))?;
    if bytes.len() > 20 * 1024 * 1024 { return Err(AppError::BadRequest("file exceeds the 20 MB limit".into())); }
    let mime = security::sniff_mime(&bytes).ok_or(AppError::BadRequest("unsupported file type (PDF or DOCX only)".into()))?;
    security::scan_upload(&bytes).await.map_err(AppError::BadRequest)?;
    let title = name.rsplit_once('.').map(|(n, _)| n.to_string()).unwrap_or(name.clone());
    match mime {
        "application/pdf" => {
            let pages = crate::pdffields::inspect(&bytes).map_err(AppError::BadRequest)?;
            if pages.len() > 500 { return Err(AppError::BadRequest("PDFs over 500 pages are not supported".into())); }
            let (_fid, key) = put_object(&st, a.org_id, &name, mime, &bytes).await?;
            let content = json!({"type":"doc","content":[{"type":"heading","attrs":{"level":1},"content":[{"type":"text","text": title}]},{"type":"paragraph","content":[{"type":"text","text":"Uploaded PDF — signature fields are placed on the original file."}]},{"type":"signatureField","attrs":{"role":"Signer"}}]});
            let id = insert_document(&st, &a, &title, "pdf", content, json!({}), None).await?;
            let page_meta: Vec<Value> = pages.iter().map(|p| json!({"w": p.width(), "h": p.height(), "rotate": p.rotate})).collect();
            sqlx::query("UPDATE documents SET file_key=$3, source_file_key=$3, source_sha256=$4, pdf_pages=$5 WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(&key).bind(security::sha256_hex(&bytes)).bind(json!(page_meta)).execute(&st.pool).await?;
            Ok((StatusCode::CREATED, Json(json!({"id": id, "type": "pdf", "pages": pages.len(), "page_sizes": page_meta}))))
        }
        _ => {
            let content = docx_to_content(&bytes).map_err(AppError::BadRequest)?;
            let id = insert_document(&st, &a, &title, "document", content, json!({}), None).await?;
            Ok((StatusCode::CREATED, Json(json!({"id": id, "type": "docx", "note": "Imported headings, paragraphs and list items. Tables, images, comments, tracked changes and complex styling are not imported."}))))
        }
    }
}

async fn folders(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("read")?;
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT f.*, (SELECT count(*) FROM documents d WHERE d.folder_id=f.id AND d.deleted_at IS NULL) AS documents FROM folders f WHERE f.org_id=$1 ORDER BY f.name")).bind(a.org_id).fetch_one(&st.pool).await?))
}
async fn create_folder(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let parent = s(&b, "parent_id").map(|p| parse_uuid(&p)).transpose()?;
    if let Some(p) = parent { let ok: Option<Uuid> = sqlx::query_scalar("SELECT id FROM folders WHERE id=$1 AND org_id=$2").bind(p).bind(a.org_id).fetch_optional(&st.pool).await?; if ok.is_none() { return Err(AppError::NotFound); } }
    let id: Uuid = sqlx::query_scalar("INSERT INTO folders (org_id, parent_id, name) VALUES ($1,$2,$3) RETURNING id").bind(a.org_id).bind(parent).bind(req_s(&b, "name")?).fetch_one(&st.pool).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id}))))
}

async fn templates(State(st): State<AppState>, a: Auth, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let cat = q.get("category").cloned().filter(|c| !c.is_empty());
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT id, name, category, description, is_legal, variables, requires_approval, page_size, version, org_id IS NULL AS starter, updated_at FROM templates WHERE (org_id=$1 OR org_id IS NULL) AND ($2::text IS NULL OR category=$2) ORDER BY (org_id IS NULL), category, name")).bind(a.org_id).bind(cat).fetch_one(&st.pool).await?))
}
async fn get_template(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let v: Option<Value> = sqlx::query_scalar(&one_sql("SELECT * FROM templates WHERE id=$1 AND (org_id=$2 OR org_id IS NULL)")).bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    v.map(Json).ok_or(AppError::NotFound)
}
async fn create_template(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let content = match s(&b, "from_document_id") { Some(d) => load_doc(&st, a.org_id, parse_uuid(&d)?).await?["content"].clone(), None => b.get("content").cloned().unwrap_or(json!({"type":"doc","content":[]})) };
    let vars = render::extract_variables(&content);
    let id: Uuid = sqlx::query_scalar("INSERT INTO templates (org_id, name, category, description, content, variables, requires_approval, is_legal) VALUES ($1,$2,$3,$4,$5,$6,$7,$8) RETURNING id")
        .bind(a.org_id).bind(req_s(&b, "name")?).bind(s(&b, "category").unwrap_or_else(|| "Custom".into())).bind(s(&b, "description").unwrap_or_default()).bind(&content).bind(&vars)
        .bind(b.get("requires_approval").and_then(|x| x.as_bool()).unwrap_or(false)).bind(b.get("is_legal").and_then(|x| x.as_bool()).unwrap_or(false)).fetch_one(&st.pool).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id}))))
}
async fn update_template(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let content = b.get("content").cloned();
    let vars = content.as_ref().map(render::extract_variables);
    let v: Option<i32> = sqlx::query_scalar("UPDATE templates SET name=coalesce($3,name), content=coalesce($4,content), variables=coalesce($5,variables), requires_approval=coalesce($6,requires_approval), version=version+1, updated_at=now() WHERE id=$1 AND org_id=$2 RETURNING version")
        .bind(id).bind(a.org_id).bind(s(&b, "name")).bind(content).bind(vars).bind(b.get("requires_approval").and_then(|x| x.as_bool())).fetch_optional(&st.pool).await?;
    let v = v.ok_or(AppError::Forbidden("starter templates are read-only; duplicate to customise".into()))?;
    Ok(Json(json!({"version": v})))
}

async fn blocks(State(st): State<AppState>, a: Auth, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let kind = q.get("kind").cloned();
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT * FROM content_blocks WHERE org_id=$1 AND ($2::text IS NULL OR kind=$2) ORDER BY kind, name")).bind(a.org_id).bind(kind).fetch_one(&st.pool).await?))
}
async fn create_block(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let approved = b.get("approved").and_then(|x| x.as_bool()).unwrap_or(false) && a.can("approve");
    let id: Uuid = sqlx::query_scalar("INSERT INTO content_blocks (org_id, name, kind, content, approved, risk_level) VALUES ($1,$2,$3,$4,$5,$6) RETURNING id")
        .bind(a.org_id).bind(req_s(&b, "name")?).bind(s(&b, "kind").unwrap_or_else(|| "section".into())).bind(b.get("content").cloned().unwrap_or(json!({"type":"doc","content":[]}))).bind(approved).bind(s(&b, "risk_level").unwrap_or_else(|| "standard".into())).fetch_one(&st.pool).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id}))))
}
async fn update_block(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    if b.get("approved").is_some() { a.require("approve")?; }
    let n = sqlx::query("UPDATE content_blocks SET name=coalesce($3,name), content=coalesce($4,content), approved=coalesce($5,approved) WHERE id=$1 AND org_id=$2")
        .bind(id).bind(a.org_id).bind(s(&b, "name")).bind(b.get("content").cloned()).bind(b.get("approved").and_then(|x| x.as_bool())).execute(&st.pool).await?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    Ok(Json(json!({"ok": true})))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn diff_basic() { let d = line_diff("a\nb\nc", "a\nx\nc"); assert_eq!(d.iter().filter(|x| x["op"] == "added").count(), 1); assert_eq!(d.iter().filter(|x| x["op"] == "removed").count(), 1); }
    #[test] fn diff_identical() { assert!(line_diff("a\nb", "a\nb").iter().all(|x| x["op"] == "same")); }
    #[test] fn diff_empty() { assert_eq!(line_diff("", "a").len(), 1); }
    #[test] fn hash_stable() { assert_eq!(content_hash(&json!({"a":1,"b":2}), &json!({})), content_hash(&json!({"b":2,"a":1}), &json!({}))); }
    #[test] fn docx_rejects_garbage() { assert!(docx_to_content(b"not a zip").is_err()); }
    #[test] fn docx_parses() {
        use std::io::Write;
        let mut buf = std::io::Cursor::new(Vec::new());
        { let mut z = zip::ZipWriter::new(&mut buf); z.start_file("word/document.xml", zip::write::SimpleFileOptions::default()).unwrap();
          z.write_all(br#"<w:document><w:body><w:p><w:pPr><w:pStyle w:val="Heading1"/></w:pPr><w:r><w:t>Title &amp; Co</w:t></w:r></w:p><w:p><w:r><w:t xml:space="preserve">Hello </w:t></w:r><w:r><w:t>world</w:t></w:r></w:p><w:p><w:pPr><w:numPr></w:numPr></w:pPr><w:r><w:t>Item</w:t></w:r></w:p></w:body></w:document>"#).unwrap(); z.finish().unwrap(); }
        let c = docx_to_content(buf.get_ref()).unwrap();
        assert_eq!(c["content"][0]["type"], "heading"); assert_eq!(c["content"][0]["content"][0]["text"], "Title & Co"); assert_eq!(c["content"][1]["content"][0]["text"], "Hello world"); assert_eq!(c["content"][2]["type"], "bulletList");
    }
}
