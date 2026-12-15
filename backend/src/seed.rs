//! Seed data: global starter templates, demo tenants, and synthetic scale datasets.
use crate::{cpq, security, templates_seed};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

pub async fn seed_templates(pool: &PgPool) -> anyhow::Result<usize> {
    let mut n = 0;
    for t in templates_seed::all() {
        let exists: Option<Uuid> = sqlx::query_scalar("SELECT id FROM templates WHERE org_id IS NULL AND name=$1").bind(t.name).fetch_optional(pool).await?;
        if exists.is_some() { continue; }
        let vars = crate::render::extract_variables(&t.content);
        sqlx::query("INSERT INTO templates (org_id, name, category, description, is_legal, content, variables, requires_approval) VALUES (NULL,$1,$2,$3,$4,$5,$6,$7)")
            .bind(t.name).bind(t.category).bind(t.description).bind(t.legal).bind(&t.content).bind(&vars).bind(t.approval).execute(pool).await?;
        n += 1;
    }
    Ok(n)
}

async fn user(pool: &PgPool, email: &str, name: &str, pw: &str, platform: bool) -> anyhow::Result<Uuid> {
    if let Some(id) = sqlx::query_scalar::<_, Uuid>("SELECT id FROM users WHERE email=$1").bind(email).fetch_optional(pool).await? { return Ok(id); }
    Ok(sqlx::query_scalar("INSERT INTO users (email, name, password_hash, is_platform_admin) VALUES ($1,$2,$3,$4) RETURNING id").bind(email).bind(name).bind(security::hash_password(pw)?).bind(platform).fetch_one(pool).await?)
}

async fn org(pool: &PgPool, name: &str, slug: &str, plan: &str, color: &str) -> anyhow::Result<(Uuid, bool)> {
    if let Some(id) = sqlx::query_scalar::<_, Uuid>("SELECT id FROM organizations WHERE slug=$1").bind(slug).fetch_optional(pool).await? { return Ok((id, false)); }
    let id: Uuid = sqlx::query_scalar("INSERT INTO organizations (name, slug, plan_id, brand_color) VALUES ($1,$2,$3,$4) RETURNING id").bind(name).bind(slug).bind(plan).bind(color).fetch_one(pool).await?;
    sqlx::query("INSERT INTO workspaces (org_id, name) VALUES ($1,'General'),($1,'Enterprise Sales')").bind(id).execute(pool).await?;
    sqlx::query("INSERT INTO price_books (org_id, name, currency, is_default) VALUES ($1,'Standard EUR','EUR',true)").bind(id).execute(pool).await?;
    Ok((id, true))
}

pub const DEMO_PASSWORD: &str = "WigmoreDemo2025!";

