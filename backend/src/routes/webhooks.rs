use axum::{
    body::Bytes,
    extract::{Path, State},
    http::{HeaderMap, StatusCode},
};
use uuid::Uuid;

use crate::{crypto::sha256_hex, error::AppError, state::AppState};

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

    let inserted = sqlx::query(
        "INSERT INTO inbound_events (id, bot_id, channel, event_id, message)
         VALUES ($1, $2, $3, $4, $5) ON CONFLICT (bot_id, channel, event_id) DO NOTHING",
    )
    .bind(Uuid::new_v4())
    .bind(bot_id)
    .bind(&channel)
    .bind(&msg.event_id)
    .bind(sqlx::types::Json(&msg))
    .execute(&st.db)
    .await?
    .rows_affected();
    if inserted > 0 {
        st.wake.notify_one();
    }
    Ok(StatusCode::OK)
}
