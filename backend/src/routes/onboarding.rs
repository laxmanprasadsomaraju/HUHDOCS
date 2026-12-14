//! First-run checklist. Every step is derived from real data in the organisation (nothing is a
//! self-reported flag), so the checklist cannot claim progress that did not happen. Also exposes
//! the measured time from sign-up to first sent document, per organisation and (for platform
//! admins) as a distribution — the "first document in 15 minutes" target is measured, not assumed.
use crate::{auth::Auth, error::AppResult, AppState};
use axum::{extract::State, routing::{get, post}, Json, Router};
use serde_json::{json, Value};

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/onboarding", get(status))
        .route("/onboarding/dismiss", post(dismiss))
        .route("/platform/onboarding/metrics", get(metrics))
}

async fn status(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    let o = a.org_id;
    let r: (bool, bool, bool, bool, bool, bool, bool, bool, bool, Option<f64>, chrono::DateTime<chrono::Utc>, bool) = sqlx::query_as(
        "SELECT
           (o.brand_logo_url IS NOT NULL OR o.brand_color <> '#1F3A2E'),
           (SELECT count(*) FROM memberships WHERE org_id=o.id) > 1 OR EXISTS (SELECT 1 FROM invitations WHERE org_id=o.id),
           EXISTS (SELECT 1 FROM contacts WHERE org_id=o.id),
           EXISTS (SELECT 1 FROM products WHERE org_id=o.id),
           EXISTS (SELECT 1 FROM documents WHERE org_id=o.id AND deleted_at IS NULL),
           EXISTS (SELECT 1 FROM quotes WHERE org_id=o.id),
           EXISTS (SELECT 1 FROM approvals WHERE org_id=o.id),
           EXISTS (SELECT 1 FROM documents WHERE org_id=o.id AND sent_at IS NOT NULL),
           EXISTS (SELECT 1 FROM documents WHERE org_id=o.id AND status='completed'),
           (SELECT extract(epoch FROM min(sent_at) - o.created_at)::float8 FROM documents WHERE org_id=o.id AND sent_at IS NOT NULL),
           o.created_at,
           coalesce((o.feature_flags->>'onboarding_dismissed')::boolean, false)
         FROM organizations o WHERE o.id=$1").bind(o).fetch_one(&st.pool).await?;
    let (brand, team, contacts, products, doc, quote, approval, sent, signed, ttfs, created, dismissed) = r;
    let billing_seen: bool = sqlx::query_scalar("SELECT EXISTS (SELECT 1 FROM subscriptions WHERE org_id=$1 AND (provider_customer_id IS NOT NULL OR status='internal'))").bind(o).fetch_one(&st.pool).await?;
    let steps = vec![
        json!({"key": "branding", "title": "Add your logo and brand colour", "done": brand, "href": "/settings", "help": "branding"}),
        json!({"key": "team", "title": "Invite a colleague", "done": team, "href": "/settings?tab=members", "help": "invite-team"}),
        json!({"key": "contacts", "title": "Import or add contacts", "done": contacts, "href": "/contacts", "help": "import-contacts"}),
        json!({"key": "products", "title": "Add products to your catalogue", "done": products, "href": "/products", "help": "product-catalogue"}),
        json!({"key": "proposal", "title": "Create a proposal from a template", "done": doc, "href": "/templates", "help": "first-proposal"}),
        json!({"key": "quote", "title": "Build a quote", "done": quote, "href": "/quotes", "help": "build-a-quote"}),
        json!({"key": "approval", "title": "Request an approval", "done": approval, "href": "/documents", "help": "approvals"}),
        json!({"key": "send", "title": "Send a document for signature", "done": sent, "href": "/documents", "help": "send-for-signature"}),
        json!({"key": "signed", "title": "Get a document signed", "done": signed, "href": "/documents?status=completed", "help": "completed-documents"}),
        json!({"key": "billing", "title": "Review your plan", "done": billing_seen, "href": "/settings?tab=billing", "help": "plans-and-billing"}),
    ];
    let done = steps.iter().filter(|s| s["done"] == true).count();
    Ok(Json(json!({"steps": steps, "done": done, "total": steps.len(), "dismissed": dismissed, "org_created_at": created, "time_to_first_send_seconds": ttfs})))
}

async fn dismiss(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    a.require("settings")?;
    sqlx::query("UPDATE organizations SET feature_flags = feature_flags || '{\"onboarding_dismissed\": true}' WHERE id=$1").bind(a.org_id).execute(&st.pool).await?;
    Ok(Json(json!({"ok": true})))
}

/// Time from organisation creation to first sent document across organisations created in the
/// last 90 days (platform admins only).
async fn metrics(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    if !a.is_platform_admin { return Err(crate::error::AppError::Forbidden("platform administrators only".into())); }
    let v: Value = sqlx::query_scalar("WITH t AS (SELECT o.id, extract(epoch FROM (SELECT min(sent_at) FROM documents d WHERE d.org_id=o.id) - o.created_at) AS s FROM organizations o WHERE o.created_at > now() - interval '90 days')
        SELECT json_build_object('organisations', count(*), 'sent_any', count(s), 'within_15_min', count(*) FILTER (WHERE s <= 900),
          'median_seconds', percentile_cont(0.5) WITHIN GROUP (ORDER BY s), 'p90_seconds', percentile_cont(0.9) WITHIN GROUP (ORDER BY s)) FROM t").fetch_one(&st.pool).await?;
    Ok(Json(v))
}
