//! Credential encryption key rotation (own test binary: it changes process env).
mod common;
use common::*;

#[tokio::test]
async fn rotate_credentials_key() {
    let mut t = setup().await;
    let old_key = "old-credentials-key-0123456789abcdef";
    std::env::set_var("CREDENTIALS_KEY_VERSION", "1");
    t.st.cfg.credentials_key = old_key.into();
    let (o, org, _) = t.org().await;
    let _ = o;
    let enc_v1 = wigmore_api::routes::integrations::encrypt(&t.st, "{\"access_token\":\"tok-123\"}");
    assert!(enc_v1.starts_with("v1:"));
    let org: uuid::Uuid = org.parse().unwrap();
    let id: uuid::Uuid = sqlx::query_scalar("INSERT INTO connectors (org_id, provider, status, encrypted_credentials) VALUES ($1,'hubspot','connected',$2) RETURNING id").bind(org).bind(&enc_v1).fetch_one(&t.st.pool).await.unwrap();

    // rotate: new key is version 2, old key retired but still configured
    std::env::set_var("CREDENTIALS_KEY_VERSION", "2");
    std::env::set_var("CREDENTIALS_KEY_PREVIOUS", format!("1={old_key}"));
    t.st.cfg.credentials_key = "new-credentials-key-fedcba9876543210".into();
    assert_eq!(wigmore_api::routes::integrations::decrypt(&t.st, &enc_v1).as_deref(), Some("{\"access_token\":\"tok-123\"}"), "old ciphertext readable during rotation");
    assert!(wigmore_api::routes::integrations::needs_rekey(&enc_v1));
    // other test binaries leave rows encrypted under other test keys in the shared test DB; those
    // are reported as undecryptable (never silently dropped) — only our row is asserted here.
    let (n, _failed) = wigmore_api::routes::integrations::rekey_all(&t.st).await.unwrap();
    assert!(n >= 1);
    let now: String = sqlx::query_scalar("SELECT encrypted_credentials FROM connectors WHERE id=$1").bind(id).fetch_one(&t.st.pool).await.unwrap();
    assert!(now.starts_with("v2:"));

    // after retiring the old key entirely, the re-encrypted value still decrypts, the old one does not
    std::env::remove_var("CREDENTIALS_KEY_PREVIOUS");
    assert_eq!(wigmore_api::routes::integrations::decrypt(&t.st, &now).as_deref(), Some("{\"access_token\":\"tok-123\"}"));
    assert_eq!(wigmore_api::routes::integrations::decrypt(&t.st, &enc_v1), None);
    // wrong key never decrypts
    t.st.cfg.credentials_key = "attacker-guess".into();
    assert_eq!(wigmore_api::routes::integrations::decrypt(&t.st, &now), None);
    std::env::remove_var("CREDENTIALS_KEY_VERSION");
    sqlx::query("DELETE FROM connectors WHERE id=$1").bind(id).execute(&t.st.pool).await.unwrap();
}
