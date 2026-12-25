# 022. Rust backend is the control plane; n8n runs bot workflows
Status: Proposed · Date: 2026-12-22 · Supersedes [004](004-store-interface-sql-functions-and-subworkflows.md) and the router part of [006](006-bot-per-seller-with-shared-router.md); amends [009](009-webhook-ingestion-and-idempotency.md) and [012](012-secrets-handling.md)
## Context
PR #3 put the webhook router, token handling and the context-store interface in n8n and SQL functions. With a Rust backend and a web app, those responsibilities fit better in code.
## Options
1. n8n stays in charge of ingestion, tokens and the store; Rust only serves the web app.
2. Rust owns accounts, bots, secrets, Telegram ingestion, the context store API and tenancy. n8n only runs the bot logic (LLM, speech-to-text, MCP agent steps) and is called by Rust.
3. Drop n8n, write all bot logic in Rust.
## Decision
Option 2.
- **Rust:** auth, accounts, bots, bot types, token vault (encryption, ADR 012), one Telegram webhook endpoint keyed by `secret_token` with fast 200 and dedupe by `update_id` (ADR 009 logic, moved here), the context store API (`/internal/ctx/*`, tenancy enforced; SQL functions remain only as helpers inside the database), outbound Telegram calls for platform messages.
- **n8n:** per bot type workflows. Rust forwards a normalized event to n8n over an internal webhook signed with HMAC, with `account_id` and `bot_id`. n8n calls back the internal API for context and for sending replies. n8n never sees raw tokens or touches the database directly.
- Failure modes: n8n down means Rust queues events in Postgres (job table, `FOR UPDATE SKIP LOCKED`) and retries with backoff; the user sees bot status `degraded`.
## Reason and trade-offs
One place for security and tenancy rules, testable code, n8n kept for what it is good at (fast iteration on prompts and flows). Cost: one more hop per message and two services to run on 2 GB RAM. Option 3 is revisited if n8n memory becomes the bottleneck.
## Effects on earlier ADRs
004 superseded. 006: the "one bot per seller" decision stands; the router moves from n8n to Rust (superseded in that part). 009 and 012: same rules, implemented in Rust. 002, 005, 010, 011, 013, 014, 015: unchanged apart from `seller_id` becoming `account_id` (ADR 019).
