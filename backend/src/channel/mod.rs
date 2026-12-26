//! Channel adapter pattern (ADR 027).
//!
//! Core logic (webhook route, dispatcher, link flow) only talks to the
//! [`ChannelAdapter`] trait and the normalized [`Message`]. Adding WhatsApp or
//! another app means one new file implementing the trait plus one line in
//! [`Registry::with_defaults`]; nothing in core changes.

pub mod telegram;
pub mod web;

use std::{collections::HashMap, sync::Arc};

use async_trait::async_trait;
use axum::http::HeaderMap;
use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

#[derive(Debug, thiserror::Error)]
pub enum ChannelError {
    /// The caller supplied something unusable (bad token, malformed payload).
    #[error("{0}")]
    Invalid(String),
    /// The channel's API failed or is unreachable.
    #[error("channel API error: {0}")]
    Upstream(String),
}

/// Who sent a message, in channel-neutral terms.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Sender {
    pub id: String,
    pub name: Option<String>,
    pub username: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum MessageKind {
    Text,
    Voice,
    Other,
}

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct MediaRef {
    pub kind: String,
    /// Channel-specific handle used later to download the file.
    pub file_id: String,
    pub mime: Option<String>,
    pub duration_secs: Option<u32>,
}

/// The normalized inbound message every adapter produces. This is also the
/// payload shape n8n receives (inside the signed envelope).
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
pub struct Message {
    pub channel: String,
    /// Unique per channel event; the dedupe key (Telegram `update_id`).
    pub event_id: String,
    pub message_id: String,
    /// Where replies go (Telegram chat id).
    pub conversation_id: String,
    pub sender: Sender,
    pub kind: MessageKind,
    pub text: Option<String>,
    pub media: Option<MediaRef>,
    pub sent_at: Option<DateTime<Utc>>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OutboundReply {
    pub text: String,
}

/// Secret channel credentials. Deliberately not `Debug`/`Serialize`.
pub struct Credentials {
    pub token: String,
}

pub struct LinkedChannel {
    pub external_id: String,
    pub display_name: Option<String>,
}

#[async_trait]
pub trait ChannelAdapter: Send + Sync {
    /// Registry key and URL segment: `/webhooks/{kind}`.
    fn kind(&self) -> &'static str;

    /// Verify step 1: pull the per-bot secret the channel sent out of the
    /// request. Core hashes it and looks up the bot; no match means 401.
    fn webhook_secret(&self, headers: &HeaderMap) -> Option<String>;

    /// Parse a raw webhook body. `Ok(None)` means a valid update we do not act
    /// on (edits, joins, ...): acknowledge and ignore.
    fn parse_inbound(&self, body: &[u8]) -> Result<Option<Message>, ChannelError>;

    /// Send a reply to a conversation.
    async fn send_reply(
        &self,
        creds: &Credentials,
        conversation_id: &str,
        reply: &OutboundReply,
    ) -> Result<(), ChannelError>;

    /// Link step 1: validate credentials and learn the channel-side identity.
    /// Has no side effects, so core can reject conflicts before step 2.
    async fn identify(&self, creds: &Credentials) -> Result<LinkedChannel, ChannelError>;

    /// Link step 2: register our webhook. `secret` is the random per-bot value
    /// the channel must echo on every webhook call.
    async fn register_webhook(
        &self,
        creds: &Credentials,
        webhook_url: &str,
        secret: &str,
    ) -> Result<(), ChannelError>;

    /// Remove the webhook (best effort).
    async fn unlink(&self, creds: &Credentials) -> Result<(), ChannelError>;
}

#[derive(Clone, Default)]
pub struct Registry {
    adapters: HashMap<&'static str, Arc<dyn ChannelAdapter>>,
}

impl Registry {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn register(mut self, a: Arc<dyn ChannelAdapter>) -> Self {
        self.adapters.insert(a.kind(), a);
        self
    }

    pub fn get(&self, kind: &str) -> Option<Arc<dyn ChannelAdapter>> {
        self.adapters.get(kind).cloned()
    }

    /// The adapters shipped today. Add new channels here.
    pub fn with_defaults(telegram_api_base: &str, db: sqlx::PgPool) -> Self {
        Self::new()
            .register(Arc::new(telegram::TelegramAdapter::new(telegram_api_base)))
            .register(Arc::new(web::WebAdapter::new(db)))
    }
}
