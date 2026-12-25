# ORDER-FLOW backend

Rust + Axum control plane (ADR [018](../docs/decisions/), 022, 027 to 031). It owns accounts, bots, secrets, channel ingestion and the hand-off to n8n.

```
Customer ─► Telegram ─► POST /webhooks/telegram ─► inbound_events (Postgres) ─► dispatcher
                                  │ verify secret, parse via adapter,    │ HMAC-signed JSON
                                  │ dedupe, answer 200 fast              ▼
Customer ◄─ Telegram ◄─ adapter.send_reply ◄─ {"reply":{"text"}} ◄──── n8n workflow
                                      ▲                                    │ or async:
                                      └──────── POST /internal/send ◄──────┘ (signed)
```

## Channel adapters (how to add WhatsApp)

Core code only knows the `ChannelAdapter` trait and the normalized `Message` (`src/channel/mod.rs`). To add a channel: create `src/channel/<name>.rs` implementing the trait, add one `.register(...)` line in `Registry::with_defaults`, and list the channel in the bot type's `channels` (`src/bot_types.rs`). The webhook route, link flow, dispatcher and n8n payload need no change. Telegram is `src/channel/telegram.rs`.

## Endpoints

Matches the frontend contract (`frontend/src/lib/api/types.ts`); the Next.js `/api` rewrite strips the prefix.

| Route | Notes |
|---|---|
| `GET /health` | Liveness plus a database round trip |
| `POST /auth/login`, `POST /auth/logout`, `GET /me` | Cookie session; `/me` is 401 when signed out |
| `GET /bot-types` | Registry (order-flow available, others coming soon) |
| `GET /bots`, `POST /bots`, `GET /bots/{id}` | Always scoped to the signed-in account; other accounts get 404 |
| `POST /bots/{id}/telegram/token` | Link with a BotFather token (works today) |
| `POST /bots/{id}/telegram/link` | One-tap managed bot link: 501 until the Managed Bots spike (ADR 031) |
| `POST /webhooks/{channel}` | Public; authenticated by the per-bot secret header |
| `POST /internal/send` | n8n to backend, HMAC-signed |

## n8n contract

Backend to n8n: `POST N8N_WEBHOOK_URL` with headers `X-OrderFlow-Timestamp` and `X-OrderFlow-Signature: sha256=hex(HMAC_SHA256(secret, "<timestamp>.<raw body>"))`. Body:

```json
{"version":1,"event_id":"<uuid>","account_id":"<uuid>","bot_id":"<uuid>","bot_type":"order_flow","channel":"telegram",
 "message":{"channel":"telegram","event_id":"501","message_id":"9","conversation_id":"4242",
   "sender":{"id":"77","name":"Ravi","username":null},"kind":"text","text":"2 kg rice","media":null,"sent_at":"2023-11-14T22:13:20Z"}}
```

n8n answers 2xx. If the body is `{"reply":{"text":"..."}}` the backend relays it to the customer. Otherwise n8n can reply later with `POST /internal/send` `{"bot_id","conversation_id","text"}` signed the same way. Delivery is at-least-once: make workflows idempotent on `event_id`. A ready example is in [`n8n/echo-workflow.json`](n8n/echo-workflow.json) (see [`n8n/README.md`](n8n/README.md)).

## Run locally

```
cp .env.example .env     # fill in; never commit
export $(grep -v '^#' .env | xargs)
cargo run                                   # migrates, listens on :8080
printf '%s\n' 'a-long-password' | cargo run -- create-account you@example.com
```

Then in `frontend/.env.local`: `NEXT_PUBLIC_API_MODE=http`, `BACKEND_URL=http://localhost:8080`. Telegram needs a public HTTPS `PUBLIC_BASE_URL` (a tunnel) to deliver webhooks.

## Tests

```
cargo test                                                        # unit tests
TEST_DATABASE_URL=postgres://user:pw@localhost/test cargo test    # plus end-to-end
```

The end-to-end test (`tests/e2e.rs`) uses a real Postgres with fake Telegram and n8n servers and covers login, CSRF origin check, tenant isolation, linking (including duplicate bot), webhook auth, dedupe, signed dispatch, reply relay, `/internal/send` and logout. It truncates the `accounts` table, so point it at a throwaway database.

## Deploy

See [DEPLOY.md](DEPLOY.md). Change history: [CHANGELOG.md](CHANGELOG.md).
