//! Web chat adapter (ADR 052). There is no webhook: the visitor's messages come in
//! through `routes/web.rs`, and replies are written to the `web_messages` outbox that
//! the widget polls.

use std::time::Duration;

use async_trait::async_trait;
use axum::http::HeaderMap;
use sqlx::PgPool;
use uuid::Uuid;

use super::*;

const MAX_REPLY_CHARS: usize = 4000;

pub struct WebAdapter {
    db: PgPool,
}

impl WebAdapter {
    pub fn new(db: PgPool) -> Self {
        Self { db }
    }
}

#[async_trait]
impl ChannelAdapter for WebAdapter {
    fn kind(&self) -> &'static str {
        "web"
    }

    /// Never matches: `/webhooks/web` always answers 401.
    fn webhook_secret(&self, _headers: &HeaderMap) -> Option<String> {
        None
    }

    fn parse_inbound(&self, _body: &[u8]) -> Result<Option<Message>, ChannelError> {
        Err(ChannelError::Invalid("web chat has no webhook".into()))
    }

    /// `creds.token` is the shop's public key. It binds the reply to the owning bot:
    /// a conversation id from another shop matches no row (ADR 053).
    async fn send_reply(
        &self,
        creds: &Credentials,
        conversation_id: &str,
        reply: &OutboundReply,
    ) -> Result<(), ChannelError> {
        let session: Uuid = conversation_id
            .parse()
            .map_err(|_| ChannelError::Invalid("unknown conversation".into()))?;
        let text: String = reply.text.chars().take(MAX_REPLY_CHARS).collect();
        let n = sqlx::query(
            "INSERT INTO web_messages (session_id, direction, text)
             SELECT s.id, 'out', $3 FROM web_sessions s
             JOIN bot_channels c ON c.bot_id = s.bot_id AND c.channel = 'web'
             WHERE s.id = $1 AND c.external_id = $2",
        )
        .bind(session)
        .bind(&creds.token)
        .bind(text)
        .execute(&self.db)
        .await
        .map_err(|e| ChannelError::Upstream(e.to_string()))?
        .rows_affected();
        if n == 0 {
            return Err(ChannelError::Invalid("unknown conversation".into()));
        }
        Ok(())
    }

    async fn identify(&self, creds: &Credentials) -> Result<LinkedChannel, ChannelError> {
        Ok(LinkedChannel {
            external_id: creds.token.clone(),
            display_name: Some("Web chat".into()),
        })
    }

    async fn register_webhook(
        &self,
        _creds: &Credentials,
        _webhook_url: &str,
        _secret: &str,
    ) -> Result<(), ChannelError> {
        Ok(())
    }

    async fn unlink(&self, _creds: &Credentials) -> Result<(), ChannelError> {
        Ok(())
    }
}

/// Delete visitor sessions idle for 30 days; their messages go with them (ADR 054).
pub async fn purge_loop(db: PgPool) {
    loop {
        match sqlx::query(
            "DELETE FROM web_sessions WHERE last_seen_at < now() - interval '30 days'",
        )
        .execute(&db)
        .await
        {
            Ok(r) if r.rows_affected() > 0 => {
                tracing::info!(sessions = r.rows_affected(), "purged idle web sessions")
            }
            Ok(_) => {}
            Err(e) => tracing::warn!(error = %e, "web session purge failed"),
        }
        tokio::time::sleep(Duration::from_secs(3600)).await;
    }
}
