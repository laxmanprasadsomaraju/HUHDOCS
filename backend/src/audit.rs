//! Tamper-evident audit trail: each event stores SHA-256(prev_hash || canonical event),
//! chained per organisation. The table is append-only (DB trigger). `verify_chain`
//! recomputes every hash so any edit, deletion or reordering is detected.
use crate::security::sha256_hex;
use serde_json::Value;
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

pub const GENESIS: &str = "0000000000000000000000000000000000000000000000000000000000000000";

pub fn compute_hash(prev: &str, org: Uuid, doc: Option<Uuid>, actor: &str, action: &str, details: &Value, ts: &str) -> String {
    let canonical = format!("{prev}|{org}|{}|{actor}|{action}|{}|{ts}", doc.map(|d| d.to_string()).unwrap_or_default(), canonical_json(details));
    sha256_hex(canonical.as_bytes())
}

/// Deterministic JSON (sorted keys) so hashes are reproducible.
pub fn canonical_json(v: &Value) -> String {
    match v {
        Value::Object(m) => {
            let mut keys: Vec<_> = m.keys().collect(); keys.sort();
            format!("{{{}}}", keys.iter().map(|k| format!("{}:{}", serde_json::to_string(k).unwrap(), canonical_json(&m[*k]))).collect::<Vec<_>>().join(","))
        }
        Value::Array(a) => format!("[{}]", a.iter().map(canonical_json).collect::<Vec<_>>().join(",")),
        other => other.to_string(),
    }
}

pub struct Ctx<'a> { pub ip: Option<&'a str>, pub ua: Option<&'a str> }

pub async fn record(tx: &mut Transaction<'_, Postgres>, org: Uuid, doc: Option<Uuid>, actor: &str, action: &str, details: Value, ctx: Ctx<'_>) -> anyhow::Result<()> {
    // Serialise writers per org so the chain is linear.
    sqlx::query("SELECT pg_advisory_xact_lock(hashtext($1::text))").bind(org.to_string()).execute(&mut **tx).await?;
    let prev: Option<String> = sqlx::query_scalar("SELECT hash FROM audit_events WHERE org_id=$1 ORDER BY id DESC LIMIT 1").bind(org).fetch_optional(&mut **tx).await?;
    let prev = prev.unwrap_or_else(|| GENESIS.to_string());
    let ts = chrono::Utc::now().format("%Y-%m-%dT%H:%M:%S%.6fZ").to_string();
    let hash = compute_hash(&prev, org, doc, actor, action, &details, &ts);
    sqlx::query("INSERT INTO audit_events (org_id, document_id, actor, action, ip, user_agent, details, prev_hash, hash, created_at) VALUES ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10::timestamptz)")
        .bind(org).bind(doc).bind(actor).bind(action).bind(ctx.ip).bind(ctx.ua).bind(&details).bind(&prev).bind(&hash).bind(&ts)
        .execute(&mut **tx).await?;
    Ok(())
}

pub async fn record_pool(pool: &PgPool, org: Uuid, doc: Option<Uuid>, actor: &str, action: &str, details: Value) -> anyhow::Result<()> {
    let mut tx = pool.begin().await?;
    record(&mut tx, org, doc, actor, action, details, Ctx { ip: None, ua: None }).await?;
    tx.commit().await?;
    Ok(())
}

/// Returns (valid, events_checked, first_bad_id)
pub async fn verify_chain(pool: &PgPool, org: Uuid) -> anyhow::Result<(bool, i64, Option<i64>)> {
    let rows: Vec<(i64, Option<Uuid>, String, String, Value, String, String, String)> = sqlx::query_as(
        "SELECT id, document_id, actor, action, details, prev_hash, hash, to_char(created_at AT TIME ZONE 'UTC','YYYY-MM-DD\"T\"HH24:MI:SS.US\"Z\"') FROM audit_events WHERE org_id=$1 ORDER BY id")
        .bind(org).fetch_all(pool).await?;
    let mut prev = GENESIS.to_string();
    for (id, doc, actor, action, details, p, h, ts) in &rows {
        if p != &prev || compute_hash(&prev, org, *doc, actor, action, details, ts) != *h { return Ok((false, rows.len() as i64, Some(*id))); }
        prev = h.clone();
    }
    Ok((true, rows.len() as i64, None))
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;
    #[test] fn canonical_sorted() { assert_eq!(canonical_json(&json!({"b":1,"a":{"d":2,"c":[1,"x"]}})), r#"{"a":{"c":[1,"x"],"d":2},"b":1}"#); }
    #[test] fn hash_changes_with_any_field() {
        let o = Uuid::nil(); let base = compute_hash(GENESIS, o, None, "u", "a", &json!({}), "t");
        assert_ne!(base, compute_hash(GENESIS, o, None, "u2", "a", &json!({}), "t"));
        assert_ne!(base, compute_hash(GENESIS, o, None, "u", "b", &json!({}), "t"));
        assert_ne!(base, compute_hash(GENESIS, o, None, "u", "a", &json!({"x":1}), "t"));
        assert_ne!(base, compute_hash("1", o, None, "u", "a", &json!({}), "t"));
        assert_eq!(base, compute_hash(GENESIS, o, None, "u", "a", &json!({}), "t"));
    }
}
