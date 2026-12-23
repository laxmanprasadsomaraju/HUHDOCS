//! Direct emails with To/CC/BCC and "everyone at this company/domain", the journey orchestrator
//! (send window, wait, conditional wait on opens with yes/no branches, evaluate, tags, notify,
//! tasks, exit rules, per-company overrides, recurring sync), and per-company workflow scope
//! and parameters with the new workflow triggers and actions.
mod common;
use axum::{body::Body, http::{Request, StatusCode}};
use common::*;
use serde_json::{json, Value};

async fn kit(t: &T, tok: &str) {
    let (_, kits) = t.get("/api/v1/brand-kits", tok).await;
    let id = kits[0]["id"].as_str().unwrap();
    let (s, _) = t.put(&format!("/api/v1/brand-kits/{id}"), tok, json!({"company_address": "1 Harbour Road, Limerick, Ireland"})).await; assert_eq!(s, StatusCode::OK);
}
async fn company(t: &T, tok: &str, name: &str, domain: &str) -> String {
    let (s, v) = t.post("/api/v1/companies", tok, json!({"name": name, "domain": domain})).await; assert_eq!(s, StatusCode::CREATED, "{v}"); v["id"].as_str().unwrap().to_string()
}
async fn contact(t: &T, tok: &str, first: &str, email: &str, company: Option<&str>, tags: &[&str]) -> String {
    let (s, v) = t.post("/api/v1/contacts", tok, json!({"first_name": first, "email": email, "company_id": company, "tags": tags, "marketing_consent": true})).await;
    assert_eq!(s, StatusCode::CREATED, "{v}"); v["id"].as_str().unwrap().to_string()
}
/// Runs the scheduler + job queue a few times (other tests share the queue).
async fn run(t: &T, times: usize) { for _ in 0..times { wigmore_api::worker::scheduled(&t.st).await.unwrap(); t.drain().await; } }
async fn participant(t: &T, j: &str, email: &str) -> Value {
    sqlx::query_scalar("SELECT row_to_json(p) FROM journey_participants p WHERE journey_id=$1::uuid AND email=$2").bind(j).bind(email).fetch_one(&t.st.pool).await.unwrap()
}
async fn due_now(t: &T, j: &str) { sqlx::query("UPDATE journey_participants SET next_run_at=now() - interval '1 second' WHERE journey_id=$1::uuid").bind(j).execute(&t.st.pool).await.unwrap(); }
/// Fast-forwards every running wait or time limit of a journey.
async fn expire(t: &T, j: &str) { sqlx::query("UPDATE journey_participants SET next_run_at=now() - interval '1 second', wait_until=CASE WHEN wait_until IS NULL THEN NULL ELSE now() - interval '1 second' END WHERE journey_id=$1::uuid").bind(j).execute(&t.st.pool).await.unwrap(); }

