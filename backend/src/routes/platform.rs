//! Owner (platform-admin) administration: unit economics, health and feature flags.
//!
//! Cost classes (see docs/PLATFORM_ECONOMICS.md):
//!   * measured  — recorded per event in `usage_records` (PDF renders, storage writes, emails
//!     sent) and `ai_requests.cost_eur` (provider-reported tokens × configured price).
//!   * allocated — fixed monthly infrastructure (`PLATFORM_FIXED_COST_EUR_MONTHLY`, default 0)
//!     split across tenants in proportion to their documents created this month
//!     (equal split when no documents exist).
//!   * estimated — per-unit prices that are configuration, not invoices.
//! Revenue is the plan list price of non-suspended tenants (MRR); ARR = 12 × MRR.
//! Gross margin = (revenue − measured − allocated) / revenue.
use super::*;
use crate::{audit, auth::Auth};
use axum::{extract::{Path, State}, routing::{get, put}};
use rust_decimal::Decimal;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/platform/economics", get(economics))
        .route("/platform/health", get(health))
        .route("/platform/tenants/{id}/flags", put(set_flags))
}

fn platform(a: &Auth) -> AppResult<()> { if a.is_platform_admin { Ok(()) } else { Err(AppError::Forbidden("platform administrators only".into())) } }
fn fixed_cost() -> Decimal { std::env::var("PLATFORM_FIXED_COST_EUR_MONTHLY").ok().and_then(|v| v.parse().ok()).unwrap_or(Decimal::ZERO) }

#[derive(Debug, Clone, PartialEq)]
pub struct TenantRow { pub revenue: Decimal, pub measured: Decimal, pub docs: i64 }
/// Pure allocation + margin maths (unit-tested): returns (allocated, gross_profit, margin_pct?) per tenant.
pub fn allocate(rows: &[TenantRow], fixed: Decimal) -> Vec<(Decimal, Decimal, Option<Decimal>)> {
    let total_docs: i64 = rows.iter().map(|r| r.docs).sum();
    let n = rows.len().max(1) as i64;
    rows.iter().map(|r| {
        let share = if total_docs > 0 { Decimal::from(r.docs) / Decimal::from(total_docs) } else { Decimal::ONE / Decimal::from(n) };
        let allocated = (fixed * share).round_dp(4);
        let gp = (r.revenue - r.measured - allocated).round_dp(4);
        let pct = if r.revenue > Decimal::ZERO { Some((gp / r.revenue * Decimal::from(100)).round_dp(2)) } else { None };
        (allocated, gp, pct)
    }).collect()
}

