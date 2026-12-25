# Build Plan: Context Store and Telegram Seller-Data Bot

Status: draft v0.2 (seller-based, hosted Postgres, managed bots) · Nothing here is implemented yet. Each phase ends with a short demo and a changelog entry.

Ground rules (from project rules)
- Every non-trivial choice gets an ADR in `docs/decisions/` before or with the code.
- Anything done on the server (`/opt/order-flow`) is scripted, documented in `/opt/order-flow/README.md` and logged in its `CHANGELOG.md`; no hand edits that are not written down.
- Secrets never in git, chat or logs.
- Branches: `feature/…`, `infra/…`, `docs/…`; base `dev`.

## Phase 0: Foundations (about 1 week)
| Task | Output |
|---|---|
| Measure the server: RAM, disk, n8n version, running containers | Baseline note in server README |
| Create the Neon Free project in the region nearest ap-southeast-2; save the pooled connection string as a server environment secret (never in git or chat); verify `pg_trgm` and JSONB | ADR 015 confirmed or amended; README note |
| Measure latency from the EC2 box: warm query, and first query after 5+ idle minutes | Numbers in the server README |
| Spike: one n8n Webhook receiving two test bots, routed by secret header; confirm 200 within 1 s | ADR 006 confirmed or amended |
| Spike: Telegram Managed Bots end to end (create child bot, fetch token, set webhook, send message, rotate token) | ADR 017 confirmed or amended; BotFather fallback decided |
| Backup job (daily `pg_dump` to object storage, 7 daily + 4 weekly copies) and a restore test into a scratch database | Script + README section |
| Usage alerts at 70 percent of Neon storage and compute-hour limits | Alert workflow |
| Server README and CHANGELOG skeleton under `/opt/order-flow` | Docs |
Exit: webhook and managed-bot spikes work, backup restored once, RAM headroom at least 400 MB with n8n running, cold-start latency known.

## Phase 1: Context store core (about 1 week)
- SQL migrations (`infra/db/migrations/`, numbered, forward only): tables from [context-store.md](context-store.md).
- Functions `ctx_put`, `ctx_put_many`, `ctx_get`, `ctx_find`, `ctx_history`, `ctx_undo`, `cfg_*`, `ctx_session_*`.
- SQL test script including cross-seller access attempts and concurrent edit.
- n8n sub-workflows `ctx.*`.
Exit: tests pass; a manual call writes, reads and undoes a product with a full event trail.

## Phase 2: Router and onboarding (about 1 week)
- Router workflow with secret check, inbox, dedupe, ack.
- Setup bot, invite creation (operator command), owner binding, token intake with encryption, `setWebhook`, deletion of the token message.
- Sender sub-workflow with per-bot token and rate limiting.
Exit: a test owner onboards from zero and receives a greeting from their own bot.

## Phase 3: Collect and query (about 2 weeks)
- Dispatcher, session handling, role checks.
- Collectors `products`, `stock`, `prices`, `business_info`; parser prompt and schema validation; proposal, confirm, undo.
- Form fallback `/add`; commands `/products /stock /low /price /history /export`.
- Voice notes with STT (hosted, behind a swappable node).
- Token and cost logging.
Exit: owner loads 20 products by chat, edits two, exports CSV; parse failures under 5 percent on a small labelled set of owner messages (English, Hindi, Hinglish).

## Phase 4: Customization and hardening (about 1 to 2 weeks)
- `/settings` menus, versioned config and rollback, helpers, rotate token, delete seller.
- Daily reminder and low-stock digest.
- Retention job, health check, error workflow, daily metrics.
- Row Level Security as a second lock.
Exit: two sellers with different names, languages and collectors run side by side with no data crossover in tests.

## Phase 5: Pilot (about 3 weeks)
- One or two real sellers (one physical shop, one online seller if possible). Weekly review of confirm rate, parse failures, cost per seller, owner feedback.
Exit: targets in the module doc met for 2 weeks; decision on module two (customer ordering) using the same store.

## Later
Sheets mirror, CSV or photo bulk import, web editor for settings, semantic recall with `pgvector`, self-service signup, WhatsApp channel.

## Risks to the plan
| Risk | Mitigation |
|---|---|
| 2 GB RAM too tight for n8n alone | Phase 0 measurement and swap; smaller n8n settings |
| n8n webhook routing spike fails | Fallback: small router service in front (amend ADR 006) |
| Managed bots not usable as documented | BotFather fallback (ADR 017); signup stays invite-only until fixed |
| Free Neon limits hit (1 GB, 100 compute hours) | Alerts at 70 percent; move to a paid usage-based plan; ADR 015 exit path to another Postgres |
| Free tier terms change | Quarterly check; portable plain-Postgres schema |
| Managed-bot confirm screen confuses sellers | Short guided message with a screenshot; operator walks the first sellers through |
| LLM parse accuracy on Hinglish | Labelled set, few-shot examples, confirm step, form fallback |
| Scope creep into ordering | Module boundary in the module doc; ordering is a separate module |

## Open questions for Piyush

Answered (2026-12-22): the product is seller-based, not shop-based, and any seller can use it (ADR 016); the database is a free hosted Postgres, with Neon recommended over Supabase (ADR 015); the seller creates a bot and the backend does the rest (ADR 017).

Still open
1. **Neon or Supabase?** Recommended Neon Free (ADR 015) because Supabase Free pauses after a week of inactivity. Do you already have an account with either, and is the Sydney region fine?
2. **Signup mode for the pilot.** Recommended invite-only, then open (ADR 008). OK?
3. **Backup storage**: a daily dump to an S3 bucket in your AWS account (a few cents a month) is assumed. Acceptable?
4. **Languages for sellers at launch**: English, Hindi, Hinglish only, or others?
5. **Which model and STT provider** for parsing and voice? A cheap hosted small model is assumed; any provider you already have a key for?
6. **Pilot sellers**: who are the first one or two, and what do they sell and where (shop, Shopify, other)? Do they already keep a product list or sheet we can import?
7. **Connectors**: is Shopify import (products and stock) wanted soon, or only manual entry in module one?
8. **Data retention**: are the periods in ADR 014 acceptable for your target region?
