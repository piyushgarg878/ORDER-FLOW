# 028. Dispatcher: inbox table, signed HTTP to n8n, reply relayed by the backend
Status: Proposed · Date: 2026-12-22 · Implements [009](009-webhook-ingestion-and-idempotency.md) and [022](022-rust-backend-control-plane-n8n-workflows.md)
## Context
Telegram needs a fast 200 and retries on failure. n8n may be slow or down. n8n must never hold bot tokens.
## Options
1. Call n8n inside the webhook request. Slow, and a n8n outage loses messages.
2. In-memory channel to a worker. Loses events on restart.
3. Store each event in Postgres (`inbound_events`, unique `(bot_id, channel, event_id)`), answer 200, and let a worker claim rows with `FOR UPDATE SKIP LOCKED`.
## Decision
Option 3. The worker claims one due row (a 60 second lease makes crashed work reappear), POSTs a JSON envelope `{version, event_id, account_id, bot_id, bot_type, channel, message}` to `N8N_WEBHOOK_URL`, and on failure retries with exponential backoff (10 s, 20 s, 40 s, ...) up to 6 attempts, then marks the row `failed`. Signing: headers `X-OrderFlow-Timestamp` and `X-OrderFlow-Signature: sha256=HMAC(secret, "{timestamp}.{body}")`; receivers reject skew over 5 minutes. Reply path: if n8n answers 2xx with `{"reply":{"text":"..."}}` the backend sends it through the adapter (synchronous echo style). For asynchronous flows n8n calls `POST /internal/send` with the same signature scheme and gives `bot_id`, `conversation_id`, `text`; the backend adds the token. A failed reply relay is recorded in `last_error` but not retried, so the workflow is not run twice.
## Reason and trade-offs
Nothing is lost when n8n is down; no extra service (ADR 025). Delivery to n8n is at-least-once, so workflows must be idempotent on `event_id`. One shared HMAC secret for all bots for now; per-bot secrets can follow. No `degraded` status yet: a stuck queue is visible in `inbound_events`.
