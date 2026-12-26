//! Telegram adapter: Bot API over HTTPS, webhook with `secret_token`.

use async_trait::async_trait;
use axum::http::HeaderMap;
use chrono::{TimeZone, Utc};
use serde::Deserialize;
use serde_json::{json, Value};

use super::*;

pub struct TelegramAdapter {
    http: reqwest::Client,
    api_base: String,
}

impl TelegramAdapter {
    pub fn new(api_base: &str) -> Self {
        Self {
            http: reqwest::Client::builder()
                .timeout(std::time::Duration::from_secs(15))
                .build()
                .expect("http client"),
            api_base: api_base.trim_end_matches('/').to_string(),
        }
    }

    /// Call a Bot API method. Errors never contain the URL, which embeds the token.
    async fn call(&self, token: &str, method: &str, body: Value) -> Result<Value, ChannelError> {
        let url = format!("{}/bot{}/{}", self.api_base, token, method);
        // One retry on a network failure or timeout (nothing reached Telegram's API logic yet).
        // Safe for every method we use: getMe, setWebhook and deleteWebhook are idempotent, and a
        // timed-out sendMessage is rare enough that a duplicate beats a lost reply.
        let mut attempt = 0;
        let resp = loop {
            attempt += 1;
            match self.http.post(&url).json(&body).send().await {
                Ok(r) => break r,
                Err(e) if attempt < 2 => {
                    tracing::warn!(method, error = %e.without_url(), "telegram call failed, retrying once");
                    tokio::time::sleep(std::time::Duration::from_millis(500)).await;
                }
                Err(e) => return Err(ChannelError::Upstream(e.without_url().to_string())),
            }
        };
        let status = resp.status();
        let v: Value = resp.json().await.map_err(|e| {
            ChannelError::Upstream(format!("bad response ({status}): {}", e.without_url()))
        })?;
        if v["ok"].as_bool() == Some(true) {
            Ok(v["result"].clone())
        } else {
            let desc = v["description"]
                .as_str()
                .unwrap_or("unknown error")
                .to_string();
            if status.as_u16() == 401 || status.as_u16() == 404 {
                Err(ChannelError::Invalid(format!(
                    "Telegram rejected the token: {desc}"
                )))
            } else {
                Err(ChannelError::Upstream(format!("{method}: {desc}")))
            }
        }
    }
}

/// BotFather tokens look like `123456789:AA...` (digits, colon, 30+ url-safe chars).
pub fn looks_like_token(t: &str) -> bool {
    match t.split_once(':') {
        Some((id, secret)) => {
            !id.is_empty()
                && id.chars().all(|c| c.is_ascii_digit())
                && secret.len() >= 20
                && secret
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '_' || c == '-')
        }
        None => false,
    }
}

#[derive(Deserialize)]
struct Update {
    update_id: i64,
    message: Option<TgMessage>,
}
#[derive(Deserialize)]
struct TgMessage {
    message_id: i64,
    date: Option<i64>,
    chat: TgChat,
    from: Option<TgUser>,
    text: Option<String>,
    caption: Option<String>,
    voice: Option<TgVoice>,
}
#[derive(Deserialize)]
struct TgChat {
    id: i64,
}
#[derive(Deserialize)]
struct TgUser {
    id: i64,
    first_name: Option<String>,
    last_name: Option<String>,
    username: Option<String>,
    is_bot: Option<bool>,
}
#[derive(Deserialize)]
struct TgVoice {
    file_id: String,
    duration: Option<u32>,
    mime_type: Option<String>,
}