pub async fn seed_demo(pool: &PgPool) -> anyhow::Result<()> {
    seed_templates(pool).await?;
    let owner = user(pool, "demo@wigmore.dev", "Aoife Byrne", DEMO_PASSWORD, false).await?;
    let manager = user(pool, "manager@wigmore.dev", "Luca Moretti", DEMO_PASSWORD, false).await?;
    let member = user(pool, "rep@wigmore.dev", "Sofia Lindqvist", DEMO_PASSWORD, false).await?;
    let _admin = user(pool, "admin@wigmore.dev", "Platform Admin", DEMO_PASSWORD, true).await?;
    let other = user(pool, "owner@northwind.dev", "Hannah Weber", DEMO_PASSWORD, false).await?;
    let (o, fresh) = org(pool, "Wigmore Demo Ltd", "wigmore-demo", "business", "#1F3A2E").await?;
    let (o2, fresh2) = org(pool, "Northwind Legal GmbH", "northwind-legal", "team", "#2B3A55").await?;
    for (org, u, r) in [(o, owner, "owner"), (o, manager, "manager"), (o, member, "member"), (o2, other, "owner")] {
        sqlx::query("INSERT INTO memberships (org_id, user_id, role) VALUES ($1,$2,$3) ON CONFLICT DO NOTHING").bind(org).bind(u).bind(r).execute(pool).await?;
    }
    sqlx::query("INSERT INTO memberships (org_id, user_id, role) VALUES ($1,$2,'admin') ON CONFLICT DO NOTHING").bind(o).bind(_admin).execute(pool).await?;
    if fresh2 { sqlx::query("INSERT INTO companies (org_id, name, domain, country) VALUES ($1,'Confidential Client AG','client-ag.de','DE')").bind(o2).execute(pool).await?; }
    if !fresh { return Ok(()); }

    let companies = [("Acme Robotics", "acme-robotics.ie", "Manufacturing", "IE"), ("Globex Logistics", "globex.eu", "Logistics", "NL"), ("Initech Software", "initech.io", "Software", "DE"), ("Umbrella Health", "umbrella.health", "Healthcare", "FR"), ("Stark Energy", "stark.energy", "Energy", "ES"), ("Wayne Retail", "wayne-retail.com", "Retail", "IT")];
    let mut cids = vec![];
    for (n, d, i, c) in companies { cids.push(sqlx::query_scalar::<_, Uuid>("INSERT INTO companies (org_id, name, domain, industry, country, owner_id) VALUES ($1,$2,$3,$4,$5,$6) RETURNING id").bind(o).bind(n).bind(d).bind(i).bind(c).bind(owner).fetch_one(pool).await?); }
    let people = [("Ciara", "Walsh", "CFO"), ("Jan", "de Vries", "Head of Ops"), ("Lena", "Fischer", "CTO"), ("Marc", "Dubois", "Procurement"), ("Elena", "García", "COO"), ("Giulia", "Rossi", "CEO")];
    let mut contacts = vec![];
    for (i, (f, l, t)) in people.iter().enumerate() {
        let email = format!("{}.{}@{}", f.to_lowercase(), l.to_lowercase().replace(' ', ""), companies[i].1);
        contacts.push(sqlx::query_scalar::<_, Uuid>("INSERT INTO contacts (org_id, company_id, first_name, last_name, email, title) VALUES ($1,$2,$3,$4,$5,$6) RETURNING id").bind(o).bind(cids[i]).bind(f).bind(l).bind(email).bind(t).fetch_one(pool).await?);
    }
    let book: Uuid = sqlx::query_scalar("SELECT id FROM price_books WHERE org_id=$1 AND is_default").bind(o).fetch_one(pool).await?;
    let products = [
        ("WD-PLAT", "Platform licence", "Software", "recurring", 1, "flat", "45.00", "6.00", "0.23", json!([])),
        ("WD-API", "API calls", "Software", "usage", 1, "tiered", "0", "0.0010", "0.23", json!([{"up_to":"100000","unit_price":"0.0040"},{"up_to":null,"unit_price":"0.0025"}])),
        ("WD-ONB", "Onboarding package", "Services", "one_time", 1, "flat", "2500.00", "1100.00", "0.23", json!([])),
        ("WD-TRN", "Training day", "Services", "one_time", 1, "flat", "1200.00", "450.00", "0.23", json!([])),
        ("WD-SUP", "Premium support", "Support", "recurring", 12, "flat", "4800.00", "1500.00", "0.23", json!([])),
        ("WD-SEAT", "Additional seats (volume)", "Software", "recurring", 1, "volume", "0", "4.00", "0.23", json!([{"up_to":"50","unit_price":"30.00"},{"up_to":"200","unit_price":"25.00"},{"up_to":null,"unit_price":"20.00"}])),
    ];
    for (sku, name, cat, ct, period, model, price, cost, tax, tiers) in products {
        let pid: Uuid = sqlx::query_scalar("INSERT INTO products (org_id, sku, name, category, charge_type, billing_period_months, pricing_model, unit_cost, tax_rate, requires_skus) VALUES ($1,$2,$3,$4,$5,$6,$7,$8::numeric,$9::numeric,$10) RETURNING id")
            .bind(o).bind(sku).bind(name).bind(cat).bind(ct).bind(period).bind(model).bind(cost).bind(tax).bind(if sku == "WD-SUP" { vec!["WD-PLAT".to_string()] } else { vec![] }).fetch_one(pool).await?;
        sqlx::query("INSERT INTO price_book_entries (org_id, price_book_id, product_id, unit_price, tiers) VALUES ($1,$2,$3,$4::numeric,$5)").bind(o).bind(book).bind(pid).bind(price).bind(tiers).execute(pool).await?;
    }
    // Quotes in different states (totals computed by the engine)
    let statuses = ["accepted", "accepted", "sent", "pending_approval", "draft", "declined"];
    for (i, status) in statuses.iter().enumerate() {
        let seats = 10 + i * 15;
        let input: cpq::QuoteInput = serde_json::from_value(json!({"currency":"EUR","term_months": 12 * (1 + i % 3), "annual_uplift_pct":"3", "policy": {"max_discount_pct":"20","min_margin_pct":"30","approval_threshold":"100000"},
            "lines":[{"sku":"WD-PLAT","name":"Platform licence","charge_type":"recurring","unit_price":"45.00","quantity": seats.to_string(),"unit_cost":"6.00","tax_rate":"0.23","discount":{"percent": (i * 5).to_string()}},
                     {"sku":"WD-ONB","name":"Onboarding package","charge_type":"one_time","unit_price":"2500.00","quantity":"1","unit_cost":"1100.00","tax_rate":"0.23"}]}))?;
        let totals = cpq::calculate(&input).map_err(|e| anyhow::anyhow!(e))?;
        let qid: Uuid = sqlx::query_scalar("INSERT INTO quotes (org_id, number, company_id, contact_id, owner_id, currency, status, input, totals, approval_reasons, created_at, updated_at) VALUES ($1,$2,$3,$4,$5,'EUR',$6,$7,$8,$9, now() - make_interval(days => $10), now() - make_interval(days => $11)) RETURNING id")
            .bind(o).bind(format!("Q-2025-{:05}", i + 1)).bind(cids[i]).bind(contacts[i]).bind(if i % 2 == 0 { owner } else { member }).bind(status).bind(serde_json::to_value(&input)?).bind(serde_json::to_value(&totals)?).bind(&totals.approval_reasons)
            .bind((60 - i * 8) as i32).bind((50 - i * 8) as i32).fetch_one(pool).await?;
        if *status == "pending_approval" { sqlx::query("INSERT INTO approvals (org_id, subject_type, subject_id, requested_by, reason) VALUES ($1,'quote',$2,$3,$4)").bind(o).bind(qid).bind(member).bind(totals.approval_reasons.join("; ")).execute(pool).await?; }
        if *status == "accepted" { sqlx::query("INSERT INTO payments (org_id, quote_id, provider, provider_ref, amount, currency, status, idempotency_key) VALUES ($1,$2,'sandbox',$3,$4,'EUR','succeeded',$5)").bind(o).bind(qid).bind(format!("sbx_seed_{i}")).bind(totals.payment_schedule[0].amount).bind(format!("seed-{i}")).execute(pool).await?; }
    }
    // Documents across lifecycle states
    let tpl: Vec<(Uuid, String, serde_json::Value)> = sqlx::query_as("SELECT id, name, content FROM templates WHERE org_id IS NULL ORDER BY name LIMIT 8").fetch_all(pool).await?;
    let states = ["draft", "draft", "sent", "viewed", "partially_signed", "completed", "completed", "declined"];
    for (i, (tid, name, content)) in tpl.iter().enumerate() {
        let st = states[i % states.len()];
        let vars = json!({"client.company": companies[i % 6].0, "client.name": format!("{} {}", people[i % 6].0, people[i % 6].1), "sender.company": "Wigmore Demo Ltd", "sender.name": "Aoife Byrne", "date": "1 December 2025"});
        let title = format!("{} – {}", name, companies[i % 6].0);
        let hash = crate::routes::documents::content_hash(content, &vars);
        let did: Uuid = sqlx::query_scalar("INSERT INTO documents (org_id, owner_id, template_id, title, kind, status, content, variables, tags, search, sent_at, completed_at, frozen_revision, frozen_hash, created_at, updated_at)
            VALUES ($1,$2,$3,$4,'document',$5,$6,$7,$8, to_tsvector('simple',$4), CASE WHEN $5<>'draft' THEN now() - interval '6 days' END, CASE WHEN $5='completed' THEN now() - interval '2 days' END, CASE WHEN $5<>'draft' THEN 1 END, CASE WHEN $5<>'draft' THEN $9 END, now() - make_interval(days => $10), now() - make_interval(days => $11)) RETURNING id")
            .bind(o).bind(if i % 3 == 0 { member } else { owner }).bind(tid).bind(&title).bind(st).bind(content).bind(&vars).bind(vec![if i % 2 == 0 { "q4" } else { "renewal" }.to_string()]).bind(&hash).bind((20 - i) as i32).bind((10 - i.min(9)) as i32).fetch_one(pool).await?;
        sqlx::query("INSERT INTO document_versions (org_id, document_id, revision, content, variables, content_hash, author_id, immutable) VALUES ($1,$2,1,$3,$4,$5,$6,$7)").bind(o).bind(did).bind(content).bind(&vars).bind(&hash).bind(owner).bind(st != "draft").execute(pool).await?;
        for k in ["created"].iter().chain(if st != "draft" { ["sent", "viewed"].iter() } else { [].iter() }).chain(if st == "completed" { ["signed", "completed"].iter() } else { [].iter() }) {
            sqlx::query("INSERT INTO activity_events (org_id, document_id, kind, occurred_at) VALUES ($1,$2,$3, now() - interval '3 days')").bind(o).bind(did).bind(k).execute(pool).await?;
        }
        crate::audit::record_pool(pool, o, Some(did), "seed", "document.created", json!({"title": title})).await?;
    }
    // Contracts
    let contracts = [("Acme Robotics MSA", 0, "2024-01-01", "2026-03-31", true, 90, "96000"), ("Globex Logistics Support", 1, "2025-02-01", "2026-01-31", false, 30, "18000"), ("Initech Platform Agreement", 2, "2024-06-01", "2027-05-31", true, 60, "240000"), ("Umbrella Health DPA", 3, "2025-01-15", "2026-07-14", false, 30, "0")];
    for (t, ci, e, x, ar, np, v) in contracts {
        let kid: Uuid = sqlx::query_scalar("INSERT INTO contracts (org_id, title, counterparty_company_id, owner_id, value, effective_date, expiration_date, auto_renew, notice_period_days, status, risk_score) VALUES ($1,$2,$3,$4,$5::numeric,$6::date,$7::date,$8,$9,'active',$10) RETURNING id")
            .bind(o).bind(t).bind(cids[ci]).bind(owner).bind(v).bind(e).bind(x).bind(ar).bind(np).bind((ci * 15) as i32).fetch_one(pool).await?;
        sqlx::query("INSERT INTO obligations (org_id, contract_id, description, owner_id, due_date) VALUES ($1,$2,'Deliver quarterly service review',$3, current_date + 21)").bind(o).bind(kid).bind(manager).execute(pool).await?;
    }
    // Clause library + content blocks
    for (n, k, risk) in [("Limitation of liability (standard)", "clause", "standard"), ("Mutual indemnity", "clause", "standard"), ("Data processing (GDPR Art. 28)", "clause", "standard"), ("Termination for convenience (90 days)", "clause", "elevated"), ("About us", "section", "standard"), ("Case study: Acme Robotics", "section", "standard")] {
        sqlx::query("INSERT INTO content_blocks (org_id, name, kind, content, approved, risk_level) VALUES ($1,$2,$3,$4,true,$5)").bind(o).bind(n).bind(k)
            .bind(json!({"type":"doc","content":[{"type":"heading","attrs":{"level":3},"content":[{"type":"text","text":n}]},{"type":"paragraph","content":[{"type":"text","text":"Approved wording maintained by Legal. Insert as-is; edits require approval."}]}]})).bind(risk).execute(pool).await?;
    }
    sqlx::query("INSERT INTO folders (org_id, name) VALUES ($1,'Proposals'),($1,'Contracts'),($1,'HR')").bind(o).execute(pool).await?;
    // the showcase proposal (every editor block), sample NDA, contract, form and workflow
    let mut tx = pool.begin().await?; crate::sample::create(&mut tx, o, owner, "Wigmore Demo Ltd").await?; tx.commit().await?;
    sqlx::query("INSERT INTO forms (org_id, name, schema, public_slug) VALUES ($1,'Request a proposal',$2,'demo-request')").bind(o)
        .bind(json!({"fields":[{"key":"name","label":"Full name","type":"text","required":true},{"key":"email","label":"Work email","type":"email","required":true},{"key":"company","label":"Company","type":"text","required":true},{"key":"plan","label":"Interested in","type":"select","options":["Team","Business","Enterprise"],"required":true},{"key":"seats","label":"Number of seats","type":"number","show_if":{"field":"plan","equals":"Enterprise"},"required":true}]})).execute(pool).await?;
    Ok(())
}

/// Synthetic scale dataset generated set-based inside Postgres (fast, deterministic).
pub async fn seed_scale(pool: &PgPool, contacts: i64, documents: i64, events: i64) -> anyhow::Result<Uuid> {
    let (o, _) = org(pool, "Scale Test Org", "scale-test", "enterprise", "#333333").await?;
    let u = user(pool, "scale@wigmore.dev", "Scale Tester", DEMO_PASSWORD, false).await?;
    sqlx::query("INSERT INTO memberships (org_id, user_id, role) VALUES ($1,$2,'owner') ON CONFLICT DO NOTHING").bind(o).bind(u).execute(pool).await?;
    sqlx::query("INSERT INTO companies (org_id, name, country) SELECT $1, 'Company ' || g, (ARRAY['IE','DE','FR','NL','ES','IT'])[1 + g % 6] FROM generate_series(1, $2::int) g").bind(o).bind((contacts / 10).max(1)).execute(pool).await?;
    sqlx::query("INSERT INTO contacts (org_id, first_name, last_name, email) SELECT $1, 'First' || g, 'Last' || g, 'contact' || g || '@example.test' FROM generate_series(1, $2::int) g").bind(o).bind(contacts).execute(pool).await?;
    sqlx::query("INSERT INTO documents (org_id, owner_id, title, status, search, created_at, sent_at, completed_at)
        SELECT $1, $2, 'Document ' || g, (ARRAY['draft','sent','viewed','completed','completed','declined'])[1 + g % 6], to_tsvector('simple', 'Document ' || g || ' proposal agreement'),
        now() - make_interval(days => g % 365), CASE WHEN g % 6 <> 0 THEN now() - make_interval(days => g % 365) + interval '1 hour' END, CASE WHEN g % 6 IN (3,4) THEN now() - make_interval(days => g % 365) + make_interval(hours => 1 + g % 72) END
        FROM generate_series(1, $3::int) g").bind(o).bind(u).bind(documents).execute(pool).await?;
    sqlx::query("INSERT INTO activity_events (org_id, document_id, kind, page, duration_ms, occurred_at)
        SELECT $1, ids.a[1 + g % array_length(ids.a, 1)], (ARRAY['viewed','page_view','page_view','page_view','signed'])[1 + g % 5], 1 + g % 8, 500 + g % 30000, now() - make_interval(mins => g % 500000)
        FROM generate_series(1, $2::int) g, (SELECT array_agg(id) AS a FROM (SELECT id FROM documents WHERE org_id=$1 ORDER BY id LIMIT 5000) s) ids").bind(o).bind(events).execute(pool).await?;
    sqlx::query("ANALYZE").execute(pool).await?;
    Ok(o)
}
