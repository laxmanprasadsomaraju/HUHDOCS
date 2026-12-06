//! Email delivery against a live Mailpit (SMTP :1025, API :8025). Skipped unless MAILPIT_API is set.
//! Proves: real SMTP delivery, branded HTML + text parts, deterministic Message-ID, that a
//! retried job never sends a second copy, and that failures are recorded and retried.
mod common;
use serde_json::Value;

fn mailpit() -> Option<String> { std::env::var("MAILPIT_API").ok() }

async fn messages_to(api: &str, to: &str) -> Vec<Value> {
    let c = reqwest::Client::builder().no_proxy().build().unwrap();
    let v: Value = c.get(format!("{api}/api/v1/search?query=to:{}", urlencoding::encode(to))).send().await.unwrap().json().await.unwrap();
    v["messages"].as_array().cloned().unwrap_or_default()
}

#[tokio::test]
async fn smtp_delivery_is_exactly_once_and_failures_retry() {
    let Some(api) = mailpit() else { eprintln!("skipped: MAILPIT_API not set"); return };
    unsafe { std::env::set_var("MAIL_TRANSPORT", "smtp"); std::env::set_var("SMTP_HOST", "127.0.0.1"); std::env::set_var("SMTP_PORT", "1025"); std::env::set_var("SMTP_TLS", "none"); }
    let t = common::setup().await;
    let to = format!("it-{}@mailpit.test", common::uniq());
    let id = wigmore_api::mailer::queue(&t.st.pool, None, &to, "Please sign: Integration proposal", "Hello,\n\nOpen https://app.example/sign/abc to sign.\n\nThanks").await.unwrap();
    wigmore_api::mailer::deliver(&t.st, id).await.unwrap();
    // simulate a retried job (worker crash after send / duplicate dequeue)
    wigmore_api::mailer::deliver(&t.st, id).await.unwrap();
    wigmore_api::worker::drain(&t.st).await.unwrap();
    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
    let msgs = messages_to(&api, &to).await;
    assert_eq!(msgs.len(), 1, "exactly one message delivered");
    let m = &msgs[0];
    assert_eq!(m["Subject"], "Please sign: Integration proposal");
    assert_eq!(m["MessageID"].as_str().unwrap(), format!("{id}@wigmore.local"));
    let full: Value = reqwest::Client::builder().no_proxy().build().unwrap().get(format!("{api}/api/v1/message/{}", m["ID"].as_str().unwrap())).send().await.unwrap().json().await.unwrap();
    assert!(full["HTML"].as_str().unwrap().contains("href=\"https://app.example/sign/abc\""));
    assert!(full["Text"].as_str().unwrap().contains("Open https://app.example/sign/abc"));
    let (status, attempts): (String, i32) = sqlx::query_as("SELECT status, attempts FROM outbox_emails WHERE id=$1").bind(id).fetch_one(&t.st.pool).await.unwrap();
    assert_eq!(status, "sent"); assert_eq!(attempts, 1);

    // failure is recorded, then a retry succeeds (sequential: both parts mutate process env)
    unsafe { std::env::set_var("SMTP_PORT", "1"); }
    let id = wigmore_api::mailer::queue(&t.st.pool, None, &format!("fail-{}@mailpit.test", common::uniq()), "Reminder: x", "body").await.unwrap();
    assert!(wigmore_api::mailer::deliver(&t.st, id).await.is_err());
    let (status, err): (String, Option<String>) = sqlx::query_as("SELECT status, last_error FROM outbox_emails WHERE id=$1").bind(id).fetch_one(&t.st.pool).await.unwrap();
    assert_eq!(status, "failed"); assert!(err.unwrap().len() > 3);
    unsafe { std::env::set_var("SMTP_PORT", "1025"); }
    wigmore_api::mailer::deliver(&t.st, id).await.unwrap();
    let status: String = sqlx::query_scalar("SELECT status FROM outbox_emails WHERE id=$1").bind(id).fetch_one(&t.st.pool).await.unwrap();
    assert_eq!(status, "sent");
}
