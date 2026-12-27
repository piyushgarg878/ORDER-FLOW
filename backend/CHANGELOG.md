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
- ORDER-INTAKE-ENGINE (migration 0004): new `order_intake_engine` module, signed `POST /internal/intake/parse`, table `intake_parses`, `orders.intake_parse_id`. LLM (Anthropic or OpenAI-compatible, `INTAKE_*` settings) returns items only; strict validation, catalog mapping, unit conversion, per-shop daily cap, circuit breaker, stored metadata, 90-day raw text retention. n8n workflow calls it and falls back to the rule-based parser. Configure server env gains `INTAKE_API_KEY` handling. ADRs 065 to 071.
- ORDER-INTAKE-ENGINE: `openrouter` provider (OpenAI-compatible, routing limited to endpoints that support structured outputs), `openrouter` choice and model-id check in Configure server env. ADR 072.
- ORDER-INTAKE-ENGINE: `GET /bots/{id}/intake-parses` (session auth) and Server ops task `intake-eval`. ADR 073.
- Dashboard reads: `GET /bots/{id}/orders` (status filter, paging by order number, per-status counts) and `GET /bots/{id}/owners`. ADR 076.
- ORDER-INTAKE-ENGINE: ambiguous items ("2 soap" with two soaps) now always produce a question, decided in code; wrong-unit replies name the catalog unit. ADR 075.

## Server power workflow (ADR 074)
- New manual workflow `Server power` (status / stop / start). Stopping never terminates. Needs `ec2:StopInstances`, added to `infra/github-oidc/setup.sh` (re-run it once).
