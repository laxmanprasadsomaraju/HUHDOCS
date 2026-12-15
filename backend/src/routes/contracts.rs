//! Contract lifecycle management. Extraction is deterministic (rule-based) by default; an
//! AI provider can be added via the AI gateway. Every extracted value keeps its source
//! excerpt and character offset, and remains unconfirmed until a user confirms it.
use super::*;
use crate::{audit, auth::Auth};
use axum::{extract::{Path, Query, State}, http::StatusCode, routing::{get, post, put}};
use chrono::{Datelike, NaiveDate};
use std::collections::HashMap;

pub fn routes() -> Router<AppState> {
    Router::new()
        .route("/contracts", get(list).post(create))
        .route("/contracts/import", post(import))
        .route("/contracts/renewals", get(renewals))
        .route("/contracts/{id}", get(get_one).put(update))
        .route("/contracts/{id}/extractions/{eid}/confirm", post(confirm))
        .route("/contracts/{id}/obligations", post(add_obligation))
        .route("/obligations/{id}", put(update_obligation))
        .route("/contracts/{id}/amendments", post(add_amendment))
        .route("/contracts/{id}/reminders", post(add_reminder))
        .route("/contracts/{id}/risk-review", post(risk_review))
        .route("/contracts/{id}/renew", post(renew))
}

#[derive(Debug, Clone, PartialEq)]
pub struct Extraction { pub field: String, pub value: String, pub excerpt: String, pub offset: usize }

fn month_num(m: &str) -> Option<u32> {
    let m = m.to_lowercase();
    ["january","february","march","april","may","june","july","august","september","october","november","december"].iter().position(|x| x.starts_with(&m[..m.len().min(3)]) && m.len() >= 3).map(|i| i as u32 + 1)
}

pub fn parse_date(s: &str) -> Option<NaiveDate> {
    let s = s.trim().trim_end_matches(['.', ',']);
    if let Ok(d) = NaiveDate::parse_from_str(s, "%Y-%m-%d") { return Some(d); }
    if let Ok(d) = NaiveDate::parse_from_str(s, "%d/%m/%Y") { return Some(d); } // EU format
    let re = regex::Regex::new(r"(?i)^(\d{1,2})(?:st|nd|rd|th)?\s+(?:of\s+)?([A-Za-z]+),?\s+(\d{4})$").unwrap();
    if let Some(c) = re.captures(s) { return NaiveDate::from_ymd_opt(c[3].parse().ok()?, month_num(&c[2])?, c[1].parse().ok()?); }
    let re2 = regex::Regex::new(r"(?i)^([A-Za-z]+)\s+(\d{1,2})(?:st|nd|rd|th)?,?\s+(\d{4})$").unwrap();
    if let Some(c) = re2.captures(s) { return NaiveDate::from_ymd_opt(c[3].parse().ok()?, month_num(&c[1])?, c[2].parse().ok()?); }
    None
}

fn excerpt(text: &str, start: usize, end: usize) -> String {
    let a = text[..start].char_indices().rev().nth(60).map(|(i, _)| i).unwrap_or(0);
    let b = text[end..].char_indices().nth(60).map(|(i, _)| end + i).unwrap_or(text.len());
    text[a..b].replace('\n', " ").trim().to_string()
}

pub fn add_months(d: NaiveDate, months: u32) -> NaiveDate {
    let total = d.year() * 12 + d.month0() as i32 + months as i32;
    let (y, m) = (total / 12, (total % 12) as u32 + 1);
    let last = NaiveDate::from_ymd_opt(if m == 12 { y + 1 } else { y }, if m == 12 { 1 } else { m + 1 }, 1).unwrap().pred_opt().unwrap().day();
    NaiveDate::from_ymd_opt(y, m, d.day().min(last)).unwrap()
}

