# 052. Web chat is a ChannelAdapter, with JSON over HTTPS and short polling
Status: Accepted · Date: 2026-12-26 · Builds on [027](027-channel-adapter-pattern.md), [028](028-dispatcher-inbox-hmac-n8n.md)
## Context
Piyush chose Telegram plus a per-shop web chat widget for now; WhatsApp is deferred (051). A web visitor has no push address like a Telegram chat id, and the dispatcher is asynchronous: a message is stored, sent to n8n, and the reply is relayed later through `send_reply`. The widget must fit that flow without a second pipeline.
## Options
1. A separate web service with its own queue and n8n call. Duplicates dispatch, dedupe and retries.
2. A `web` adapter. Visitor messages go into `inbound_events` like Telegram updates. `send_reply` writes the reply to a Postgres outbox (`web_messages`). The widget reads it by polling.
3. As option 2, but with WebSocket or SSE to the browser.
## Decision
Option 2, with short polling (every 2 s while a reply is awaited, 8 s otherwise, paused when the tab is hidden). Messages in both directions live in `web_messages`, so a reload restores the conversation. Core code stays unchanged except for one extracted function, `dispatcher::enqueue_event`, shared by the Telegram webhook and the web route.
## Reason and trade-offs
Reuses dedupe, retries, HMAC, the n8n contract and `/internal/send` with no new moving parts, and runs on the free dev box. Polling costs one tiny query per open widget every few seconds; at tens of concurrent visitors this is negligible, and per-session poll limits (054) cap abuse. Latency is up to 2 s over the n8n time. SSE or WebSocket is the upgrade when concurrent visitors reach the hundreds; the outbox table already supports it, so only the read route changes (ADR 023 already reserves SSE).