async fn economics(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    platform(&a)?;
    let rows: Vec<(Uuid, String, String, bool, Decimal, Decimal, Decimal, i64, i64, i64, i64)> = sqlx::query_as("SELECT o.id, o.name, o.plan_id, o.suspended, CASE WHEN o.suspended THEN 0 ELSE p.monthly_price_eur END,
        coalesce((SELECT sum(quantity*unit_cost_eur) FROM usage_records u WHERE u.org_id=o.id AND u.occurred_at >= date_trunc('month', now())),0)::numeric,
        coalesce((SELECT sum(cost_eur) FROM ai_requests r WHERE r.org_id=o.id AND r.created_at >= date_trunc('month', now())),0)::numeric,
        (SELECT count(*) FROM documents d WHERE d.org_id=o.id AND d.created_at >= date_trunc('month', now())),
        coalesce((SELECT sum(coalesce(input_tokens,0)+coalesce(output_tokens,0)) FROM ai_requests r WHERE r.org_id=o.id AND r.created_at >= date_trunc('month', now())),0)::bigint,
        (SELECT count(*) FROM outbox_emails e WHERE e.org_id=o.id AND e.created_at >= date_trunc('month', now())),
        coalesce((SELECT sum(size_bytes) FROM files f WHERE f.org_id=o.id),0)::bigint
        FROM organizations o JOIN plans p ON p.id=o.plan_id ORDER BY o.created_at").fetch_all(&st.pool).await?;
    let fixed = fixed_cost();
    let tr: Vec<TenantRow> = rows.iter().map(|r| TenantRow { revenue: r.4, measured: r.5 + r.6, docs: r.7 }).collect();
    let alloc = allocate(&tr, fixed);
    let mut tenants = vec![]; let (mut mrr, mut measured, mut allocated) = (Decimal::ZERO, Decimal::ZERO, Decimal::ZERO);
    for (r, (al, gp, pct)) in rows.iter().zip(alloc) {
        mrr += r.4; measured += r.5 + r.6; allocated += al;
        tenants.push(json!({"id": r.0, "name": r.1, "plan": r.2, "suspended": r.3, "revenue_eur": r.4, "measured_infra_eur": r.5.round_dp(4), "measured_ai_eur": r.6.round_dp(4), "allocated_fixed_eur": al,
            "gross_profit_eur": gp, "gross_margin_pct": pct, "documents_this_month": r.7, "ai_tokens_this_month": r.8, "emails_this_month": r.9, "storage_bytes": r.10}));
    }
    let gp = mrr - measured - allocated;
    let usage: Value = sqlx::query_scalar("SELECT coalesce(json_object_agg(metric, json_build_object('quantity', q, 'cost_eur', c)),'{}') FROM (SELECT metric, sum(quantity) q, round(sum(quantity*unit_cost_eur),4) c FROM usage_records WHERE occurred_at >= date_trunc('month', now()) GROUP BY metric) x").fetch_one(&st.pool).await?;
    Ok(Json(json!({
        "period": "current calendar month (UTC)", "mrr_eur": mrr, "arr_eur": mrr * Decimal::from(12),
        "costs": {"measured_eur": measured.round_dp(4), "allocated_fixed_eur": allocated.round_dp(4), "fixed_cost_configured_eur": fixed},
        "gross_profit_eur": gp.round_dp(4), "gross_margin_pct": if mrr > Decimal::ZERO { Some((gp / mrr * Decimal::from(100)).round_dp(2)) } else { None },
        "usage_by_metric": usage, "tenants": tenants,
        "rules": {
            "revenue": "Plan list price per non-suspended tenant for the month (MRR). ARR = 12 × MRR. Discounts, refunds and taxes are not modelled.",
            "measured": "Sum of usage_records (quantity × configured unit cost) and ai_requests.cost_eur for the month.",
            "allocated": "PLATFORM_FIXED_COST_EUR_MONTHLY split by each tenant's share of documents created this month (equal split if none).",
            "estimated": "Unit costs are configured estimates until reconciled with provider invoices.",
            "margin": "(revenue − measured − allocated) / revenue."
        }
    })))
}

async fn health(State(st): State<AppState>, a: Auth) -> AppResult<Json<Value>> {
    platform(&a)?;
    Ok(Json(sqlx::query_scalar(&one_sql("SELECT
        (SELECT coalesce(json_agg(j ORDER BY j.id DESC),'[]') FROM (SELECT id, kind, attempts, left(last_error, 300) AS last_error, org_id FROM jobs WHERE status='failed' ORDER BY id DESC LIMIT 50) j) AS failed_jobs,
        (SELECT json_object_agg(status, n) FROM (SELECT status, count(*) n FROM jobs GROUP BY status) x) AS jobs_by_status,
        (SELECT coalesce(json_object_agg(status, n),'{}') FROM (SELECT status, count(*) n FROM outbox_emails WHERE created_at > now() - interval '7 days' GROUP BY status) x) AS email_delivery_7d,
        (SELECT coalesce(json_agg(x),'[]') FROM (SELECT c.provider, c.status, count(*) FILTER (WHERE l.status='failed') AS failed_syncs, max(l.created_at) AS last_sync FROM connectors c LEFT JOIN connector_sync_logs l ON l.connector_id=c.id GROUP BY c.provider, c.status) x) AS integrations,
        (SELECT coalesce(json_object_agg(action, n),'{}') FROM (SELECT action, count(*) n FROM audit_events WHERE created_at > now() - interval '7 days' AND (action LIKE 'auth.%' OR action LIKE 'security.%' OR action LIKE 'platform.%') GROUP BY action) x) AS security_events_7d,
        (SELECT count(*) FROM users WHERE locked_until > now()) AS locked_accounts")).fetch_one(&st.pool).await?))
}

const FLAGS: &[&str] = &["workflows", "ai", "deal_rooms", "clm", "payments", "integrations", "collaboration", "quote_selection", "migration_centre"];
async fn set_flags(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    platform(&a)?;
    let flags = b.get("flags").and_then(|f| f.as_object()).ok_or(AppError::BadRequest("flags object required".into()))?;
    for (k, v) in flags { if !FLAGS.contains(&k.as_str()) || !v.is_boolean() { return Err(AppError::BadRequest(format!("unknown flag or non-boolean value: {k}"))); } }
    let r: Option<Value> = sqlx::query_scalar("UPDATE organizations SET feature_flags = feature_flags || $2 WHERE id=$1 RETURNING feature_flags").bind(id).bind(json!(flags)).fetch_optional(&st.pool).await?;
    let r = r.ok_or(AppError::NotFound)?;
    audit::record_pool(&st.pool, id, None, &a.actor(), "platform.feature_flags_changed", json!({"flags": flags})).await?;
    Ok(Json(json!({"feature_flags": r})))
}

#[cfg(test)]
mod tests {
    use super::*;
    use rust_decimal_macros::dec;
    #[test] fn allocation_proportional_to_documents() {
        let r = allocate(&[TenantRow { revenue: dec!(100), measured: dec!(10), docs: 3 }, TenantRow { revenue: dec!(50), measured: dec!(5), docs: 1 }], dec!(40));
        assert_eq!(r[0].0, dec!(30)); assert_eq!(r[1].0, dec!(10));
        assert_eq!(r[0].1, dec!(60)); assert_eq!(r[0].2, Some(dec!(60.00)));
        assert_eq!(r[1].1, dec!(35)); assert_eq!(r[1].2, Some(dec!(70.00)));
    }
    #[test] fn equal_split_without_documents_and_no_margin_without_revenue() {
        let r = allocate(&[TenantRow { revenue: dec!(0), measured: dec!(1), docs: 0 }, TenantRow { revenue: dec!(10), measured: dec!(0), docs: 0 }], dec!(10));
        assert_eq!(r[0].0, dec!(5)); assert_eq!(r[0].2, None); assert_eq!(r[1].1, dec!(5));
    }
    #[test] fn totals_reconcile() {
        let rows = [TenantRow { revenue: dec!(99), measured: dec!(1.2345), docs: 7 }, TenantRow { revenue: dec!(29), measured: dec!(0.5), docs: 2 }, TenantRow { revenue: dec!(0), measured: dec!(0.1), docs: 1 }];
        let r = allocate(&rows, dec!(100));
        let alloc: Decimal = r.iter().map(|x| x.0).sum(); assert!((alloc - dec!(100)).abs() <= dec!(0.0003));
    }
}