pub fn extract_terms(text: &str) -> Vec<Extraction> {
    let mut out = vec![];
    let date = r"(\d{4}-\d{2}-\d{2}|\d{1,2}/\d{1,2}/\d{4}|\d{1,2}(?:st|nd|rd|th)?\s+(?:of\s+)?[A-Za-z]+,?\s+\d{4}|[A-Za-z]+\s+\d{1,2}(?:st|nd|rd|th)?,?\s+\d{4})";
    let words = "(one|two|three|four|five|six|seven|eight|nine|ten|eleven|twelve|thirty|sixty|ninety|\\d+)";
    let num = |w: &str| -> Option<u32> { w.parse().ok().or(match w.to_lowercase().as_str() { "one"=>Some(1),"two"=>Some(2),"three"=>Some(3),"four"=>Some(4),"five"=>Some(5),"six"=>Some(6),"seven"=>Some(7),"eight"=>Some(8),"nine"=>Some(9),"ten"=>Some(10),"eleven"=>Some(11),"twelve"=>Some(12),"thirty"=>Some(30),"sixty"=>Some(60),"ninety"=>Some(90),_=>None }) };
    let mut push = |field: &str, value: String, m: regex::Match| out.push(Extraction { field: field.into(), value, excerpt: excerpt(text, m.start(), m.end()), offset: m.start() });
    // an explicit effective/commencement date wins over the signing date ("dated ...")
    let eff = regex::Regex::new(&format!(r"(?i)(?:effective\s+(?:as\s+of|from|on)?|commenc\w*\s+(?:on|from)?)\s*(?:the\s+)?{date}")).unwrap();
    let dated = regex::Regex::new(&format!(r"(?i)dated\s*(?:the\s+)?{date}")).unwrap();
    let mut effective: Option<NaiveDate> = None;
    if let Some(c) = eff.captures(text).or_else(|| dated.captures(text)) { if let Some(d) = parse_date(&c[1]) { effective = Some(d); push("effective_date", d.to_string(), c.get(0).unwrap()); } }
    let exp = regex::Regex::new(&format!(r"(?i)(?:expir\w*|terminat\w*|end\w*)\s+(?:on|at)\s+(?:the\s+)?{date}")).unwrap();
    let mut has_exp = false;
    if let Some(c) = exp.captures(text) { if let Some(d) = parse_date(&c[1]) { has_exp = true; push("expiration_date", d.to_string(), c.get(0).unwrap()); } }
    // "twenty four (24) months": the figure in brackets is authoritative; otherwise a single number word or digits
    let term_paren = regex::Regex::new(r"(?i)(?:initial\s+)?term\s+of\s+[a-z][a-z\- ]{0,30}?\s*\((\d{1,3})\)\s*(year|month)s?").unwrap();
    let term = regex::Regex::new(&format!(r"(?i)(?:initial\s+)?term\s+of\s+{words}\s*\(?\d*\)?\s*(year|month)s?")).unwrap();
    if let Some(c) = term_paren.captures(text).or_else(|| term.captures(text)) { if let Some(n) = num(&c[1]) {
        let months = if c[2].to_lowercase().starts_with('y') { n * 12 } else { n };
        push("term_months", months.to_string(), c.get(0).unwrap());
        if let (Some(e), false) = (effective, has_exp) { let end = add_months(e, months).pred_opt().unwrap(); out.push(Extraction { field: "expiration_date".into(), value: end.to_string(), excerpt: "Derived: effective date + term − 1 day".into(), offset: c.get(0).unwrap().start() }); }
    } }
    let auto = regex::Regex::new(r"(?i)(automatically\s+renew\w*|auto-?renew\w*)(?:[^.]{0,80}?(?:successive|additional|further)\s+(?:periods?\s+of\s+)?(\w+)\s*\(?\d*\)?\s*(year|month)s?)?").unwrap();
    if let Some(c) = auto.captures(text) {
        out.push(Extraction { field: "auto_renew".into(), value: "true".into(), excerpt: excerpt(text, c.get(0).unwrap().start(), c.get(0).unwrap().end()), offset: c.get(0).unwrap().start() });
        if let (Some(n), Some(u)) = (c.get(2).and_then(|m| num(m.as_str())), c.get(3)) { let months = if u.as_str().to_lowercase().starts_with('y') { n * 12 } else { n }; out.push(Extraction { field: "renewal_term_months".into(), value: months.to_string(), excerpt: excerpt(text, c.get(0).unwrap().start(), c.get(0).unwrap().end()), offset: c.get(0).unwrap().start() }); }
    }
    let notice = regex::Regex::new(&format!(r"(?i)(?:at\s+least\s+)?{words}\s*\(?\d*\)?\s*(day|month)s?['’]?\s*(?:prior\s+)?(?:written\s+)?notice")).unwrap();
    if let Some(c) = notice.captures(text) { if let Some(n) = num(&c[1]) { let days = if c[2].to_lowercase().starts_with('m') { n * 30 } else { n }; let m = c.get(0).unwrap(); out.push(Extraction { field: "notice_period_days".into(), value: days.to_string(), excerpt: excerpt(text, m.start(), m.end()), offset: m.start() }); } }
    let law = regex::Regex::new(r"(?i)governed\s+by\s+(?:and\s+construed\s+in\s+accordance\s+with\s+)?the\s+laws?\s+of\s+([A-Z][A-Za-z ]{2,40}?)(?:[.,;]|\s+without|\s+and\s+(?:the|its|all|any|each)\s|\s*$)").unwrap();
    if let Some(c) = law.captures(text) { let m = c.get(0).unwrap(); out.push(Extraction { field: "governing_law".into(), value: c[1].trim().to_string(), excerpt: excerpt(text, m.start(), m.end()), offset: m.start() }); }
    let fee = regex::Regex::new(r"(?i)(?:fees?|price|consideration|contract value)[^.€$£]{0,60}?([€$£])\s?([\d,]+(?:\.\d{2})?)").unwrap();
    if let Some(c) = fee.captures(text) { let m = c.get(0).unwrap(); out.push(Extraction { field: "value".into(), value: c[2].replace(',', ""), excerpt: excerpt(text, m.start(), m.end()), offset: m.start() });
        out.push(Extraction { field: "currency".into(), value: match &c[1] { "€" => "EUR", "$" => "USD", _ => "GBP" }.into(), excerpt: excerpt(text, m.start(), m.end()), offset: m.start() }); }
    let oblig = regex::Regex::new(r"(?i)([A-Z][^.]{0,40}?\b(?:shall|must|agrees to)\b[^.]{10,200}\.)").unwrap();
    for c in oblig.captures_iter(text).take(15) { let m = c.get(1).unwrap(); out.push(Extraction { field: "obligation".into(), value: m.as_str().trim().to_string(), excerpt: m.as_str().trim().to_string(), offset: m.start() }); }
    out
}

