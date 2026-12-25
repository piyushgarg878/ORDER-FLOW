use axum::{
    extract::{Path, State},
    Json,
};
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::{
    auth::AuthAccount,
    bot_types::{self, BotType, BOT_TYPES},
    channel::Credentials,
    crypto::{random_token, sha256_hex},
    error::AppError,
    state::AppState,
};

/// JSON shape the frontend expects (`frontend/src/lib/api/types.ts`).
#[derive(Serialize, sqlx::FromRow)]
#[serde(rename_all = "camelCase")]
pub struct BotDto {
    id: Uuid,
    name: String,
    bot_type: String,
    status: String,
    link_step: Option<String>,
    telegram_username: Option<String>,
    created_at: DateTime<Utc>,
}

const BOT_SELECT: &str = "SELECT b.id, b.name, b.bot_type, b.status, c.link_step,
        c.display_name AS telegram_username, b.created_at
     FROM bots b LEFT JOIN bot_channels c ON c.bot_id = b.id AND c.channel = 'telegram'";

pub async fn list_types(_a: AuthAccount) -> Json<&'static [BotType]> {
    Json(BOT_TYPES)
}

pub async fn list(
    State(st): State<AppState>,
    a: AuthAccount,
) -> Result<Json<Vec<BotDto>>, AppError> {
    let rows = sqlx::query_as::<_, BotDto>(&format!(
        "{BOT_SELECT} WHERE b.account_id = $1 ORDER BY b.created_at DESC"
    ))
    .bind(a.account_id)
    .fetch_all(&st.db)
    .await?;
    Ok(Json(rows))
}

/// Account-scoped fetch. Another account's bot is a 404, never a 403, so ids do not leak.
async fn fetch_bot(st: &AppState, account_id: Uuid, id: Uuid) -> Result<BotDto, AppError> {
    sqlx::query_as::<_, BotDto>(&format!(
        "{BOT_SELECT} WHERE b.account_id = $1 AND b.id = $2"
    ))
    .bind(account_id)
    .bind(id)
    .fetch_optional(&st.db)
    .await?
    .ok_or_else(|| AppError::NotFound("Bot not found".into()))
}

pub async fn get(
    State(st): State<AppState>,
    a: AuthAccount,
    Path(id): Path<Uuid>,
) -> Result<Json<BotDto>, AppError> {
    Ok(Json(fetch_bot(&st, a.account_id, id).await?))
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CreateBot {
    name: String,
    bot_type: String,
}

pub async fn create(
    State(st): State<AppState>,
    a: AuthAccount,
    Json(b): Json<CreateBot>,
) -> Result<Json<BotDto>, AppError> {
    let name = b.name.trim();
    if name.is_empty() || name.chars().count() > 80 {
        return Err(AppError::BadRequest(
            "Name must be 1 to 80 characters".into(),
        ));
    }
    match bot_types::find(&b.bot_type) {
        Some(t) if t.status == "available" => {}
        _ => return Err(AppError::BadRequest("Bot type not available".into())),
    }
    let id = Uuid::new_v4();
    sqlx::query("INSERT INTO bots (id, account_id, bot_type, name) VALUES ($1, $2, $3, $4)")
        .bind(id)
        .bind(a.account_id)
        .bind(&b.bot_type)
        .bind(name)
        .execute(&st.db)
        .await?;
    Ok(Json(fetch_bot(&st, a.account_id, id).await?))
}

/// Managed-bot deep link (ADR 021, option 2) is not built yet: it needs the
/// phase-0 spike on Telegram Managed Bots. The token path below works today.
pub async fn telegram_link(
    _a: AuthAccount,
    Path(_id): Path<Uuid>,
) -> Result<Json<Value>, AppError> {
    Err(AppError::NotImplemented(
        "One-tap linking is not available yet. Paste a BotFather token instead.".into(),
    ))
}

#[derive(Deserialize)]
pub struct TokenBody {
    token: String,
}

pub async fn telegram_token(
    State(st): State<AppState>,
    a: AuthAccount,
    Path(id): Path<Uuid>,
    Json(b): Json<TokenBody>,
) -> Result<Json<BotDto>, AppError> {
    link_channel(&st, a.account_id, id, "telegram", b.token.trim()).await?;
    Ok(Json(fetch_bot(&st, a.account_id, id).await?))
}

/// Channel-agnostic link flow (ADR 021, 027). Only the adapter knows the channel.
///   1. identify: validate credentials (no side effects)
///   2. reject if that channel identity already belongs to another bot
///   3. register webhook with a fresh per-bot secret
///   4. store encrypted token + secret hash, mark bot active
pub async fn link_channel(
    st: &AppState,
    account_id: Uuid,
    bot_id: Uuid,
    channel: &str,
    token: &str,
) -> Result<(), AppError> {
    let bot = fetch_bot(st, account_id, bot_id).await?;
    let adapter = st
        .channels
        .get(channel)
        .ok_or_else(|| AppError::NotFound("Unknown channel".into()))?;
    if !bot_types::find(&bot.bot_type)
        .map(|t| t.channels.contains(&channel))
        .unwrap_or(false)
    {
        return Err(AppError::BadRequest(
            "This bot type does not support that channel".into(),
        ));
    }
    let creds = Credentials {
        token: token.to_string(),
    };

    let identity = adapter.identify(&creds).await?;

    let taken: Option<(Uuid,)> = sqlx::query_as(
        "SELECT bot_id FROM bot_channels WHERE channel = $1 AND external_id = $2 AND bot_id <> $3",
    )
    .bind(channel)
    .bind(&identity.external_id)
    .bind(bot_id)
    .fetch_optional(&st.db)
    .await?;
    if taken.is_some() {
        return Err(AppError::Conflict(
            "That bot is already linked to another ORDER-FLOW bot".into(),
        ));
    }

    let secret = random_token();
    let url = format!("{}/webhooks/{}", st.cfg.public_base_url, channel);
    if let Err(e) = adapter.register_webhook(&creds, &url, &secret).await {
        sqlx::query("UPDATE bots SET status = 'error' WHERE id = $1")
            .bind(bot_id)
            .execute(&st.db)
            .await?;
        return Err(e.into());
    }

    let mut tx = st.db.begin().await?;
    sqlx::query(
        "INSERT INTO bot_channels (id, bot_id, channel, external_id, display_name, token_enc, webhook_secret_hash, link_step)
         VALUES ($1, $2, $3, $4, $5, $6, $7, 'live')
         ON CONFLICT (bot_id, channel) DO UPDATE SET external_id = EXCLUDED.external_id,
            display_name = EXCLUDED.display_name, token_enc = EXCLUDED.token_enc,
            webhook_secret_hash = EXCLUDED.webhook_secret_hash, link_step = 'live'",
    )
    .bind(Uuid::new_v4())
    .bind(bot_id)
    .bind(channel)
    .bind(&identity.external_id)
    .bind(&identity.display_name)
    .bind(st.vault.encrypt(token))
    .bind(sha256_hex(&secret))
    .execute(&mut *tx)
    .await?;
    sqlx::query("UPDATE bots SET status = 'active' WHERE id = $1 AND account_id = $2")
        .bind(bot_id)
        .bind(account_id)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    tracing::info!(%bot_id, channel, "channel linked");
    Ok(())
}
