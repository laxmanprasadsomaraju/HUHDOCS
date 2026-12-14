use wigmore_api::{app, connect, seed, worker, AppState, Config};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();
    // Container healthcheck: exits 0 only when /health/ready reports ready (no DB connection of its own).
    if std::env::args().nth(1).as_deref() == Some("healthcheck") {
        let addr = std::env::var("HEALTHCHECK_URL").unwrap_or_else(|_| "http://127.0.0.1:8080/health/ready".into());
        let ok = reqwest::Client::builder().no_proxy().timeout(std::time::Duration::from_secs(4)).build()?.get(addr).send().await.map(|r| r.status().is_success()).unwrap_or(false);
        std::process::exit(if ok { 0 } else { 1 });
    }
    let file_secrets = wigmore_api::load_file_secrets().map_err(|e| anyhow::anyhow!(e))?;
    tracing_subscriber::fmt().with_env_filter(tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info,sqlx=warn".into())).json().init();
    let url = std::env::var("DATABASE_URL").unwrap_or_else(|_| "postgres://wigmore:wigmore@localhost:5432/wigmore".into());
    let pool = connect(&url).await?;
    let cfg = Config::from_env();
    let st = AppState::new(pool.clone(), cfg);
    st.storage.ensure_ready().await?;
    if !file_secrets.is_empty() { tracing::info!(secrets=?file_secrets, "loaded secrets from *_FILE mounts"); }
    if let Err(e) = wigmore_api::production_preflight(&st.cfg) { eprintln!("refusing to start: {e}"); std::process::exit(2); }
    if std::env::args().nth(1).as_deref().unwrap_or("serve") == "serve" {
        if let Err(e) = wigmore_api::production_db_preflight(&pool).await { eprintln!("refusing to start: {e}"); std::process::exit(2); }
    }
    let args: Vec<String> = std::env::args().collect();
    match args.get(1).map(|s| s.as_str()).unwrap_or("serve") {
        "migrate" => { println!("migrations applied"); }
        "rekey-credentials" => { let (n, f) = wigmore_api::routes::integrations::rekey_all(&st).await?; println!("re-encrypted {n} credential(s) under key version {}; {f} could not be decrypted", std::env::var("CREDENTIALS_KEY_VERSION").unwrap_or("1".into())); if f > 0 { std::process::exit(3); } }
        "seed" => {
            if wigmore_api::is_production() && std::env::var("ALLOW_DEMO_SEED").as_deref() != Ok("true") { anyhow::bail!("demo seed is disabled when APP_ENV=production (demo accounts use a published password)"); }
            seed::seed_demo(&pool).await?; println!("demo data seeded (password: {})", seed::DEMO_PASSWORD); }
        "verify-audit" => {
            // Recompute every organisation's audit hash chain (used by scripts/dr-drill.sh after a restore).
            let orgs: Vec<(uuid::Uuid, String)> = sqlx::query_as("SELECT id, name FROM organizations ORDER BY created_at").fetch_all(&pool).await?;
            let mut bad_orgs = 0;
            for (id, name) in &orgs { let (ok, n, bad) = wigmore_api::audit::verify_chain(&pool, *id).await?; if !ok { bad_orgs += 1; } println!("{} {id} events={n} {}{}", if ok { "OK  " } else { "FAIL" }, name.chars().take(40).collect::<String>(), bad.map(|b| format!(" first_bad={b}")).unwrap_or_default()); }
            println!("organisations={} broken_chains={bad_orgs}", orgs.len());
            if bad_orgs > 0 { std::process::exit(3); }
        }
        "seed-scale" => {
            let n = |i: usize, d: i64| args.get(i).and_then(|s| s.parse().ok()).unwrap_or(d);
            let t = std::time::Instant::now();
            let org = seed::seed_scale(&pool, n(2, 10_000), n(3, 100_000), n(4, 1_000_000)).await?;
            println!("scale dataset created for org {org} in {:.1}s", t.elapsed().as_secs_f64());
        }
        "worker" => { worker::spawn(st); shutdown().await; }
        _ => {
            seed::seed_templates(&pool).await?;
            if std::env::var("RUN_WORKER").map(|v| v != "false").unwrap_or(true) { worker::spawn(st.clone()); }
            let addr = std::env::var("BIND_ADDR").unwrap_or_else(|_| "0.0.0.0:8080".into());
            let listener = tokio::net::TcpListener::bind(&addr).await?;
            tracing::info!(%addr, "wigmore-api listening");
            axum::serve(listener, app(st).into_make_service_with_connect_info::<std::net::SocketAddr>()).with_graceful_shutdown(shutdown()).await?;
        }
    }
    Ok(())
}

async fn shutdown() {
    #[cfg(unix)] {
        let mut term = tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate()).expect("sigterm");
        tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = term.recv() => {} }
    }
    #[cfg(not(unix))] { let _ = tokio::signal::ctrl_c().await; }
}