#[cfg(test)]
mod extract_eval_regressions {
    use super::*;
    fn get(x: &[Extraction], f: &str) -> Option<String> { x.iter().find(|e| e.field == f).map(|e| e.value.clone()) }
    #[test] fn number_words_signing_date_and_law() {
        let t = "This Master Services Agreement is dated 3 March 2025 and is made between A and B.\nThe agreement is effective from 1 April 2025 and has an initial term of twenty four (24) months.\nThis agreement is governed by the laws of Ireland and the courts of Ireland have exclusive jurisdiction.";
        let x = extract_terms(t);
        assert_eq!(get(&x, "effective_date").as_deref(), Some("2025-04-01"));
        assert_eq!(get(&x, "term_months").as_deref(), Some("24"));
        assert_eq!(get(&x, "expiration_date").as_deref(), Some("2027-03-31"));
        assert_eq!(get(&x, "governing_law").as_deref(), Some("Ireland"));
        assert_eq!(get(&extract_terms("This agreement is governed by the laws of England and Wales."), "governing_law").as_deref(), Some("England and Wales"));
        let y = extract_terms("The agreement commences on 1st of July 2025.\nThe agreement has an initial term of thirty six (36) months.");
        assert_eq!(get(&y, "term_months").as_deref(), Some("36"));
        assert_eq!(get(&y, "expiration_date").as_deref(), Some("2028-06-30"));
        // only a signing date: still used
        assert_eq!(get(&extract_terms("This NDA is dated 5 May 2025."), "effective_date").as_deref(), Some("2025-05-05"));
    }
}

pub fn risk_rules(text: &str) -> Vec<Value> {
    let t = text.to_lowercase();
    let mut risks = vec![];
    let mut add = |sev: &str, title: &str, why: &str| risks.push(json!({"severity": sev, "title": title, "explanation": why}));
    if t.contains("unlimited liability") || (t.contains("liability") && !t.contains("limitation of liability") && !t.contains("limited to")) { add("high", "No clear limitation of liability", "No liability cap was found. Consider an approved limitation-of-liability clause."); }
    if t.contains("automatically renew") || t.contains("auto-renew") { add("medium", "Automatic renewal", "The contract renews automatically; make sure the notice deadline is tracked."); }
    if t.contains("indemnif") && !t.contains("mutual") { add("medium", "One-sided indemnity", "Indemnity obligations appear to be one-sided."); }
    if t.contains("terminate at any time") || t.contains("for convenience") { add("medium", "Termination for convenience", "A party may terminate without cause."); }
    if (t.contains("personal data") || t.contains("gdpr")) && !t.contains("data processing") { add("high", "Personal data without DPA", "Personal data is referenced but no data processing agreement (GDPR Art. 28) was found."); }
    if !t.contains("governed by") { add("low", "No governing law", "No governing-law clause was found."); }
    if !t.contains("confidential") { add("low", "No confidentiality clause", "No confidentiality obligations were found."); }
    if t.contains("exclusive") && !t.contains("non-exclusive") { add("medium", "Exclusivity", "Exclusivity terms restrict future options."); }
    risks
}

