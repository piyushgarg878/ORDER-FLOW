//! Dispatcher (ADR 022, 028): drains `inbound_events`, posts each normalized
//! message to n8n with an HMAC signature, and relays n8n's reply back through
//! the channel adapter. At-least-once toward n8n; retries use exponential backoff.

use std::time::Duration;

use serde::Deserialize;
use serde_json::json;
use uuid::Uuid;

use crate::{
    channel::{Credentials, Message, OutboundReply},
    crypto,
    error::AppError,
    state::AppState,
};

pub const SIGNATURE_HEADER: &str = "x-orderflow-signature";
pub const TIMESTAMP_HEADER: &str = "x-orderflow-timestamp";
const MAX_ATTEMPTS: i32 = 6;
/// A claimed event is invisible to other workers for this long (crash recovery).
const LEASE_SECS: i64 = 60;

pub async fn load_credentials(
    st: &AppState,
    bot_id: Uuid,
    channel: &str,
) -> Result<Credentials, AppError> {
    let row: Option<(Vec<u8>,)> =
        sqlx::query_as("SELECT token_enc FROM bot_channels WHERE bot_id = $1 AND channel = $2")
            .bind(bot_id)
            .bind(channel)
            .fetch_optional(&st.db)
            .await?;
    let (blob,) =
        row.ok_or_else(|| AppError::NotFound("Bot is not linked to that channel".into()))?;
    Ok(Credentials {
        token: st.vault.decrypt(&blob)?,
    })
}

/// Store a normalized message in the inbox (deduped) and wake the dispatcher.
/// Shared by every channel's inbound route. Returns true when the event was new.
pub async fn enqueue_event(
    st: &AppState,
    bot_id: Uuid,
    channel: &str,
    msg: &Message,
) -> Result<bool, sqlx::Error> {
    let inserted = sqlx::query(
        "INSERT INTO inbound_events (id, bot_id, channel, event_id, message)
         VALUES ($1, $2, $3, $4, $5) ON CONFLICT (bot_id, channel, event_id) DO NOTHING",
    )
    .bind(Uuid::new_v4())
    .bind(bot_id)
    .bind(channel)
    .bind(&msg.event_id)
    .bind(sqlx::types::Json(msg))
    .execute(&st.db)
    .await?
    .rows_affected();
    if inserted > 0 {
        st.wake.notify_one();
    }
    Ok(inserted > 0)
}

#[derive(sqlx::FromRow)]
struct Claimed {
    id: Uuid,
    bot_id: Uuid,
    channel: String,
    message: sqlx::types::Json<Message>,
    attempts: i32,
}

#[derive(Deserialize)]
struct N8nReply {
    reply: Option<ReplyBody>,
}
#[derive(Deserialize)]
struct ReplyBody {
    text: String,
}

pub async fn run(st: AppState) {
    if st.cfg.n8n_webhook_url.is_none() {
        tracing::warn!("N8N_WEBHOOK_URL not set: events are stored but not dispatched");
    }
    loop {
        if st.cfg.n8n_webhook_url.is_some() {
            match claim(&st).await {
                Ok(Some(ev)) => {
                    process(&st, ev).await;
                    continue; // drain before sleeping
                }
                Ok(None) => {}
                Err(e) => tracing::error!(error = %e, "dispatcher claim failed"),
            }
        }
        // Wake on new events, or poll for retries that became due.
        let _ = tokio::time::timeout(Duration::from_secs(5), st.wake.notified()).await;
    }
}

async fn claim(st: &AppState) -> Result<Option<Claimed>, sqlx::Error> {
    sqlx::query_as::<_, Claimed>(
        "UPDATE inbound_events SET attempts = attempts + 1,
             next_attempt_at = now() + make_interval(secs => $1), updated_at = now()
         WHERE id = (SELECT id FROM inbound_events WHERE status = 'pending' AND next_attempt_at <= now()
                     ORDER BY next_attempt_at FOR UPDATE SKIP LOCKED LIMIT 1)
         RETURNING id, bot_id, channel, message, attempts",
    )
    .bind(LEASE_SECS as f64)
    .fetch_optional(&st.db)
    .await
}

async fn process(st: &AppState, ev: Claimed) {
    match deliver(st, &ev).await {
        Ok(reply_err) => {
            let _ = sqlx::query("UPDATE inbound_events SET status = 'done', last_error = $2, updated_at = now() WHERE id = $1")
                .bind(ev.id)
                .bind(reply_err)
                .execute(&st.db)
                .await;
        }
        Err(e) => {
            let give_up = ev.attempts >= MAX_ATTEMPTS;
            tracing::warn!(event = %ev.id, attempts = ev.attempts, give_up, error = %e, "dispatch failed");
            let backoff = 5i64 * (1i64 << ev.attempts.min(10)); // 10s, 20s, 40s ...
            let _ = sqlx::query(
                "UPDATE inbound_events SET status = $2, last_error = $3,
                     next_attempt_at = now() + make_interval(secs => $4), updated_at = now() WHERE id = $1",
            )
            .bind(ev.id)
            .bind(if give_up { "failed" } else { "pending" })
            .bind(e.to_string())
            .bind(backoff as f64)
            .execute(&st.db)
            .await;
        }
    }
}

/// Returns `Ok(Some(msg))` when n8n succeeded but relaying its reply failed
/// (not retried, to avoid re-running the workflow), `Ok(None)` on full success.
async fn deliver(st: &AppState, ev: &Claimed) -> anyhow::Result<Option<String>> {
    let url = st
        .cfg
        .n8n_webhook_url
        .as_deref()
        .expect("checked by caller");
    let (account_id, bot_type): (Uuid, String) =
        sqlx::query_as("SELECT account_id, bot_type FROM bots WHERE id = $1")
            .bind(ev.bot_id)
            .fetch_one(&st.db)
            .await?;

    let payload = json!({
        "version": 1,
        "event_id": ev.id,
        "account_id": account_id,
        "bot_id": ev.bot_id,
        "bot_type": bot_type,
        "channel": ev.channel,
        "message": ev.message.0,
    });
    let body = serde_json::to_vec(&payload)?;
    let ts = chrono::Utc::now().timestamp();
    let resp = st
        .http
        .post(url)
        .header("content-type", "application/json")
        .header(TIMESTAMP_HEADER, ts.to_string())
        .header(
            SIGNATURE_HEADER,
            crypto::sign(&st.cfg.n8n_hmac_secret, ts, &body),
        )
        .body(body)
        .timeout(Duration::from_secs(30))
        .send()
        .await
        .map_err(|e| anyhow::anyhow!("n8n unreachable: {}", e.without_url()))?;
    anyhow::ensure!(resp.status().is_success(), "n8n returned {}", resp.status());

    // An empty or non-JSON body means "no synchronous reply" (n8n may call /internal/send later).
    let text = resp.text().await.unwrap_or_default();
    let reply = serde_json::from_str::<N8nReply>(&text)
        .ok()
        .and_then(|r| r.reply);
    let Some(reply) = reply.filter(|r| !r.text.trim().is_empty()) else {
        return Ok(None);
    };

    let relay = async {
        let adapter = st
            .channels
            .get(&ev.channel)
            .ok_or_else(|| anyhow::anyhow!("no adapter for {}", ev.channel))?;
        let creds = load_credentials(st, ev.bot_id, &ev.channel)
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))?;
        adapter
            .send_reply(
                &creds,
                &ev.message.conversation_id,
                &OutboundReply { text: reply.text },
            )
            .await
            .map_err(|e| anyhow::anyhow!("{e}"))
    };
    Ok(relay.await.err().map(|e| format!("reply failed: {e}")))
}
