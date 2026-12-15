//! Sample workspace: a realistic, clearly labelled starter data set for new organisations, so
//! the first login shows a filled editor, quotes, contracts, a form and a workflow instead of
//! empty states. Every row is flagged `is_sample` (onboarding progress ignores them) and the
//! owner can remove the whole set with `DELETE /onboarding/sample-data`. Quote totals are
//! computed by the CPQ engine, never hard-coded. Companies use example.* domains so no real
//! business is implied and no email can be sent to a real recipient.
use serde_json::{json, Value};
use sqlx::{PgPool, Postgres, Transaction};
use uuid::Uuid;

use crate::cpq;

fn t(s: &str) -> Value { json!({"type": "text", "text": s}) }
fn b(s: &str) -> Value { json!({"type": "text", "text": s, "marks": [{"type": "bold"}]}) }
fn p(parts: Vec<Value>) -> Value { json!({"type": "paragraph", "content": parts}) }
fn h(level: u8, s: &str) -> Value { json!({"type": "heading", "attrs": {"level": level}, "content": [t(s)]}) }
fn var(name: &str) -> Value { json!({"type": "variable", "attrs": {"name": name}}) }
fn bullets(items: &[&str]) -> Value { json!({"type": "bulletList", "content": items.iter().map(|i| json!({"type": "listItem", "content": [p(vec![t(i)])]})).collect::<Vec<_>>()}) }

/// The sample proposal: exercises every major editor block so a new user sees what is possible.
pub fn proposal_content(pricing_rows: Value, total: &str) -> Value {
    json!({"type": "doc", "content": [
        {"type": "coverPage", "attrs": {"background": "#f6f3ec"}, "content": [
            h(1, "Customer onboarding platform proposal"),
            p(vec![t("Prepared for "), var("client.company"), t(" by "), var("sender.company")]),
            p(vec![t("Date: "), var("date"), t(" · Valid for 30 days")]),
        ]},
        {"type": "pageBreak"},
        {"type": "tableOfContentsBlock"},
        h(2, "1. Executive summary"),
        p(vec![var("client.company"), t(" wants to cut new-customer onboarding from three weeks to five days while keeping a full audit trail for its finance and compliance teams. This proposal covers the platform licence, a fixed-price onboarding project and premium support.")]),
        {"type": "blockquote", "content": [p(vec![t("“We need one place where sales, legal and finance see the same version of every agreement.” — discovery workshop notes")])]},
        h(2, "2. Scope of work"),
        h(3, "2.1 Included"),
        bullets(&["Platform licence for 25 users with SSO", "Data migration of up to 2,000 historical agreements", "Two training days (admin and end-user)", "Integration with your CRM and accounting system"]),
        h(3, "2.2 Timeline"),
        {"type": "table", "content": [
            {"type": "tableRow", "content": [
                {"type": "tableHeader", "content": [p(vec![t("Phase")])]}, {"type": "tableHeader", "content": [p(vec![t("Weeks")])]}, {"type": "tableHeader", "content": [p(vec![t("Outcome")])]}]},
            {"type": "tableRow", "content": [
                {"type": "tableCell", "content": [p(vec![t("Discovery")])]}, {"type": "tableCell", "content": [p(vec![t("1–2")])]}, {"type": "tableCell", "content": [p(vec![t("Signed-off requirements")])]}]},
            {"type": "tableRow", "content": [
                {"type": "tableCell", "content": [p(vec![t("Configuration & migration")])]}, {"type": "tableCell", "content": [p(vec![t("3–6")])]}, {"type": "tableCell", "content": [p(vec![t("Templates, workflows, data imported")])]}]},
            {"type": "tableRow", "content": [
                {"type": "tableCell", "content": [p(vec![t("Training & go-live")])]}, {"type": "tableCell", "content": [p(vec![t("7–8")])]}, {"type": "tableCell", "content": [p(vec![t("Teams live, hypercare")])]}]},
        ]},
        {"type": "columns", "content": [
            {"type": "column", "content": [h(3, "Your team"), bullets(&["Project sponsor", "CRM administrator", "Finance contact"])]},
            {"type": "column", "content": [h(3, "Our team"), bullets(&["Delivery lead", "Solutions engineer", "Customer success manager"])]},
        ]},
        h(2, "3. Investment"),
        p(vec![t("Prices are calculated by the pricing engine from your price book. Totals exclude VAT unless stated.")]),
        {"type": "pricingTable", "attrs": {"rows": pricing_rows, "total": total}},
        {"type": "details", "attrs": {"open": false}, "content": [
            {"type": "detailsSummary", "content": [t("How is the annual uplift calculated?")]},
            {"type": "detailsContent", "content": [p(vec![t("Recurring fees rise by the agreed uplift on each anniversary of the start date. One-time services are not uplifted.")])]},
        ]},
        {"type": "blockMath", "attrs": {"latex": "\\text{Year}_n = \\text{Year}_1 \\times (1 + u)^{n-1}"}},
        h(2, "4. Terms"),
        bullets(&["Payment within 30 days of invoice", "12-month initial term, renewing annually unless cancelled with 60 days' notice", "Liability capped at the fees paid in the previous 12 months"]),
        {"type": "conditional", "attrs": {"variable": "include_case_study", "equals": "yes"}, "content": [
            h(3, "Case study"),
            p(vec![t("A 40-person logistics firm moved from email attachments to signed digital proposals and cut its average time-to-signature from 9 days to 2.")]),
        ]},
        {"type": "approvalBlock", "attrs": {"approver": "Sales manager"}},
        h(2, "5. Acceptance"),
        p(vec![t("By signing, "), var("client.company"), t(" accepts this proposal and the terms above.")]),
        {"type": "formField", "attrs": {"label": "Purchase order number", "kind": "text", "role": "Client", "required": false}},
        {"type": "formField", "attrs": {"label": "Preferred start date", "kind": "date", "role": "Client", "required": true}},
        {"type": "signatureField", "attrs": {"role": "Client", "required": true}},
        {"type": "paymentBlock"},
    ]})
}