#[tokio::test]
async fn direct_email_to_cc_bcc_and_company_expansion() {
    let t = setup().await; let (tok, _, _) = t.org().await; let u = uniq();
    let acme = company(&t, &tok, &format!("Acme {u}"), &format!("acme-{u}.example")).await;
    for n in ["ann", "bob", "cid"] { contact(&t, &tok, n, &format!("{n}@acme-{u}.example"), Some(&acme), &[]).await; }
    contact(&t, &tok, "zed", &format!("zed@other-{u}.example"), None, &[]).await;
    let (s, sug) = t.get(&format!("/api/v1/email-recipients/suggest?q=acme-{u}"), &tok).await; assert_eq!(s, StatusCode::OK);
    assert!(sug["domains"].as_array().unwrap().iter().any(|d| d["domain"] == format!("acme-{u}.example") && d["contacts"] == 3), "{sug}");
    let (_, sug) = t.get(&format!("/api/v1/email-recipients/suggest?q=Acme%20{u}"), &tok).await;
    assert!(sug["companies"].as_array().unwrap().iter().any(|c| c["id"] == json!(acme) && c["contacts"] == 3), "{sug}");
    let (_, ex) = t.post("/api/v1/email-recipients/expand", &tok, json!({"company_id": acme})).await; assert_eq!(ex["recipients"].as_array().unwrap().len(), 3);
    let (_, ex2) = t.post("/api/v1/email-recipients/expand", &tok, json!({"domain": format!("@acme-{u}.example")})).await; assert_eq!(ex2["recipients"].as_array().unwrap().len(), 3);
    let (s, _) = t.post("/api/v1/email-recipients/expand", &tok, json!({"domain": "%"})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let to: Vec<String> = ex["recipients"].as_array().unwrap().iter().map(|r| r["email"].as_str().unwrap().to_string()).collect();
    // direct email: To = everyone at Acme, CC/BCC; bad address refused; >50 refused
    let (s, _) = t.post("/api/v1/email-campaigns", &tok, json!({"kind": "direct", "to": ["not-an-email"]})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let many: Vec<String> = (0..51).map(|i| format!("p{i}@x.example")).collect();
    let (s, _) = t.post("/api/v1/email-campaigns", &tok, json!({"kind": "direct", "to": many})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, c) = t.post("/api/v1/email-campaigns", &tok, json!({"kind": "direct", "subject": "Quarterly review for {{company}}", "to": to, "cc": [format!("zed@other-{u}.example"), "AM@ours.example"], "bcc": ["crm-dropbox@ours.example"]})).await;
    assert_eq!(s, StatusCode::CREATED, "{c}"); let id = c["id"].as_str().unwrap().to_string();
    assert_eq!(c["cc_emails"], json!([format!("zed@other-{u}.example"), "am@ours.example"]));
    let (s, v) = t.post(&format!("/api/v1/email-campaigns/{id}/send"), &tok, json!({})).await; assert_eq!(s, StatusCode::BAD_REQUEST, "no content yet: {v}");
    t.put(&format!("/api/v1/email-campaigns/{id}"), &tok, json!({"design": {"blocks": [{"id": "t", "type": "text", "props": {"content": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Hi {{first_name}}, agenda attached."}]}]}}}]}})).await;
    // no postal address needed for a direct email (not marketing)
    let (s, v) = t.post(&format!("/api/v1/email-campaigns/{id}/send"), &tok, json!({})).await; assert_eq!(s, StatusCode::OK, "{v}");
    for _ in 0..50 { t.drain().await; let (_, c) = t.get(&format!("/api/v1/email-campaigns/{id}"), &tok).await; if c["status"] == "sent" && c["stats"]["queued"] == 0 { break; } tokio::time::sleep(std::time::Duration::from_millis(100)).await; }
    let rows: Vec<(String, Vec<String>, Vec<String>, Vec<String>, String, Value)> = sqlx::query_as("SELECT o.to_email, o.to_extra, o.cc, o.bcc, o.html, o.headers FROM outbox_emails o JOIN email_campaign_recipients r ON r.id=o.campaign_recipient_id WHERE r.campaign_id=$1::uuid").bind(&id).fetch_all(&t.st.pool).await.unwrap();
    assert_eq!(rows.len(), 1, "one email to everyone");
    let (to0, extra, cc, bcc, html, headers) = &rows[0];
    assert_eq!(1 + extra.len(), 3); assert!(to.contains(to0)); assert_eq!(cc.len(), 2); assert_eq!(bcc, &vec!["crm-dropbox@ours.example".to_string()]);
    assert!(!html.contains("/public/unsubscribe/"), "direct email has no unsubscribe footer");
    assert!(!headers.to_string().contains("List-Unsubscribe"));
    // a broadcast may BCC at most 5
    let (_, b) = t.post("/api/v1/email-campaigns", &tok, json!({"library_slug": "newsletter", "bcc": ["1@x.example", "2@x.example", "3@x.example", "4@x.example", "5@x.example", "6@x.example"]})).await;
    kit(&t, &tok).await;
    t.put(&format!("/api/v1/email-campaigns/{}", b["id"].as_str().unwrap()), &tok, json!({"audience": {"company_ids": [acme]}})).await;
    let (s, v) = t.post(&format!("/api/v1/email-campaigns/{}/send", b["id"].as_str().unwrap()), &tok, json!({})).await; assert_eq!(s, StatusCode::BAD_REQUEST); assert!(v.to_string().contains("BCC"));
}

#[tokio::test]
async fn journey_runs_waits_branches_windows_and_exits() {
    let t = setup().await; let (tok, _, _) = t.org().await; kit(&t, &tok).await; let u = uniq();
    let big = company(&t, &tok, &format!("BigCo {u}"), &format!("big-{u}.example")).await;
    let skip = company(&t, &tok, &format!("SkipCo {u}"), &format!("skip-{u}.example")).await;
    let ann = format!("ann@big-{u}.example"); let bob = format!("bob@big-{u}.example"); let sam = format!("sam@skip-{u}.example"); let vip = format!("vic@big-{u}.example");
    contact(&t, &tok, "Ann", &ann, Some(&big), &[&format!("jr-{u}")]).await;
    contact(&t, &tok, "Bob", &bob, Some(&big), &[&format!("jr-{u}")]).await;
    contact(&t, &tok, "Sam", &sam, Some(&skip), &[&format!("jr-{u}")]).await;
    let vic = contact(&t, &tok, "Vic", &vip, Some(&big), &[&format!("jr-{u}"), "vip"]).await;
    let (_, lib) = t.get("/api/v1/journeys/library", &tok).await; assert_eq!(lib.as_array().unwrap().len(), 4);
    let email = |id: &str, subj: &str| json!({"id": id, "type": "email", "props": {"subject": subj, "design": {"blocks": [{"id": "t", "type": "text", "props": {"content": {"type": "doc", "content": [{"type": "paragraph", "content": [{"type": "text", "text": "Hi {{first_name}}"}, {"type": "text", "text": " docs", "marks": [{"type": "link", "attrs": {"href": "https://acme.example/docs"}}]}]}]}}}]}, "cc": [], "bcc": []}});
    let steps = json!([
        {"id": "vipcheck", "type": "evaluate", "props": {"field": "tag", "value": "vip"}, "yes": [{"id": "vipexit", "type": "update_contact", "props": {"add_tags": ["vip-handled"]}}, {"id": "vipend", "type": "end"}], "no": []},
        email("e1", "Welcome {{first_name}}"),
        {"id": "w1", "type": "condition_wait", "props": {"email_step": "e1", "outcome": "opened", "within": {"amount": 2, "unit": "days"}},
         "yes": [{"id": "tag-yes", "type": "update_contact", "props": {"add_tags": ["engaged"]}}],
         "no": [{"id": "nudge-note", "type": "notify", "props": {"message": "{{full_name}} has not opened"}}, email("e2", "Did you see this, {{first_name}}?")]},
        {"id": "wait", "type": "wait", "props": {"amount": 1, "unit": "hours"}},
        {"id": "task", "type": "task", "props": {"title": "Call {{full_name}} at {{company}}"}}]);
    let (s, j) = t.post("/api/v1/journeys", &tok, json!({"name": "Test journey", "steps": steps})).await; assert_eq!(s, StatusCode::CREATED, "{j}");
    let jid = j["id"].as_str().unwrap().to_string();
    // a send window that is closed right now (a weekday that is not today), then a bad tz, then per-company skip
    let today: i64 = sqlx::query_scalar("SELECT extract(isodow FROM now() AT TIME ZONE 'Europe/Dublin')::bigint").fetch_one(&t.st.pool).await.unwrap();
    let other = if today == 7 { 1 } else { today + 1 };
    let (s, _) = t.put(&format!("/api/v1/journeys/{jid}"), &tok, json!({"settings": {"send_window": {"enabled": true, "days": [other], "start": "09:00", "end": "17:00", "tz": "Mars/Olympus"}}})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, j) = t.put(&format!("/api/v1/journeys/{jid}"), &tok, json!({"audience": {"tags": [format!("jr-{u}")]}, "settings": {"send_window": {"enabled": true, "days": [other], "start": "09:00", "end": "17:00", "tz": "Europe/Dublin"}, "exit": {"on_tags_any": ["churned"]}},
        "company_overrides": {skip.clone(): {"skip": true}, big.clone(): {"cc": ["am@ours.example"], "from_name": "Your BigCo team"}}})).await;
    assert_eq!(s, StatusCode::OK, "{j}");
    let (s, j) = t.post(&format!("/api/v1/journeys/{jid}/publish"), &tok, json!({})).await; assert_eq!(s, StatusCode::OK, "{j}"); assert_eq!(j["status"], "active");
    let (s, _) = t.put(&format!("/api/v1/journeys/{jid}"), &tok, json!({"name": "x"})).await; assert_eq!(s, StatusCode::CONFLICT, "pause before editing");
    run(&t, 2).await;
    // SkipCo is excluded; VIP branch ends immediately with a tag; others wait for the send window
    assert!(sqlx::query_scalar::<_, Option<Uuid_>>("SELECT id FROM journey_participants WHERE journey_id=$1::uuid AND email=$2").bind(&jid).bind(&sam).fetch_optional(&t.st.pool).await.unwrap().is_none());
    let pv = participant(&t, &jid, &vip).await; assert_eq!(pv["state"], "completed", "{pv}");
    let vtags: Vec<String> = sqlx::query_scalar("SELECT tags FROM contacts WHERE id=$1::uuid").bind(&vic).fetch_one(&t.st.pool).await.unwrap(); assert!(vtags.contains(&"vip-handled".to_string()));
    let pa = participant(&t, &jid, &ann).await; assert_eq!(pa["state"], "waiting"); assert_eq!(pa["current_step"], "e1", "{pa}");
    let next: bool = sqlx::query_scalar("SELECT next_run_at > now() + interval '1 hour' FROM journey_participants WHERE journey_id=$1::uuid AND email=$2").bind(&jid).bind(&ann).fetch_one(&t.st.pool).await.unwrap();
    assert!(next, "deferred to the next send-window opening");
    // open the window (pause → edit → resume), emails go out with the company CC and sender name
    t.post(&format!("/api/v1/journeys/{jid}/pause"), &tok, json!({})).await;
    let (s, _) = t.put(&format!("/api/v1/journeys/{jid}"), &tok, json!({"settings": {"send_window": {"enabled": false}, "exit": {"on_tags_any": ["churned"]}}})).await; assert_eq!(s, StatusCode::OK);
    let (s, _) = t.post(&format!("/api/v1/journeys/{jid}/resume"), &tok, json!({})).await; assert_eq!(s, StatusCode::OK);
    due_now(&t, &jid).await; run(&t, 2).await;
    let sent: Vec<(String, Vec<String>, Option<String>, String)> = sqlx::query_as("SELECT o.to_email, o.cc, o.from_name, o.html FROM outbox_emails o JOIN email_campaign_recipients r ON r.id=o.campaign_recipient_id JOIN email_campaigns c ON c.id=r.campaign_id WHERE c.journey_id=$1::uuid AND c.journey_step='e1' ORDER BY o.to_email").bind(&jid).fetch_all(&t.st.pool).await.unwrap();
    assert_eq!(sent.len(), 2, "Ann and Bob");
    assert_eq!(sent[0].1, vec!["am@ours.example".to_string()]); assert_eq!(sent[0].2.as_deref(), Some("Your BigCo team")); assert!(sent[0].3.contains("Hi Ann") && sent[0].3.contains("/public/unsubscribe/"));
    // Ann opens; Bob does not. Ann → yes branch (tag engaged), Bob after the time limit → notify + second email
    let token = sent[0].3.split("/public/t/o/").nth(1).unwrap().split(".gif").next().unwrap().to_string();
    let (s, _, _) = t.raw(Request::builder().uri(format!("/api/v1/public/t/o/{token}.gif")).body(Body::empty()).unwrap()).await; assert_eq!(s, StatusCode::OK);
    due_now(&t, &jid).await; run(&t, 1).await;
    let pa = participant(&t, &jid, &ann).await; assert_eq!(pa["current_step"], "wait", "{pa}");
    let pb = participant(&t, &jid, &bob).await; assert_eq!(pb["current_step"], "w1", "still within the time limit: {pb}");
    sqlx::query("UPDATE journey_participants SET wait_until=now() - interval '1 second', next_run_at=now() WHERE journey_id=$1::uuid AND email=$2").bind(&jid).bind(&bob).execute(&t.st.pool).await.unwrap();
    run(&t, 1).await;
    let e2: i64 = sqlx::query_scalar("SELECT count(*) FROM email_campaign_recipients r JOIN email_campaigns c ON c.id=r.campaign_id WHERE c.journey_id=$1::uuid AND c.journey_step='e2'").bind(&jid).fetch_one(&t.st.pool).await.unwrap();
    assert_eq!(e2, 1, "Bob got the nudge");
    let note: i64 = sqlx::query_scalar("SELECT count(*) FROM notifications WHERE body LIKE 'Bob%has not opened'").fetch_one(&t.st.pool).await.unwrap(); assert!(note >= 1);
    // waits finish → task created → completed
    expire(&t, &jid).await; run(&t, 1).await;
    let pa = participant(&t, &jid, &ann).await; assert_eq!(pa["state"], "completed", "{pa}");
    let tasks: i64 = sqlx::query_scalar("SELECT count(*) FROM tasks WHERE title LIKE $1").bind(format!("Call Ann%BigCo {u}")).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(tasks, 1);
    let ann_tags: Vec<String> = sqlx::query_scalar("SELECT tags FROM contacts WHERE email=$1").bind(&ann).fetch_one(&t.st.pool).await.unwrap(); assert!(ann_tags.contains(&"engaged".to_string()));
    // report + activity feed
    let (s, r) = t.get(&format!("/api/v1/journeys/{jid}/report"), &tok).await; assert_eq!(s, StatusCode::OK, "{r}");
    assert!(r["emails"].as_array().unwrap().iter().any(|e| e["step_id"] == "e1" && e["opened"] == 1));
    let (_, ps) = t.get(&format!("/api/v1/journeys/{jid}/participants"), &tok).await; let pid = ps["items"].as_array().unwrap().iter().find(|p| p["email"] == json!(ann)).unwrap()["id"].as_str().unwrap().to_string();
    let (_, act) = t.get(&format!("/api/v1/journeys/{jid}/participants/{pid}"), &tok).await;
    let kinds: Vec<&str> = act["activity"].as_array().unwrap().iter().filter_map(|e| e["kind"].as_str()).collect();
    for k in ["entered", "deferred", "email_sent", "watching", "branch_yes", "contact_updated", "waiting", "task", "completed"] { assert!(kinds.contains(&k), "{k} in {kinds:?}"); }
    // no re-entry: a sync adds nobody new
    let (_, sy) = t.post(&format!("/api/v1/journeys/{jid}/sync"), &tok, json!({})).await; assert_eq!(sy["added"], 0);
    // exit on tag
    let late = format!("lee@big-{u}.example"); let lee = contact(&t, &tok, "Lee", &late, Some(&big), &[&format!("jr-{u}")]).await;
    let (_, sy) = t.post(&format!("/api/v1/journeys/{jid}/sync"), &tok, json!({})).await; assert_eq!(sy["added"], 1);
    t.put(&format!("/api/v1/contacts/{lee}"), &tok, json!({"tags": [format!("jr-{u}"), "churned"]})).await;
    due_now(&t, &jid).await; run(&t, 1).await;
    let pl = participant(&t, &jid, &late).await; assert_eq!(pl["state"], "exited"); assert_eq!(pl["exit_reason"], "tagged 'churned'");
    // tenant isolation
    let (other, _, _) = t.org().await;
    let (s, _) = t.get(&format!("/api/v1/journeys/{jid}"), &other).await; assert_eq!(s, StatusCode::NOT_FOUND);
    let (s, _) = t.post(&format!("/api/v1/journeys/{jid}/publish"), &other, json!({})).await; assert_eq!(s, StatusCode::NOT_FOUND);
}
type Uuid_ = uuid::Uuid;

#[tokio::test]
async fn send_window_math_is_dst_correct() {
    let t = setup().await;
    // Friday 2027-03-26 18:00 Dublin (GMT) → next Mon–Fri 09:00–17:00 window is Monday 2027-03-29 09:00 IST (08:00 UTC), after the DST change
    let v: String = sqlx::query_scalar("SELECT to_char(wd_next_window('2027-03-26 18:00:00+00', 'Europe/Dublin', ARRAY[1,2,3,4,5], '09:00', '17:00') AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI')").fetch_one(&t.st.pool).await.unwrap();
    assert_eq!(v, "2027-03-29 08:00");
    let inside: bool = sqlx::query_scalar("SELECT wd_next_window('2027-03-29 10:00:00+00', 'Europe/Dublin', ARRAY[1], '09:00', '17:00') = '2027-03-29 10:00:00+00'::timestamptz").fetch_one(&t.st.pool).await.unwrap();
    assert!(inside);
    let weekly: String = sqlx::query_scalar("SELECT to_char(wd_next_schedule('2027-01-04 10:00:00+00', 'America/New_York', '08:00', 3) AT TIME ZONE 'UTC', 'YYYY-MM-DD HH24:MI')").fetch_one(&t.st.pool).await.unwrap();
    assert_eq!(weekly, "2027-01-06 13:00");
}

#[tokio::test]
async fn workflows_per_company_scope_params_and_new_actions() {
    let t = setup().await; let (tok, org, _) = t.org().await; t.business(&org).await; kit(&t, &tok).await; let u = uniq();
    let a = company(&t, &tok, &format!("Alpha {u}"), &format!("alpha-{u}.example")).await;
    let b = company(&t, &tok, &format!("Beta {u}"), &format!("beta-{u}.example")).await;
    let ca = contact(&t, &tok, "Ava", &format!("ava@alpha-{u}.example"), Some(&a), &[]).await;
    let cb = contact(&t, &tok, "Ben", &format!("ben@beta-{u}.example"), Some(&b), &[]).await;
    let (_, cat) = t.get("/api/v1/workflows/catalog", &tok).await;
    for x in ["send_branded_email", "add_tag", "enroll_in_journey", "notify_user"] { assert!(cat["actions"].as_array().unwrap().contains(&json!(x))); }
    for x in ["email.opened", "contact.tagged", "journey.completed"] { assert!(cat["triggers"].as_array().unwrap().contains(&json!(x))); }
    // one workflow, set once: tag on crm update, with a per-company tag parameter; only for Alpha and Beta
    let def = json!({"steps": [{"id": "s1", "type": "add_tag", "config": {"tags": "{{params.segment}}"}},
        {"id": "s2", "type": "send_branded_email", "config": {"to": "{{payload.email}}", "cc": "{{params.account_manager}}", "subject": "Hello from {{params.team}}", "body": "Thanks for the update."}}]});
    let def = { let mut d = def; d["steps"][0]["next"] = json!("s2"); d };
    let (s, w) = t.post("/api/v1/workflows", &tok, json!({"name": "Per-company welcome", "trigger": "contact.tagged", "definition": def, "active": true,
        "scope_company_ids": [a, b], "params": {"segment": "standard", "team": "Wigmore", "account_manager": ""},
        "company_params": {a.clone(): {"segment": "enterprise", "account_manager": "am-alpha@ours.example"}}})).await;
    assert_eq!(s, StatusCode::CREATED, "{w}"); let wid = w["id"].as_str().unwrap();
    let (s, _) = t.put(&format!("/api/v1/workflows/{wid}"), &tok, json!({"scope_company_ids": ["00000000-0000-4000-8000-000000000000"]})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (s, _) = t.put(&format!("/api/v1/workflows/{wid}"), &tok, json!({"params": {"nested": {"x": 1}}})).await; assert_eq!(s, StatusCode::BAD_REQUEST);
    let (_, wf) = t.get(&format!("/api/v1/workflows/{wid}"), &tok).await; assert_eq!(wf["scope_company_ids"].as_array().unwrap().len(), 2);
    let o = uuid::Uuid::parse_str(&org).unwrap();
    for (c, email) in [(&ca, format!("ava@alpha-{u}.example")), (&cb, format!("ben@beta-{u}.example"))] {
        wigmore_api::worker::emit(&t.st.pool, o, "contact.tagged", json!({"contact_id": c, "email": email, "tag": "x", "event_id": format!("t-{c}")})).await.unwrap();
    }
    // an event for a contact with no company is out of scope
    let cz = contact(&t, &tok, "Zoe", &format!("zoe@solo-{u}.example"), None, &[]).await;
    wigmore_api::worker::emit(&t.st.pool, o, "contact.tagged", json!({"contact_id": cz, "event_id": format!("t-{cz}")})).await.unwrap();
    for _ in 0..30 { t.drain().await; tokio::time::sleep(std::time::Duration::from_millis(100)).await; }
    let tags = |id: String| { let pool = t.st.pool.clone(); async move { sqlx::query_scalar::<_, Vec<String>>("SELECT tags FROM contacts WHERE id=$1::uuid").bind(id).fetch_one(&pool).await.unwrap() } };
    assert_eq!(tags(ca.clone()).await, vec!["enterprise".to_string()], "Alpha gets its own parameter");
    assert_eq!(tags(cb.clone()).await, vec!["standard".to_string()], "Beta falls back to the default");
    assert!(tags(cz.clone()).await.is_empty(), "out of scope");
    let runs: i64 = sqlx::query_scalar("SELECT count(*) FROM workflow_runs WHERE workflow_id=$1::uuid").bind(wid).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(runs, 2);
    let alpha_mail: Vec<(Vec<String>, String)> = sqlx::query_as("SELECT o.cc, o.subject FROM outbox_emails o WHERE o.org_id=$1::uuid AND o.to_email=$2 AND o.kind='campaign'").bind(&org).bind(format!("ava@alpha-{u}.example")).fetch_all(&t.st.pool).await.unwrap();
    assert_eq!(alpha_mail.len(), 1, "branded email sent"); assert_eq!(alpha_mail[0].0, vec!["am-alpha@ours.example".to_string()]); assert_eq!(alpha_mail[0].1, "Hello from Wigmore");
    // enroll_in_journey action
    let (_, j) = t.post("/api/v1/journeys", &tok, json!({"library_slug": "reengage"})).await; let jid = j["id"].as_str().unwrap();
    t.post(&format!("/api/v1/journeys/{jid}/publish"), &tok, json!({})).await;
    let (s, w2) = t.post("/api/v1/workflows", &tok, json!({"name": "Enroll", "trigger": "email.clicked", "definition": {"steps": [{"id": "e", "type": "enroll_in_journey", "config": {"journey_id": jid}}]}, "active": true})).await; assert_eq!(s, StatusCode::CREATED, "{w2}");
    wigmore_api::worker::emit(&t.st.pool, o, "email.clicked", json!({"contact_id": cb, "event_id": format!("c-{cb}")})).await.unwrap();
    for _ in 0..20 { t.drain().await; tokio::time::sleep(std::time::Duration::from_millis(100)).await; }
    let n: i64 = sqlx::query_scalar("SELECT count(*) FROM journey_participants WHERE journey_id=$1::uuid AND email=$2").bind(jid).bind(format!("ben@beta-{u}.example")).fetch_one(&t.st.pool).await.unwrap(); assert_eq!(n, 1);
}
