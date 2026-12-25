# 027. Messaging channels sit behind a ChannelAdapter trait
Status: Proposed · Date: 2026-12-22 · Builds on [022](022-rust-backend-control-plane-n8n-workflows.md)
## Context
Telegram is the first channel; WhatsApp and others will follow. Core logic (webhook route, dedupe, dispatch, link flow, n8n payload) must not change when a channel is added.
## Options
1. Telegram code inline in the webhook route and dispatcher; refactor when WhatsApp arrives.
2. A `ChannelAdapter` trait plus a normalized `Message` type; core only sees those. Adapters registered by key in a `Registry`.
3. Run each channel as a separate service. Overbuilt for a 2 GB host.
## Decision
Option 2. `backend/src/channel/mod.rs` defines the trait: `kind`, `webhook_secret` (pull the per-bot secret out of the request), `parse_inbound` (raw body to `Option<Message>`), `send_reply`, `identify` (validate credentials, no side effects), `register_webhook`, `unlink`. One generic route `POST /webhooks/{channel}` and one generic `link_channel` function serve every adapter. The normalized `Message` (channel, event_id, conversation_id, sender, kind text/voice/other, text, media, sent_at) is also what n8n receives, so workflows are channel-neutral. `bot_channels.channel` stores the adapter key. Adding a channel is one file plus one `register` line; the bot type descriptor lists which channels it supports.
## Reason and trade-offs
Core stays small and testable with fake adapters. Cost: the trait is shaped by Telegram's needs (one shared secret per bot, JSON webhook); WhatsApp Cloud API verifies with an HMAC of the body and a GET handshake, so `webhook_secret` may become a richer `verify(headers, body)` when that adapter is built. That change touches only the trait and the webhook route, which is why it is cheap to make later.