fn nda_content() -> Value {
    json!({"type": "doc", "content": [
        h(1, "Mutual non-disclosure agreement"),
        p(vec![t("This agreement is made on "), var("date"), t(" between "), var("sender.company"), t(" and "), var("client.company"), t(".")]),
        h(2, "1. Confidential information"),
        p(vec![t("Each party may disclose information that is marked confidential or that a reasonable person would understand to be confidential.")]),
        h(2, "2. Obligations"),
        bullets(&["Use confidential information only to evaluate the proposed business relationship", "Protect it with at least reasonable care", "Return or destroy it on request"]),
        h(2, "3. Term"),
        p(vec![t("These obligations last for "), b("two years"), t(" from the date of this agreement.")]),
        h(2, "4. Governing law"),
        p(vec![t("This agreement is governed by the laws of Ireland.")]),
        {"type": "signatureField", "attrs": {"role": "Sender", "required": true}},
        {"type": "signatureField", "attrs": {"role": "Client", "required": true}},
    ]})
}

/// Create the sample data set for `org` (idempotent: does nothing if it already exists).
pub async fn create(tx: &mut Transaction<'_, Postgres>, org: Uuid, owner: Uuid, org_name: &str) -> anyhow::Result<bool> {
    let existing: bool = sqlx::query_scalar("SELECT sample_data_at IS NOT NULL FROM organizations WHERE id=$1").bind(org).fetch_one(&mut **tx).await?;
    if existing { return Ok(false); }
    let companies = [("Brightwater Analytics (sample)", "brightwater.example", "Software", "IE"), ("Harbour & Finch Logistics (sample)", "harbourfinch.example", "Logistics", "GB"), ("Ostara Health Clinics (sample)", "ostara.example", "Healthcare", "IE")];
    let people = [("Niamh", "Kelly", "Head of Operations"), ("Tom", "Ashworth", "Finance Director"), ("Dr. Maeve", "Collins", "Practice Manager")];
    let mut cids = vec![]; let mut pids = vec![];
    for (i, (n, d, ind, c)) in companies.iter().enumerate() {
        let cid: Uuid = sqlx::query_scalar("INSERT INTO companies (org_id, name, domain, industry, country, owner_id, is_sample) VALUES ($1,$2,$3,$4,$5,$6,true) RETURNING id").bind(org).bind(n).bind(d).bind(ind).bind(c).bind(owner).fetch_one(&mut **tx).await?;
        let (f, l, title) = people[i];
        let email = format!("{}.{}@{}", f.to_lowercase().replace("dr. ", ""), l.to_lowercase(), d);
        let pid: Uuid = sqlx::query_scalar("INSERT INTO contacts (org_id, company_id, first_name, last_name, email, title, is_sample) VALUES ($1,$2,$3,$4,$5,$6,true) RETURNING id").bind(org).bind(cid).bind(f).bind(l).bind(email).bind(title).fetch_one(&mut **tx).await?;
        cids.push(cid); pids.push(pid);
    }
    let book: Option<Uuid> = sqlx::query_scalar("SELECT id FROM price_books WHERE org_id=$1 AND is_default").bind(org).fetch_optional(&mut **tx).await?;
    let book = match book { Some(b) => b, None => sqlx::query_scalar("INSERT INTO price_books (org_id, name, currency, is_default) VALUES ($1,'Standard EUR','EUR',true) RETURNING id").bind(org).fetch_one(&mut **tx).await? };
    let products = [
        ("SMP-LIC", "Platform licence (per user / month)", "Software", "recurring", 1, "39.00", "5.00"),
        ("SMP-ONB", "Onboarding project (fixed price)", "Services", "one_time", 1, "3500.00", "1400.00"),
        ("SMP-TRN", "Training day", "Services", "one_time", 1, "950.00", "380.00"),
        ("SMP-SUP", "Premium support (annual)", "Support", "recurring", 12, "2400.00", "700.00"),
    ];
    for (sku, name, cat, ct, period, price, cost) in products {
        let pid: Option<Uuid> = sqlx::query_scalar("INSERT INTO products (org_id, sku, name, category, charge_type, billing_period_months, pricing_model, unit_cost, tax_rate, is_sample) VALUES ($1,$2,$3,$4,$5,$6,'flat',$7::numeric,0.23,true) ON CONFLICT DO NOTHING RETURNING id")
            .bind(org).bind(sku).bind(name).bind(cat).bind(ct).bind(period).bind(cost).fetch_optional(&mut **tx).await?;
        if let Some(pid) = pid { sqlx::query("INSERT INTO price_book_entries (org_id, price_book_id, product_id, unit_price, tiers) VALUES ($1,$2,$3,$4::numeric,'[]')").bind(org).bind(book).bind(pid).bind(price).execute(&mut **tx).await?; }
    }
    // Quote priced by the engine
    let input: cpq::QuoteInput = serde_json::from_value(json!({"currency": "EUR", "term_months": 12, "annual_uplift_pct": "3",
        "policy": {"max_discount_pct": "20", "min_margin_pct": "30", "approval_threshold": "100000"},
        "lines": [
            {"sku": "SMP-LIC", "name": "Platform licence (per user / month)", "charge_type": "recurring", "unit_price": "39.00", "quantity": "25", "unit_cost": "5.00", "tax_rate": "0.23", "discount": {"percent": "10"}},
            {"sku": "SMP-ONB", "name": "Onboarding project (fixed price)", "charge_type": "one_time", "unit_price": "3500.00", "quantity": "1", "unit_cost": "1400.00", "tax_rate": "0.23"},
            {"sku": "SMP-TRN", "name": "Training day", "charge_type": "one_time", "unit_price": "950.00", "quantity": "2", "unit_cost": "380.00", "tax_rate": "0.23"},
            {"sku": "SMP-SUP", "name": "Premium support (annual)", "charge_type": "recurring", "unit_price": "2400.00", "quantity": "1", "unit_cost": "700.00", "tax_rate": "0.23", "optional": true, "selected": true}]}))?;
    let totals = cpq::calculate(&input).map_err(|e| anyhow::anyhow!(e))?;
    let number = format!("Q-SAMPLE-{}", &org.simple().to_string()[..6].to_uppercase());
    let qid: Uuid = sqlx::query_scalar("INSERT INTO quotes (org_id, number, company_id, contact_id, owner_id, currency, status, input, totals, approval_reasons, is_sample) VALUES ($1,$2,$3,$4,$5,'EUR','draft',$6,$7,$8,true) RETURNING id")
        .bind(org).bind(&number).bind(cids[0]).bind(pids[0]).bind(owner).bind(serde_json::to_value(&input)?).bind(serde_json::to_value(&totals)?).bind(&totals.approval_reasons).fetch_one(&mut **tx).await?;
    let tv = serde_json::to_value(&totals)?;
    // pricing table rows as the renderer expects them: [item, qty, unit price, amount] from the engine's output
    let sv = |v: &Value| v.as_str().map(String::from).unwrap_or_else(|| v.to_string());
    let rows: Vec<Value> = tv["lines"].as_array().cloned().unwrap_or_default().iter().map(|l| json!([sv(&l["name"]), sv(&l["quantity"]), format!("€{}", sv(&l["effective_unit_price"])), format!("€{}", sv(&l["net_ex_tax"]))])).collect();
    let total = format!("€{} incl. VAT", sv(&tv["total"]));
    let vars = json!({"client.company": companies[0].0.trim_end_matches(" (sample)"), "client.name": "Niamh Kelly", "sender.company": org_name, "sender.name": "", "date": chrono::Utc::now().format("%-d %B %Y").to_string(), "include_case_study": "yes"});
    let docs = [("Sample proposal – Brightwater Analytics", proposal_content(json!(rows), &total), vec!["sample".to_string(), "proposal".to_string()], json!({"quote_id": qid})),
                ("Sample NDA – Harbour & Finch Logistics", nda_content(), vec!["sample".to_string(), "nda".to_string()], json!({}))];
    for (title, content, tags, ext) in docs {
        let hash = crate::routes::documents::content_hash(&content, &vars);
        let did: Uuid = sqlx::query_scalar("INSERT INTO documents (org_id, owner_id, title, kind, status, content, variables, tags, search, external_ref, is_sample) VALUES ($1,$2,$3,'document','draft',$4,$5,$6, to_tsvector('simple',$3),$7,true) RETURNING id")
            .bind(org).bind(owner).bind(title).bind(&content).bind(&vars).bind(&tags).bind(&ext).fetch_one(&mut **tx).await?;
        sqlx::query("INSERT INTO document_versions (org_id, document_id, revision, content, variables, content_hash, author_id, immutable) VALUES ($1,$2,1,$3,$4,$5,$6,false)").bind(org).bind(did).bind(&content).bind(&vars).bind(&hash).bind(owner).execute(&mut **tx).await?;
    }
    // Contract with obligations and a renewal date, for the CLM views
    let kid: Uuid = sqlx::query_scalar("INSERT INTO contracts (org_id, title, counterparty_company_id, owner_id, value, effective_date, expiration_date, auto_renew, notice_period_days, status, risk_score, is_sample) VALUES ($1,'Sample services agreement – Ostara Health Clinics',$2,$3,24000,current_date - 300, current_date + 65, true, 60, 'active', 20, true) RETURNING id")
        .bind(org).bind(cids[2]).bind(owner).fetch_one(&mut **tx).await?;
    for (d, days) in [("Quarterly service review", 21), ("Send renewal notice decision (60-day notice period)", 5)] {
        sqlx::query("INSERT INTO obligations (org_id, contract_id, description, owner_id, due_date) VALUES ($1,$2,$3,$4, current_date + $5)").bind(org).bind(kid).bind(d).bind(owner).bind(days).execute(&mut **tx).await?;
    }
    for (n, txt) in [("Payment terms (sample)", "Invoices are payable within 30 days of the invoice date. Late payments may incur interest under the European Communities (Late Payment in Commercial Transactions) Regulations."),
                     ("About us (sample)", "We help growing teams quote, negotiate, sign and invoice from one place. Replace this text with your own company introduction.")] {
        sqlx::query("INSERT INTO content_blocks (org_id, name, kind, content, approved, risk_level, is_sample) VALUES ($1,$2,'section',$3,true,'standard',true)").bind(org).bind(n)
            .bind(json!({"type": "doc", "content": [h(3, n.trim_end_matches(" (sample)")), p(vec![t(txt)])]})).execute(&mut **tx).await?;
    }
    sqlx::query("INSERT INTO forms (org_id, name, schema, public_slug, is_public, is_sample) VALUES ($1,'Request a quote (sample)',$2,$3,false,true)").bind(org)
        .bind(json!({"fields": [{"key": "name", "label": "Full name", "type": "text", "required": true}, {"key": "email", "label": "Work email", "type": "email", "required": true},
            {"key": "company", "label": "Company", "type": "text", "required": true}, {"key": "users", "label": "Number of users", "type": "number"},
            {"key": "need", "label": "What do you need?", "type": "select", "options": ["Proposals", "E-signature", "Contracts"]}, {"key": "notes", "label": "Anything else?", "type": "textarea", "show_if": {"field": "need", "equals": "Contracts"}}]}))
        .bind(format!("sample-{}", &org.simple().to_string()[..12])).execute(&mut **tx).await?;
    sqlx::query("INSERT INTO workflows (org_id, name, trigger, definition, active, is_sample) VALUES ($1,'Remind and notify on unsigned proposals (sample)','document.sent',$2,false,true)").bind(org)
        .bind(json!({"start": "wait", "steps": [{"id": "wait", "type": "delay", "config": {"seconds": 259200}, "next": "check"},
            {"id": "check", "type": "condition", "config": {"field": "document.status", "op": "neq", "value": "completed"}, "on_true": "remind", "on_false": "done"},
            {"id": "remind", "type": "send_reminder", "config": {}, "next": "done"}, {"id": "done", "type": "create_task", "config": {"title": "Follow up with the client"}}]})).execute(&mut **tx).await?;
    sqlx::query("UPDATE organizations SET sample_data_at=now() WHERE id=$1").bind(org).execute(&mut **tx).await?;
    Ok(true)
}