#[async_trait]
impl ChannelAdapter for TelegramAdapter {
    fn kind(&self) -> &'static str {
        "telegram"
    }

    fn webhook_secret(&self, headers: &HeaderMap) -> Option<String> {
        headers
            .get("x-telegram-bot-api-secret-token")
            .and_then(|v| v.to_str().ok())
            .map(str::to_string)
    }

    fn parse_inbound(&self, body: &[u8]) -> Result<Option<Message>, ChannelError> {
        let u: Update = serde_json::from_slice(body)
            .map_err(|e| ChannelError::Invalid(format!("malformed update: {e}")))?;
        let Some(m) = u.message else { return Ok(None) };
        // Bots do not talk to bots; also avoids reply loops.
        if m.from.as_ref().and_then(|f| f.is_bot) == Some(true) {
            return Ok(None);
        }
        let (kind, text, media) = if let Some(t) = m.text {
            (MessageKind::Text, Some(t), None)
        } else if let Some(v) = m.voice {
            (
                MessageKind::Voice,
                m.caption,
                Some(MediaRef {
                    kind: "voice".into(),
                    file_id: v.file_id,
                    mime: v.mime_type,
                    duration_secs: v.duration,
                }),
            )
        } else {
            (MessageKind::Other, m.caption, None)
        };
        let sender = match m.from {
            Some(f) => Sender {
                id: f.id.to_string(),
                name: match (f.first_name, f.last_name) {
                    (Some(a), Some(b)) => Some(format!("{a} {b}")),
                    (a, b) => a.or(b),
                },
                username: f.username,
            },
            None => Sender {
                id: m.chat.id.to_string(),
                name: None,
                username: None,
            },
        };
        Ok(Some(Message {
            channel: "telegram".into(),
            event_id: u.update_id.to_string(),
            message_id: m.message_id.to_string(),
            conversation_id: m.chat.id.to_string(),
            sender,
            kind,
            text,
            media,
            sent_at: m.date.and_then(|d| Utc.timestamp_opt(d, 0).single()),
        }))
    }

    async fn send_reply(
        &self,
        creds: &Credentials,
        conversation_id: &str,
        reply: &OutboundReply,
    ) -> Result<(), ChannelError> {
        // Telegram caps messages at 4096 chars; truncate on a char boundary.
        let text: String = reply.text.chars().take(4096).collect();
        self.call(
            &creds.token,
            "sendMessage",
            json!({ "chat_id": conversation_id, "text": text }),
        )
        .await
        .map(|_| ())
    }

    async fn identify(&self, creds: &Credentials) -> Result<LinkedChannel, ChannelError> {
        if !looks_like_token(&creds.token) {
            return Err(ChannelError::Invalid(
                "That does not look like a BotFather token".into(),
            ));
        }
        let me = self.call(&creds.token, "getMe", json!({})).await?;
        let id = me["id"]
            .as_i64()
            .ok_or_else(|| ChannelError::Upstream("getMe returned no id".into()))?;
        Ok(LinkedChannel {
            external_id: id.to_string(),
            display_name: me["username"].as_str().map(str::to_string),
        })
    }

    async fn register_webhook(
        &self,
        creds: &Credentials,
        webhook_url: &str,
        secret: &str,
    ) -> Result<(), ChannelError> {
        self.call(
            &creds.token,
            "setWebhook",
            json!({
                "url": webhook_url,
                "secret_token": secret,
                "allowed_updates": ["message"],
                "drop_pending_updates": true,
            }),
        )
        .await
        .map(|_| ())
    }

    async fn unlink(&self, creds: &Credentials) -> Result<(), ChannelError> {
        self.call(&creds.token, "deleteWebhook", json!({}))
            .await
            .map(|_| ())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn adapter() -> TelegramAdapter {
        TelegramAdapter::new("https://api.telegram.org")
    }

    #[test]
    fn parses_text_message() {
        let body = br#"{"update_id":10,"message":{"message_id":5,"date":1700000000,
            "chat":{"id":42,"type":"private"},
            "from":{"id":7,"is_bot":false,"first_name":"Asha","last_name":"K","username":"asha"},
            "text":"2 kg rice"}}"#;
        let m = adapter().parse_inbound(body).unwrap().unwrap();
        assert_eq!(m.event_id, "10");
        assert_eq!(m.conversation_id, "42");
        assert_eq!(m.kind, MessageKind::Text);
        assert_eq!(m.text.as_deref(), Some("2 kg rice"));
        assert_eq!(m.sender.name.as_deref(), Some("Asha K"));
        assert!(m.sent_at.is_some());
    }

    #[test]
    fn parses_voice_message() {
        let body = br#"{"update_id":11,"message":{"message_id":6,"chat":{"id":42},
            "from":{"id":7,"is_bot":false,"first_name":"A"},
            "voice":{"file_id":"abc","duration":3,"mime_type":"audio/ogg"}}}"#;
        let m = adapter().parse_inbound(body).unwrap().unwrap();
        assert_eq!(m.kind, MessageKind::Voice);
        assert_eq!(m.media.unwrap().file_id, "abc");
    }

    #[test]
    fn ignores_non_message_updates_and_bots() {
        assert!(adapter()
            .parse_inbound(br#"{"update_id":1,"edited_message":{}}"#)
            .unwrap()
            .is_none());
        let bot = br#"{"update_id":2,"message":{"message_id":1,"chat":{"id":1},"from":{"id":9,"is_bot":true},"text":"hi"}}"#;
        assert!(adapter().parse_inbound(bot).unwrap().is_none());
    }

    #[test]
    fn rejects_garbage() {
        assert!(adapter().parse_inbound(b"not json").is_err());
    }

    #[test]
    fn token_shape() {
        assert!(looks_like_token(
            "123456789:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw"
        ));
        assert!(!looks_like_token("nope"));
        assert!(!looks_like_token("abc:AAHdqTcvCH1vGWJxfSeofSAs0K5PALDsaw"));
    }
}
