# Web chat widget channel

Design for the second channel (ADRs 052 to 056). Telegram stays as is; WhatsApp is deferred (051).

## Components and boundaries
```
Visitor browser (shop site or hosted chat page)
  widget.js (Shadow DOM)
      |  HTTPS JSON, Bearer visitor token       CORS only for the shop's allowed origins
      v
Backend  /web/v1/*   (routes/web.rs: public)     /bots/{id}/web*  (dashboard: signed-in seller)
  limits.rs  (in-memory rate limits, caps)
  web adapter (channel/web.rs): send_reply -> web_messages
      |  enqueue_event (same inbox as Telegram)
      v
  inbound_events --dispatcher--> n8n (HMAC, account_id, bot_id, channel "web") --reply--> adapter.send_reply
```
`web_sessions` and `web_messages` are the only new tables (migration 0002); `bot_channels` gets a `settings` JSON column (title, greeting, colour, allowed origins).

## Data flow
1. Widget loads `GET /web/v1/{key}/config` (title, greeting, colour; nothing else).
2. First message: `POST /web/v1/{key}/session` returns a visitor token (kept in localStorage per shop key).
3. `POST /web/v1/{key}/messages {text}` stores the message, enqueues an `inbound_events` row with `channel = web`, `conversation_id = session id`, answers `202`.
4. Dispatcher posts to n8n exactly as for Telegram. n8n replies in the response or via `/internal/send` with `channel: "web"` and the session id as `conversation_id`.
5. `send_reply` inserts an `out` row; the widget's `GET /web/v1/{key}/messages?after=N` poll shows it.

## Isolation between shops
Every public query is keyed by the bot resolved from the key and requires the session to belong to that bot. `send_reply` re-checks that the target session belongs to the bot that owns the credentials, so a wrong `conversation_id` from n8n cannot write into another shop's chat. The dashboard routes are account-scoped like the other bot routes (other accounts get 404).

## Failure modes
| Failure | Behaviour |
|---|---|
| n8n down or slow | Event retries with backoff (ADR 028). Poll returns `state: "delayed"` after repeated failed attempts and `"failed"` once retries run out; the widget says so and offers to resend. |
| Backend down | Widget shows "chat unavailable" and retries on the next open; host page unaffected. |
| Flood or abuse | 429 with Retry-After; shop cap returns 503; other shops unaffected (ADR 055). |
| Wrong origin | 403, no data; preflight refused. |
| Unknown, rotated or paused shop | 404, same body as any unknown key. |
| Lost visitor token | New session; old chat unreachable and purged after 30 days. |
| Backend restart | Limits reset; messages and sessions persist in Postgres. |

## Cost
Runs inside the existing backend process and Postgres. Storage is small text rows, purged after 30 days idle. Polling load is one indexed query per open widget per 2 to 8 seconds. No new paid service.

## Seller setup (dashboard API)
`POST /bots/{id}/web` (create, with allowed origins), `GET /bots/{id}/web` (snippet and chat link), `PATCH /bots/{id}/web` (settings), `POST /bots/{id}/web/rotate-key`. UI for these is a follow-up in the frontend.

## Not in this change
Frontend settings screen, typing indicators, attachments and voice, SSE, Cloudflare rate-limit rules (documented next step), customer-facing transcript export.
