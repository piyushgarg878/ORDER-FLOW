use orderflow::{auth, build_state, config::Config, dispatcher, routes};
use tokio::io::{AsyncBufReadExt, BufReader};
use uuid::Uuid;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .init();

    let cfg = Config::from_env()?;
    if cfg.auth_open {
        tracing::warn!("AUTH_MODE=open: ANY email and password can sign in as one shared dev account. Temporary, dev only (ADR 043). Never enable with real data.");
    }
    let bind = cfg.bind_addr.clone();
    let st = build_state(cfg).await?;

    // `orderflow-backend create-account <email>`: password is read from stdin so it
    // never lands in shell history or the process list. Signup is invite-only (ADR 020).
    let args: Vec<String> = std::env::args().collect();
    if args.get(1).map(String::as_str) == Some("create-account") {
        let email = args
            .get(2)
            .ok_or_else(|| anyhow::anyhow!("usage: create-account <email> (password on stdin)"))?;
        let mut pw = String::new();
        BufReader::new(tokio::io::stdin())
            .read_line(&mut pw)
            .await?;
        let pw = pw.trim_end_matches(['\n', '\r']);
        anyhow::ensure!(pw.len() >= 8, "password must be at least 8 characters");
        sqlx::query("INSERT INTO accounts (id, email, password_hash) VALUES ($1, $2, $3)")
            .bind(Uuid::new_v4())
            .bind(email.trim().to_lowercase())
            .bind(auth::hash_password(pw)?)
            .execute(&st.db)
            .await?;
        println!("account created");
        return Ok(());
    }

    tokio::spawn(dispatcher::run(st.clone()));
    tokio::spawn(orderflow::channel::web::purge_loop(st.db.clone()));
    tokio::spawn(orderflow::order_intake_engine::purge_loop(st.db.clone()));
    let listener = tokio::net::TcpListener::bind(&bind).await?;
    tracing::info!(%bind, "listening");
    axum::serve(listener, routes::router(st))
        .with_graceful_shutdown(async {
            let _ = tokio::signal::ctrl_c().await;
        })
        .await?;
    Ok(())
}