async fn list(State(st): State<AppState>, a: Auth, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let status = q.get("status").cloned().filter(|s| !s.is_empty());
    Ok(Json(sqlx::query_scalar(&list_sql("SELECT c.id, c.title, c.category, c.status, c.value, c.currency, c.effective_date, c.expiration_date, c.auto_renew, c.notice_period_days, c.risk_score,
        co.name AS counterparty, u.name AS owner_name, (c.expiration_date - make_interval(days => c.notice_period_days))::date AS notice_deadline,
        (SELECT count(*) FROM obligations o WHERE o.contract_id=c.id AND o.status<>'done') AS open_obligations
        FROM contracts c LEFT JOIN companies co ON co.id=c.counterparty_company_id LEFT JOIN users u ON u.id=c.owner_id WHERE c.org_id=$1 AND ($2::text IS NULL OR c.status=$2) ORDER BY c.expiration_date NULLS LAST")).bind(a.org_id).bind(status).fetch_one(&st.pool).await?))
}

fn date_opt(b: &Value, k: &str) -> AppResult<Option<NaiveDate>> { s(b, k).filter(|x| !x.is_empty()).map(|x| parse_date(&x).ok_or_else(|| AppError::BadRequest(format!("'{k}' must be a date")))).transpose() }

async fn create(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let company = s(&b, "counterparty_company_id").map(|c| parse_uuid(&c)).transpose()?;
    let id: Uuid = sqlx::query_scalar("INSERT INTO contracts (org_id, title, category, counterparty_company_id, owner_id, value, currency, effective_date, expiration_date, auto_renew, renewal_term_months, notice_period_days, document_id)
        VALUES ($1,$2,$3,(SELECT id FROM companies WHERE id=$4 AND org_id=$1),$5,$6::numeric,$7,$8,$9,$10,$11,$12,(SELECT id FROM documents WHERE id=$13 AND org_id=$1)) RETURNING id")
        .bind(a.org_id).bind(req_s(&b, "title")?).bind(s(&b, "category").unwrap_or_else(|| "Customer".into())).bind(company).bind(a.user_id)
        .bind(b.get("value").map(|v| v.as_str().map(String::from).unwrap_or(v.to_string())).unwrap_or_else(|| "0".into())).bind(s(&b, "currency").unwrap_or_else(|| "EUR".into()))
        .bind(date_opt(&b, "effective_date")?).bind(date_opt(&b, "expiration_date")?).bind(b.get("auto_renew").and_then(|x| x.as_bool()).unwrap_or(false))
        .bind(b.get("renewal_term_months").and_then(|x| x.as_i64()).unwrap_or(12) as i32).bind(b.get("notice_period_days").and_then(|x| x.as_i64()).unwrap_or(30) as i32)
        .bind(s(&b, "document_id").map(|d| parse_uuid(&d)).transpose()?).fetch_one(&st.pool).await?;
    schedule_renewal_reminder(&st, a.org_id, id).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id}))))
}