/// Remove the sample set. Documents are soft-deleted (like any deletion in the app); everything
/// else flagged `is_sample` is deleted when nothing real references it. Returns counts.
pub async fn remove(pool: &PgPool, org: Uuid) -> anyhow::Result<Value> {
    let mut tx = pool.begin().await?;
    let docs = sqlx::query("UPDATE documents SET deleted_at=now() WHERE org_id=$1 AND is_sample AND deleted_at IS NULL").bind(org).execute(&mut *tx).await?.rows_affected();
    // a sample record the user has since used (e.g. a real document on a sample quote) is kept
    let quotes = sqlx::query("DELETE FROM quotes q WHERE q.org_id=$1 AND q.is_sample AND NOT EXISTS (SELECT 1 FROM documents d WHERE d.external_ref->>'quote_id'=q.id::text AND NOT d.is_sample) AND NOT EXISTS (SELECT 1 FROM payments x WHERE x.quote_id=q.id) AND NOT EXISTS (SELECT 1 FROM quotes c WHERE c.parent_quote_id=q.id) AND NOT EXISTS (SELECT 1 FROM approvals a WHERE a.subject_id=q.id)").bind(org).execute(&mut *tx).await?.rows_affected();
    let contracts = sqlx::query("DELETE FROM contracts WHERE org_id=$1 AND is_sample").bind(org).execute(&mut *tx).await?.rows_affected();
    let blocks = sqlx::query("DELETE FROM content_blocks WHERE org_id=$1 AND is_sample").bind(org).execute(&mut *tx).await?.rows_affected();
    let forms = sqlx::query("DELETE FROM forms f WHERE f.org_id=$1 AND f.is_sample AND NOT EXISTS (SELECT 1 FROM form_submissions s WHERE s.form_id=f.id)").bind(org).execute(&mut *tx).await?.rows_affected();
    let workflows = sqlx::query("DELETE FROM workflows w WHERE w.org_id=$1 AND w.is_sample AND NOT EXISTS (SELECT 1 FROM workflow_runs r WHERE r.workflow_id=w.id)").bind(org).execute(&mut *tx).await?.rows_affected();
    sqlx::query("UPDATE recipients SET contact_id=NULL WHERE contact_id IN (SELECT id FROM contacts WHERE org_id=$1 AND is_sample)").bind(org).execute(&mut *tx).await?;
    let contacts = sqlx::query("DELETE FROM contacts c WHERE c.org_id=$1 AND c.is_sample AND NOT EXISTS (SELECT 1 FROM quotes q WHERE q.contact_id=c.id)").bind(org).execute(&mut *tx).await?.rows_affected();
    let companies = sqlx::query("DELETE FROM companies c WHERE c.org_id=$1 AND c.is_sample AND NOT EXISTS (SELECT 1 FROM quotes q WHERE q.company_id=c.id) AND NOT EXISTS (SELECT 1 FROM contracts k WHERE k.counterparty_company_id=c.id) AND NOT EXISTS (SELECT 1 FROM contacts x WHERE x.company_id=c.id)").bind(org).execute(&mut *tx).await?.rows_affected();
    let products = sqlx::query("DELETE FROM products p WHERE p.org_id=$1 AND p.is_sample AND NOT EXISTS (SELECT 1 FROM quotes q WHERE NOT q.is_sample AND q.org_id=$1 AND q.input::text LIKE '%' || p.sku || '%')").bind(org).execute(&mut *tx).await?.rows_affected();
    tx.commit().await?;
    Ok(json!({"documents": docs, "quotes": quotes, "contracts": contracts, "content_blocks": blocks, "forms": forms, "workflows": workflows, "contacts": contacts, "companies": companies, "products": products}))
}
