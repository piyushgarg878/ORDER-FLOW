use axum::{
    body::Bytes,
    extract::State,
    http::{HeaderMap, StatusCode},
};
use serde::Deserialize;
use uuid::Uuid;

use crate::{
    channel::OutboundReply,
    crypto,
    dispatcher::{load_credentials, SIGNATURE_HEADER, TIMESTAMP_HEADER},
    error::AppError,
    state::AppState,
};

#[derive(Deserialize)]
struct SendBody {
    bot_id: Uuid,
    channel: Option<String>,
    conversation_id: String,
    text: String,
}

/// Check the HMAC signature and freshness of an n8n -> backend call (ADR 022, 028).
pub fn verify_signed(st: &AppState, headers: &HeaderMap, body: &[u8]) -> Result<(), AppError> {
    let ts: i64 = headers
        .get(TIMESTAMP_HEADER)
        .and_then(|v| v.to_str().ok())
        .and_then(|v| v.parse().ok())
        .ok_or(AppError::Unauthorized)?;
    let sig = headers
        .get(SIGNATURE_HEADER)
        .and_then(|v| v.to_str().ok())
        .ok_or(AppError::Unauthorized)?;
    let now = chrono::Utc::now().timestamp();
    if !crypto::verify(&st.cfg.n8n_hmac_secret, ts, now, body, sig, 300) {
        return Err(AppError::Unauthorized);
    }
    Ok(())
}

/// n8n -> backend: send a message through a bot's channel without ever seeing
/// its token (ADR 022). Same HMAC scheme as backend -> n8n.
pub async fn send(
    State(st): State<AppState>,
    headers: HeaderMap,
    body: Bytes,
) -> Result<StatusCode, AppError> {
    verify_signed(&st, &headers, &body)?;
    let b: SendBody =
        serde_json::from_slice(&body).map_err(|e| AppError::BadRequest(e.to_string()))?;
    let channel = b.channel.unwrap_or_else(|| "telegram".into());
    let adapter = st
        .channels
        .get(&channel)
        .ok_or_else(|| AppError::NotFound("Unknown channel".into()))?;
    let creds = load_credentials(&st, b.bot_id, &channel).await?;
    adapter
        .send_reply(&creds, &b.conversation_id, &OutboundReply { text: b.text })
        .await?;
    Ok(StatusCode::NO_CONTENT)
}
