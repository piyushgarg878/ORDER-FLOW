use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use uuid::Uuid;

use crate::{crypto::sha256_hex, dispatcher::enqueue_event, error::AppError, state::AppState};

/// One endpoint for every channel: `/webhooks/{channel}` (ADR 009, 022, 027).
/// Verify, parse into the normalized Message, store, answer fast. The
/// dispatcher does the slow work. Telegram retries are absorbed by the
/// unique (bot_id, channel, event_id) key.
pub async fn inbound(
    State(st): State<AppState>,
    Path(channel): Path<String>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, AppError> {
    let adapter = st
        .channels
        .get(&channel)
        .ok_or_else(|| AppError::NotFound("Unknown channel".into()))?;

    // Unknown or missing secret: 401 and nothing else happens.
    let secret = adapter
        .webhook_secret(&headers)
        .ok_or(AppError::Unauthorized)?;
    let bot: Option<(Uuid,)> = sqlx::query_as(
        "SELECT c.bot_id FROM bot_channels c JOIN bots b ON b.id = c.bot_id
         WHERE c.channel = $1 AND c.webhook_secret_hash = $2 AND b.status = 'active'",
    )
    .bind(&channel)
    .bind(sha256_hex(&secret))
    .fetch_optional(&st.db)
    .await?;
    let (bot_id,) = bot.ok_or(AppError::Unauthorized)?;

    let Some(msg) = adapter.parse_inbound(&body)? else {
        return Ok(StatusCode::OK);
    };

    enqueue_event(&st, bot_id, &channel, &msg).await?;
    Ok(StatusCode::OK)
}
