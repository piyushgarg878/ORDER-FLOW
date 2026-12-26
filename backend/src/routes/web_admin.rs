//! Seller-facing setup of a bot's web chat channel (ADR 053). Account-scoped like
//! the other bot routes: another account's bot is a 404.

use axum::{
    extract::{Path, State},
    Json,
};
use serde::Serialize;
use serde_json::Value;
use uuid::Uuid;

use super::{bots::link_channel, web::WebSettings};
use crate::{auth::AuthAccount, crypto::random_token, error::AppError, state::AppState};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct WebChannelDto {
    public_key: String,
    chat_url: String,
    embed_snippet: String,
    settings: WebSettings,
}

fn dto(st: &AppState, key: String, settings: WebSettings) -> WebChannelDto {
    let base = &st.cfg.public_base_url;
    WebChannelDto {
        chat_url: format!("{base}/web/v1/{key}/chat"),
        embed_snippet: format!(
            "<script src=\"{base}/web/v1/widget.js\" data-key=\"{key}\" async></script>"
        ),
        public_key: key,
        settings,
    }
}

/// Only exact `https://host[:port]` origins (and plain http for localhost testing).
fn valid_origin(o: &str) -> bool {
    let (scheme, rest) = match o.split_once("://") {
        Some(p) => p,
        None => return false,
    };
    let host = rest.split(':').next().unwrap_or("");
    let local = host == "localhost" || host == "127.0.0.1";
    (scheme == "https" || (scheme == "http" && local))
        && !rest.is_empty()
        && rest.len() <= 100
        && !rest.contains(['/', '?', '#', '@', ' ', '*'])
        && rest
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '-' | ':'))
}

fn validate(mut s: WebSettings) -> Result<WebSettings, AppError> {
    let bad = |m: &str| Err(AppError::BadRequest(m.into()));
    s.allowed_origins = s
        .allowed_origins
        .into_iter()
        .map(|o| o.trim().trim_end_matches('/').to_ascii_lowercase())
        .collect();
    s.allowed_origins.dedup();
    if s.allowed_origins.len() > 10 {
        return bad("At most 10 allowed sites");
    }
    if let Some(o) = s.allowed_origins.iter().find(|o| !valid_origin(o)) {
        return Err(AppError::BadRequest(format!(
            "Not a valid site origin: {o}. Use the form https://www.example.com"
        )));
    }
    s.title = s.title.trim().to_string();
    s.greeting = s.greeting.trim().to_string();
    if s.title.chars().count() > 60 {
        return bad("Title is at most 60 characters");
    }
    if s.greeting.chars().count() > 200 {
        return bad("Greeting is at most 200 characters");
    }
    let c = s.color.trim();
    if !(c.is_empty()
        || (c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|x| x.is_ascii_hexdigit())))
    {
        return bad("Colour must look like #2563eb");
    }
    s.color = c.to_string();
    Ok(s)
}

fn new_key() -> String {
    format!("wk_{}", &random_token()[..24])
}

async fn load(st: &AppState, account: Uuid, bot: Uuid) -> Result<(String, WebSettings), AppError> {
    let row: Option<(String, Value)> = sqlx::query_as(
        "SELECT c.external_id, c.settings FROM bot_channels c JOIN bots b ON b.id = c.bot_id
         WHERE b.account_id = $1 AND b.id = $2 AND c.channel = 'web'",
    )
    .bind(account)
    .bind(bot)
    .fetch_optional(&st.db)
    .await?;
    let (key, s) =
        row.ok_or_else(|| AppError::NotFound("Web chat is not set up for this bot".into()))?;
    Ok((key, serde_json::from_value(s).unwrap_or_default()))
}

async fn save_settings(st: &AppState, bot: Uuid, s: &WebSettings) -> Result<(), AppError> {
    sqlx::query("UPDATE bot_channels SET settings = $1 WHERE bot_id = $2 AND channel = 'web'")
        .bind(serde_json::to_value(s).map_err(|e| anyhow::anyhow!(e))?)
        .bind(bot)
        .execute(&st.db)
        .await?;
    Ok(())
}

pub async fn get(
    State(st): State<AppState>,
    a: AuthAccount,
    Path(id): Path<Uuid>,
) -> Result<Json<WebChannelDto>, AppError> {
    let (key, s) = load(&st, a.account_id, id).await?;
    Ok(Json(dto(&st, key, s)))
}

pub async fn create(
    State(st): State<AppState>,
    a: AuthAccount,
    Path(id): Path<Uuid>,
    Json(s): Json<WebSettings>,
) -> Result<Json<WebChannelDto>, AppError> {
    let s = validate(s)?;
    if load(&st, a.account_id, id).await.is_ok() {
        return Err(AppError::Conflict(
            "Web chat is already set up for this bot".into(),
        ));
    }
    let key = new_key();
    link_channel(&st, a.account_id, id, "web", &key).await?;
    // Settings default to "no outside sites allowed", so a failure here fails closed.
    save_settings(&st, id, &s).await?;
    Ok(Json(dto(&st, key, s)))
}

pub async fn update(
    State(st): State<AppState>,
    a: AuthAccount,
    Path(id): Path<Uuid>,
    Json(s): Json<WebSettings>,
) -> Result<Json<WebChannelDto>, AppError> {
    let s = validate(s)?;
    let (key, _) = load(&st, a.account_id, id).await?;
    save_settings(&st, id, &s).await?;
    Ok(Json(dto(&st, key, s)))
}

/// Replace the public key (for example after abuse). Old embeds stop working;
/// existing visitor sessions stay valid because they belong to the bot.
pub async fn rotate(
    State(st): State<AppState>,
    a: AuthAccount,
    Path(id): Path<Uuid>,
) -> Result<Json<WebChannelDto>, AppError> {
    let (_, s) = load(&st, a.account_id, id).await?;
    let key = new_key();
    sqlx::query("UPDATE bot_channels SET external_id = $1, token_enc = $2 WHERE bot_id = $3 AND channel = 'web'")
        .bind(&key)
        .bind(st.vault.encrypt(&key))
        .bind(id)
        .execute(&st.db)
        .await?;
    Ok(Json(dto(&st, key, s)))
}
