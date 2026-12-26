# Backend changelog

## 0.1.0 (unreleased)
- Axum service with health check, sqlx/Postgres migrations, cookie sessions (argon2id), account-scoped bots API matching the frontend client.
- `ChannelAdapter` trait, Registry, normalized `Message`; Telegram adapter (getMe, setWebhook with `secret_token`, inbound parsing for text and voice, sendMessage).
- Webhook inbox with dedupe, dispatcher with HMAC-signed calls to n8n, retries with backoff, reply relay, signed `/internal/send`.
- AES-256-GCM token vault; webhook secrets stored hashed.
- Dockerfile and compose (192 MB cap), example n8n echo workflow.
- ADRs 027 to 031.
- Telegram adapter retries a call once after a network failure or timeout (ADR 045).
- Web chat widget channel: `web` adapter (outbox in Postgres, short polling), public `/web/v1` API with per-shop public key, origin allow-list, anonymous hashed visitor sessions, rate limits and queue caps, embeddable `widget.js` and hosted chat page, seller setup API under `/bots/{id}/web` (migration 0002). `CLIENT_IP_HEADER` env var. ADRs 052 to 056.
- Order intake slice (migration 0003): `products`, `orders`, `bot_owners`, `owner_codes`; HMAC-signed `/internal/context`, `/internal/orders`, `/internal/orders/decide`, `/internal/owner/claim`; session-auth `/bots/{id}/products` and `/bots/{id}/owner-code`. New n8n workflow `order-intake-workflow.json` (built from `n8n/src`), replacing the echo example. CI now runs a Postgres service, the JS tests and a workflow staleness check. ADRs 059 to 063.