async fn schedule_renewal_reminder(st: &AppState, org: Uuid, id: Uuid) -> AppResult<()> {
    sqlx::query("DELETE FROM reminders WHERE org_id=$1 AND subject_id=$2 AND subject_type='contract_renewal' AND sent_at IS NULL").bind(org).bind(id).execute(&st.pool).await?;
    sqlx::query("INSERT INTO reminders (org_id, subject_type, subject_id, remind_at, message)
        SELECT org_id, 'contract_renewal', id, greatest(now(), (expiration_date - make_interval(days => notice_period_days + 30))::timestamptz), 'Renewal decision due: notice deadline is ' || (expiration_date - make_interval(days => notice_period_days))::date
        FROM contracts WHERE id=$1 AND org_id=$2 AND expiration_date IS NOT NULL").bind(id).bind(org).execute(&st.pool).await?;
    Ok(())
}

/// Import a contract from raw text (or an existing document) and extract terms.
async fn import(State(st): State<AppState>, a: Auth, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let (text, doc_id, title) = match s(&b, "document_id") {
        Some(d) => { let did = parse_uuid(&d)?; let doc = super::documents::load_doc(&st, a.org_id, did).await?; (crate::render::to_plain_text(&doc["content"], doc["variables"].as_object().unwrap_or(&Default::default())), Some(did), doc["title"].as_str().unwrap_or("Imported contract").to_string()) }
        None => (req_s(&b, "text")?, None, s(&b, "title").unwrap_or_else(|| "Imported contract".into())),
    };
    if text.len() > 2_000_000 { return Err(AppError::BadRequest("text too large".into())); }
    let ex = extract_terms(&text);
    let risks = risk_rules(&text);
    let score = risks.iter().map(|r| match r["severity"].as_str() { Some("high") => 30, Some("medium") => 15, _ => 5 }).sum::<i32>().min(100);
    let mut tx = st.pool.begin().await?;
    let id: Uuid = sqlx::query_scalar("INSERT INTO contracts (org_id, title, owner_id, document_id, source_text, status, risk_score, counterparty_company_id) VALUES ($1,$2,$3,$4,$5,'draft',$6,(SELECT id FROM companies WHERE id=$7 AND org_id=$1)) RETURNING id")
        .bind(a.org_id).bind(&title).bind(a.user_id).bind(doc_id).bind(&text).bind(score).bind(s(&b, "counterparty_company_id").map(|c| parse_uuid(&c)).transpose()?).fetch_one(&mut *tx).await?;
    for e in &ex {
        sqlx::query("INSERT INTO contract_extractions (org_id, contract_id, field, value, source_excerpt, source_offset, method) VALUES ($1,$2,$3,$4,$5,$6,'rules')")
            .bind(a.org_id).bind(id).bind(&e.field).bind(&e.value).bind(&e.excerpt).bind(e.offset as i32).execute(&mut *tx).await?;
    }
    audit::record(&mut tx, a.org_id, doc_id, &a.actor(), "contract.imported", json!({"contract": id, "extractions": ex.len(), "risk_score": score}), audit::Ctx { ip: None, ua: None }).await?;
    tx.commit().await?;
    Ok((StatusCode::CREATED, Json(json!({"id": id, "extractions": ex.iter().map(|e| json!({"field": e.field, "value": e.value, "excerpt": e.excerpt, "offset": e.offset})).collect::<Vec<_>>(), "risks": risks, "risk_score": score, "note": "Extracted values are suggestions. Confirm each one before it is applied."}))))
}

async fn get_one(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let v: Option<Value> = sqlx::query_scalar(&one_sql("SELECT c.*, co.name AS counterparty, u.name AS owner_name, (c.expiration_date - make_interval(days => c.notice_period_days))::date AS notice_deadline,
        (SELECT coalesce(json_agg(x ORDER BY x.source_offset),'[]') FROM (SELECT e.*, cu.name AS confirmed_by_name FROM contract_extractions e LEFT JOIN users cu ON cu.id=e.confirmed_by WHERE e.contract_id=c.id) x) AS extractions,
        (SELECT coalesce(json_agg(x ORDER BY x.due_date NULLS LAST),'[]') FROM (SELECT o.*, ou.name AS owner_name FROM obligations o LEFT JOIN users ou ON ou.id=o.owner_id WHERE o.contract_id=c.id) x) AS obligations,
        (SELECT coalesce(json_agg(x ORDER BY x.created_at),'[]') FROM contract_amendments x WHERE x.contract_id=c.id) AS amendments,
        (SELECT coalesce(json_agg(x ORDER BY x.remind_at),'[]') FROM reminders x WHERE x.subject_id=c.id AND x.org_id=c.org_id) AS reminders
        FROM contracts c LEFT JOIN companies co ON co.id=c.counterparty_company_id LEFT JOIN users u ON u.id=c.owner_id WHERE c.id=$1 AND c.org_id=$2")).bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let mut v = v.ok_or(AppError::NotFound)?;
    if let Some(t) = v.get("source_text").and_then(|t| t.as_str()) { v["risks"] = json!(risk_rules(t)); }
    Ok(Json(v))
}

async fn update(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let n = sqlx::query("UPDATE contracts SET title=coalesce($3,title), category=coalesce($4,category), status=coalesce($5,status), effective_date=coalesce($6,effective_date), expiration_date=coalesce($7,expiration_date),
        auto_renew=coalesce($8,auto_renew), notice_period_days=coalesce($9,notice_period_days), renewal_term_months=coalesce($10,renewal_term_months), value=coalesce($11::numeric,value), updated_at=now() WHERE id=$1 AND org_id=$2")
        .bind(id).bind(a.org_id).bind(s(&b, "title")).bind(s(&b, "category")).bind(s(&b, "status")).bind(date_opt(&b, "effective_date")?).bind(date_opt(&b, "expiration_date")?)
        .bind(b.get("auto_renew").and_then(|x| x.as_bool())).bind(b.get("notice_period_days").and_then(|x| x.as_i64()).map(|x| x as i32)).bind(b.get("renewal_term_months").and_then(|x| x.as_i64()).map(|x| x as i32))
        .bind(b.get("value").map(|v| v.as_str().map(String::from).unwrap_or(v.to_string()))).execute(&st.pool).await.map_err(|e| match e { sqlx::Error::Database(d) if d.is_check_violation() => AppError::BadRequest("invalid status".into()), o => o.into() })?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    schedule_renewal_reminder(&st, a.org_id, id).await?;
    Ok(Json(json!({"ok": true})))
}

/// Human confirmation of an extracted value: applies it to the contract record.
async fn confirm(State(st): State<AppState>, a: Auth, Path((id, eid)): Path<(Uuid, Uuid)>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let row: Option<(String, String)> = sqlx::query_as("SELECT field, value FROM contract_extractions WHERE id=$1 AND contract_id=$2 AND org_id=$3").bind(eid).bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let (field, extracted) = row.ok_or(AppError::NotFound)?;
    let value = s(&b, "value").unwrap_or(extracted);
    let mut tx = st.pool.begin().await?;
    match field.as_str() {
        "effective_date" | "expiration_date" => { let d = parse_date(&value).ok_or(AppError::BadRequest("invalid date".into()))?; sqlx::query(&format!("UPDATE contracts SET {field}=$3 WHERE id=$1 AND org_id=$2")).bind(id).bind(a.org_id).bind(d).execute(&mut *tx).await?; }
        "auto_renew" => { sqlx::query("UPDATE contracts SET auto_renew=$3 WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(value == "true").execute(&mut *tx).await?; }
        "notice_period_days" | "renewal_term_months" => { let n: i32 = value.parse().map_err(|_| AppError::BadRequest("invalid number".into()))?; sqlx::query(&format!("UPDATE contracts SET {field}=$3 WHERE id=$1 AND org_id=$2")).bind(id).bind(a.org_id).bind(n).execute(&mut *tx).await?; }
        "value" => { sqlx::query("UPDATE contracts SET value=$3::numeric WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(&value).execute(&mut *tx).await.map_err(|_| AppError::BadRequest("invalid amount".into()))?; }
        "currency" => { sqlx::query("UPDATE contracts SET currency=$3 WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(&value).execute(&mut *tx).await?; }
        "obligation" => { sqlx::query("INSERT INTO obligations (org_id, contract_id, description, owner_id) VALUES ($1,$2,$3,$4)").bind(a.org_id).bind(id).bind(&value).bind(a.user_id).execute(&mut *tx).await?; }
        _ => {}
    }
    sqlx::query("UPDATE contract_extractions SET value=$2, confirmed_by=$3, confirmed_at=now() WHERE id=$1").bind(eid).bind(&value).bind(a.user_id).execute(&mut *tx).await?;
    sqlx::query("UPDATE contracts SET status=CASE WHEN status='draft' AND expiration_date IS NOT NULL THEN 'active' ELSE status END, updated_at=now() WHERE id=$1").bind(id).execute(&mut *tx).await?;
    audit::record(&mut tx, a.org_id, None, &a.actor(), "contract.extraction_confirmed", json!({"contract": id, "field": field, "value": value}), audit::Ctx { ip: None, ua: None }).await?;
    tx.commit().await?;
    schedule_renewal_reminder(&st, a.org_id, id).await?;
    Ok(Json(json!({"field": field, "value": value, "confirmed": true})))
}

async fn add_obligation(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let owner = s(&b, "owner_id").map(|o| parse_uuid(&o)).transpose()?.unwrap_or(a.user_id);
    let oid: Option<Uuid> = sqlx::query_scalar("INSERT INTO obligations (org_id, contract_id, description, owner_id, due_date) SELECT $1, c.id, $3, (SELECT user_id FROM memberships WHERE org_id=$1 AND user_id=$4), $5 FROM contracts c WHERE c.id=$2 AND c.org_id=$1 RETURNING id")
        .bind(a.org_id).bind(id).bind(req_s(&b, "description")?).bind(owner).bind(date_opt(&b, "due_date")?).fetch_optional(&st.pool).await?;
    let oid = oid.ok_or(AppError::NotFound)?;
    if let Some(d) = date_opt(&b, "due_date")? { sqlx::query("INSERT INTO reminders (org_id, subject_type, subject_id, remind_at, message) VALUES ($1,'obligation',$2,($3::date - 7)::timestamptz,$4)").bind(a.org_id).bind(oid).bind(d).bind(format!("Obligation due {d}: {}", req_s(&b, "description")?)).execute(&st.pool).await?; }
    Ok((StatusCode::CREATED, Json(json!({"id": oid}))))
}

async fn update_obligation(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<Json<Value>> {
    a.require("write")?;
    let n = sqlx::query("UPDATE obligations SET status=coalesce($3,status), due_date=coalesce($4,due_date) WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(s(&b, "status")).bind(date_opt(&b, "due_date")?).execute(&st.pool).await
        .map_err(|_| AppError::BadRequest("invalid status".into()))?.rows_affected();
    if n == 0 { return Err(AppError::NotFound); }
    Ok(Json(json!({"ok": true})))
}

async fn add_amendment(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let changes = b.get("changes").cloned().unwrap_or(json!({}));
    let mut tx = st.pool.begin().await?;
    let before: Option<Value> = sqlx::query_scalar("SELECT row_to_json(c)::jsonb - 'source_text' FROM contracts c WHERE id=$1 AND org_id=$2 FOR UPDATE").bind(id).bind(a.org_id).fetch_optional(&mut *tx).await?;
    let before = before.ok_or(AppError::NotFound)?;
    if let Some(d) = changes.get("expiration_date").and_then(|x| x.as_str()) { sqlx::query("UPDATE contracts SET expiration_date=$3 WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(parse_date(d).ok_or(AppError::BadRequest("invalid expiration_date".into()))?).execute(&mut *tx).await?; }
    if let Some(v) = changes.get("value") { sqlx::query("UPDATE contracts SET value=$3::numeric WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(v.as_str().map(String::from).unwrap_or(v.to_string())).execute(&mut *tx).await.map_err(|_| AppError::BadRequest("invalid value".into()))?; }
    if let Some(n) = changes.get("notice_period_days").and_then(|x| x.as_i64()) { sqlx::query("UPDATE contracts SET notice_period_days=$3 WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(n as i32).execute(&mut *tx).await?; }
    if let Some(ar) = changes.get("auto_renew").and_then(|x| x.as_bool()) { sqlx::query("UPDATE contracts SET auto_renew=$3 WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).bind(ar).execute(&mut *tx).await?; }
    let mut recorded = changes.clone();
    recorded["_before"] = json!({"expiration_date": before["expiration_date"], "value": before["value"], "notice_period_days": before["notice_period_days"], "auto_renew": before["auto_renew"]});
    let aid: Uuid = sqlx::query_scalar("INSERT INTO contract_amendments (org_id, contract_id, summary, changes, effective_date, created_by) VALUES ($1,$2,$3,$4,$5,$6) RETURNING id")
        .bind(a.org_id).bind(id).bind(req_s(&b, "summary")?).bind(&recorded).bind(date_opt(&b, "effective_date")?).bind(a.user_id).fetch_one(&mut *tx).await?;
    sqlx::query("UPDATE contracts SET updated_at=now() WHERE id=$1").bind(id).execute(&mut *tx).await?;
    audit::record(&mut tx, a.org_id, None, &a.actor(), "contract.amended", json!({"contract": id, "amendment": aid, "changes": recorded}), audit::Ctx { ip: None, ua: None }).await?;
    tx.commit().await?;
    schedule_renewal_reminder(&st, a.org_id, id).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": aid}))))
}

async fn add_reminder(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>, Json(b): Json<Value>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let at: chrono::DateTime<chrono::Utc> = req_s(&b, "remind_at")?.parse().map_err(|_| AppError::BadRequest("remind_at must be RFC 3339".into()))?;
    let rid: Option<Uuid> = sqlx::query_scalar("INSERT INTO reminders (org_id, subject_type, subject_id, remind_at, message) SELECT $1,'contract',id,$3,$4 FROM contracts WHERE id=$2 AND org_id=$1 RETURNING id")
        .bind(a.org_id).bind(id).bind(at).bind(req_s(&b, "message")?).fetch_optional(&st.pool).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": rid.ok_or(AppError::NotFound)?}))))
}

async fn risk_review(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let text: Option<Option<String>> = sqlx::query_scalar("SELECT source_text FROM contracts WHERE id=$1 AND org_id=$2").bind(id).bind(a.org_id).fetch_optional(&st.pool).await?;
    let text = text.ok_or(AppError::NotFound)?.unwrap_or_default();
    let risks = risk_rules(&text);
    let approved: Value = sqlx::query_scalar(&list_sql("SELECT id, name FROM content_blocks WHERE org_id=$1 AND kind='clause' AND approved")).bind(a.org_id).fetch_one(&st.pool).await?;
    Ok(Json(json!({"risks": risks, "approved_replacement_clauses": approved, "disclaimer": "Automated review highlights potential issues only and is not legal advice."})))
}

async fn renew(State(st): State<AppState>, a: Auth, Path(id): Path<Uuid>) -> AppResult<(StatusCode, Json<Value>)> {
    a.require("write")?;
    let nid = create_renewal(&st, a.org_id, id, &a.actor()).await?;
    Ok((StatusCode::CREATED, Json(json!({"id": nid}))))
}

pub async fn create_renewal(st: &AppState, org: Uuid, id: Uuid, actor: &str) -> AppResult<Uuid> {
    let mut tx = st.pool.begin().await?;
    let nid: Option<Uuid> = sqlx::query_scalar("INSERT INTO contracts (org_id, title, category, counterparty_company_id, owner_id, value, currency, effective_date, expiration_date, auto_renew, renewal_term_months, notice_period_days, status)
        SELECT org_id, title || ' (renewal)', category, counterparty_company_id, owner_id, value, currency, expiration_date + 1, (expiration_date + make_interval(months => renewal_term_months))::date, auto_renew, renewal_term_months, notice_period_days, 'active'
        FROM contracts WHERE id=$1 AND org_id=$2 AND expiration_date IS NOT NULL AND status NOT IN ('renewed','terminated') RETURNING id").bind(id).bind(org).fetch_optional(&mut *tx).await?;
    let nid = nid.ok_or(AppError::Conflict("contract cannot be renewed (no expiration date, or already renewed/terminated)".into()))?;
    sqlx::query("UPDATE contracts SET status='renewed', updated_at=now() WHERE id=$1").bind(id).execute(&mut *tx).await?;
    audit::record(&mut tx, org, None, actor, "contract.renewed", json!({"from": id, "to": nid}), audit::Ctx { ip: None, ua: None }).await?;
    tx.commit().await?;
    schedule_renewal_reminder(st, org, nid).await?;
    Ok(nid)
}

/// Renewal pipeline: contracts expiring within `days` (default 180), with notice deadlines.
async fn renewals(State(st): State<AppState>, a: Auth, Query(q): Query<HashMap<String, String>>) -> AppResult<Json<Value>> {
    a.require("read")?;
    let days: i32 = q.get("days").and_then(|d| d.parse().ok()).unwrap_or(180);
    let items: Value = sqlx::query_scalar(&list_sql("SELECT c.id, c.title, co.name AS counterparty, c.value, c.currency, c.expiration_date, c.auto_renew, c.notice_period_days,
        (c.expiration_date - make_interval(days => c.notice_period_days))::date AS notice_deadline, (c.expiration_date - current_date) AS days_to_expiry,
        CASE WHEN (c.expiration_date - make_interval(days => c.notice_period_days))::date < current_date THEN 'notice_passed' WHEN c.expiration_date - current_date <= 30 THEN 'urgent' ELSE 'upcoming' END AS bucket
        FROM contracts c LEFT JOIN companies co ON co.id=c.counterparty_company_id WHERE c.org_id=$1 AND c.status IN ('active','expiring') AND c.expiration_date BETWEEN current_date AND current_date + $2 ORDER BY c.expiration_date")).bind(a.org_id).bind(days).fetch_one(&st.pool).await?;
    let summary: Value = sqlx::query_scalar(&one_sql("SELECT count(*) AS contracts, coalesce(sum(value),0) AS value_at_stake, count(*) FILTER (WHERE auto_renew) AS auto_renewing FROM contracts WHERE org_id=$1 AND status IN ('active','expiring') AND expiration_date BETWEEN current_date AND current_date + $2")).bind(a.org_id).bind(days).fetch_one(&st.pool).await?;
    Ok(Json(json!({"window_days": days, "summary": summary, "items": items})))
}

#[cfg(test)]
mod tests {
    use super::*;
    const SAMPLE: &str = "This Master Services Agreement is effective as of 1 March 2025 between Acme Ltd and Globex GmbH. The initial term of two (2) years. Thereafter the Agreement shall automatically renew for successive periods of one (1) year unless either party gives at least ninety (90) days' prior written notice. The Customer shall pay fees of €48,000.00 per year. Supplier shall deliver monthly service reports to the Customer. This Agreement is governed by the laws of Ireland.";
    fn get<'a>(e: &'a [Extraction], f: &str) -> Option<&'a Extraction> { e.iter().find(|x| x.field == f) }
    #[test] fn effective() { assert_eq!(get(&extract_terms(SAMPLE), "effective_date").unwrap().value, "2025-03-01"); }
    #[test] fn term_and_derived_expiry() { let e = extract_terms(SAMPLE); assert_eq!(get(&e, "term_months").unwrap().value, "24"); assert_eq!(get(&e, "expiration_date").unwrap().value, "2027-02-28"); }
    #[test] fn auto_renew() { let e = extract_terms(SAMPLE); assert_eq!(get(&e, "auto_renew").unwrap().value, "true"); assert_eq!(get(&e, "renewal_term_months").unwrap().value, "12"); }
    #[test] fn notice() { assert_eq!(get(&extract_terms(SAMPLE), "notice_period_days").unwrap().value, "90"); }
    #[test] fn law() { assert_eq!(get(&extract_terms(SAMPLE), "governing_law").unwrap().value, "Ireland"); }
    #[test] fn value() { let e = extract_terms(SAMPLE); assert_eq!(get(&e, "value").unwrap().value, "48000.00"); assert_eq!(get(&e, "currency").unwrap().value, "EUR"); }
    #[test] fn obligations() { assert!(extract_terms(SAMPLE).iter().any(|x| x.field == "obligation" && x.value.contains("monthly service reports"))); }
    #[test] fn excerpts_reference_source() { for e in extract_terms(SAMPLE) { if !e.excerpt.starts_with("Derived") { assert!(e.offset < SAMPLE.len()); } } }
    #[test] fn explicit_expiry() { let e = extract_terms("Effective on 2024-01-15. This agreement expires on 31/12/2026."); assert_eq!(get(&e, "expiration_date").unwrap().value, "2026-12-31"); }
    #[test] fn dates() { assert_eq!(parse_date("March 5th, 2025"), NaiveDate::from_ymd_opt(2025, 3, 5)); assert_eq!(parse_date("05/03/2025"), NaiveDate::from_ymd_opt(2025, 3, 5)); assert_eq!(parse_date("1st of June 2026"), NaiveDate::from_ymd_opt(2026, 6, 1)); assert!(parse_date("someday").is_none()); }
    #[test] fn months_add_clamps() { assert_eq!(add_months(NaiveDate::from_ymd_opt(2025, 1, 31).unwrap(), 1), NaiveDate::from_ymd_opt(2025, 2, 28).unwrap()); assert_eq!(add_months(NaiveDate::from_ymd_opt(2024, 11, 15).unwrap(), 3), NaiveDate::from_ymd_opt(2025, 2, 15).unwrap()); }
    #[test] fn risks() { let r = risk_rules(SAMPLE); assert!(r.iter().any(|x| x["title"] == "Automatic renewal")); assert!(r.iter().any(|x| x["title"] == "No confidentiality clause")); }
    #[test] fn risk_gdpr() { assert!(risk_rules("The supplier processes personal data. governed by the laws of France. confidential").iter().any(|x| x["severity"] == "high" && x["title"].as_str().unwrap().contains("DPA"))); }
    #[test] fn empty_text() { assert!(extract_terms("").is_empty()); }
}
