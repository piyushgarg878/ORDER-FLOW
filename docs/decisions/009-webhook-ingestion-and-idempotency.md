# 009. Webhook ingestion: secret header, fast 200, dedupe by update_id
Status: Proposed · Date: 2026-12-22
## Context
Server has no inbound ports; Cloudflare Tunnel exposes n8n over HTTPS, which Telegram webhooks accept. Telegram retries when it gets a non-2xx or a slow answer, so duplicates are normal.
## Options
1. Long polling from n8n. Works, but a long-lived loop per bot wastes memory.
2. Webhook, process inline, answer after work.
3. Webhook that verifies the secret header, writes the raw update to an inbox table with a unique `(bot_id, update_id)`, answers 200 at once, and processes from there.
## Decision
Option 3. Unknown or missing secret returns 401 with no processing. The unique key makes retries harmless. Failed processing keeps the row with an error and a retry counter, so nothing is silently lost.
## Reason and trade-offs
Cheap, resilient, and the inbox doubles as an audit trail. Cost: one extra insert per message and a small cleanup job (ADR 014).
