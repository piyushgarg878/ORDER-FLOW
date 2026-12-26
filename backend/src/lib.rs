pub mod auth;
pub mod bot_types;
pub mod channel;
pub mod config;
pub mod crypto;
pub mod dispatcher;
pub mod error;
pub mod limits;
pub mod order_intake_engine;
pub mod routes;
pub mod state;

use std::sync::Arc;

use sqlx::postgres::PgPoolOptions;

use crate::{
    channel::Registry,
    config::Config,
    crypto::Vault,
    state::{AppState, LoginLimiter},
};

/// Connect, migrate, and assemble shared state.
pub async fn build_state(cfg: Config) -> anyhow::Result<AppState> {
    let db = PgPoolOptions::new()
        .max_connections(5) // small on purpose: 2 GB host, Neon free tier
        .acquire_timeout(std::time::Duration::from_secs(10))
        .connect(&cfg.database_url)
        .await?;
    sqlx::migrate!("./migrations").run(&db).await?;
    let http = reqwest::Client::builder().build()?;
    Ok(AppState {
        db: db.clone(),
        vault: Vault::from_base64(&cfg.token_enc_key)?,
        channels: Registry::with_defaults(&cfg.telegram_api_base, db),
        intake: Arc::new(order_intake_engine::IntakeEngine::new(
            cfg.intake.clone(),
            http.clone(),
        )),
        http,
        wake: Arc::new(tokio::sync::Notify::new()),
        login_limiter: Arc::new(LoginLimiter::new()),
        web_limiter: Arc::new(limits::RateLimiter::new()),
        dummy_hash: Arc::new(auth::hash_password(&crypto::random_token())?),
        cfg: Arc::new(cfg),
    })
}
