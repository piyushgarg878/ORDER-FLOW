# Build Plan: Context Store and Telegram Shop-Data Bot

Status: draft v0.1 · Nothing here is implemented yet. Each phase ends with a short demo and a changelog entry.

Ground rules (from project rules)
- Every non-trivial choice gets an ADR in `docs/decisions/` before or with the code.
- Anything done on the server (`/opt/order-flow`) is scripted, documented in `/opt/order-flow/README.md` and logged in its `CHANGELOG.md`; no hand edits that are not written down.
- Secrets never in git, chat or logs.
- Branches: `feature/…`, `infra/…`, `docs/…`; base `dev`.

## Phase 0: Foundations (about 1 week)
| Task | Output |
|---|---|
| Measure the server: RAM, disk, n8n version, running containers | Baseline note in server README |
| Add 1 GB swap and a Postgres 16 container, tuned small, bound to localhost/internal network | `infra/postgres/` compose file + README, changelog entry |
| Spike: one n8n Webhook receiving two test bots, routed by secret header; confirm 200 within 1 s | ADR 006 confirmed or amended |
| Backup job (daily `pg_dump`, 7 day local retention) and a restore test | Script + README section |
| Server README and CHANGELOG skeleton under `/opt/order-flow` | Docs |
Exit: webhook spike works, backup restored once, RAM headroom at least 400 MB with everything running.

## Phase 1: Context store core (about 1 week)
- SQL migrations (`infra/db/migrations/`, numbered, forward only): tables from [context-store.md](context-store.md).
- Functions `ctx_put`, `ctx_put_many`, `ctx_get`, `ctx_find`, `ctx_history`, `ctx_undo`, `cfg_*`, `ctx_session_*`.
- SQL test script including cross-shop access attempts and concurrent edit.
- n8n sub-workflows `ctx.*`.
Exit: tests pass; a manual call writes, reads and undoes a product with a full event trail.

## Phase 2: Router and onboarding (about 1 week)
- Router workflow with secret check, inbox, dedupe, ack.
- Setup bot, invite creation (operator command), owner binding, token intake with encryption, `setWebhook`, deletion of the token message.
- Sender sub-workflow with per-bot token and rate limiting.
Exit: a test owner onboards from zero and receives a greeting from their own bot.

## Phase 3: Collect and query (about 2 weeks)
- Dispatcher, session handling, role checks.
- Collectors `products`, `stock`, `prices`, `shop_info`; parser prompt and schema validation; proposal, confirm, undo.
- Form fallback `/add`; commands `/products /stock /low /price /history /export`.
- Voice notes with STT (hosted, behind a swappable node).
- Token and cost logging.
Exit: owner loads 20 products by chat, edits two, exports CSV; parse failures under 5 percent on a small labelled set of owner messages (English, Hindi, Hinglish).

## Phase 4: Customization and hardening (about 1 to 2 weeks)
- `/settings` menus, versioned config and rollback, helpers, rotate token, delete shop.
- Daily reminder and low-stock digest.
- Retention job, health check, error workflow, daily metrics.
- Row Level Security as a second lock.
Exit: two shops with different names, languages and collectors run side by side with no data crossover in tests.

## Phase 5: Pilot (about 3 weeks)
- One real shop. Weekly review of confirm rate, parse failures, cost per shop, owner feedback.
Exit: targets in the module doc met for 2 weeks; decision on module two (customer ordering) using the same store.

## Later
Sheets mirror, CSV or photo bulk import, web editor for settings, semantic recall with `pgvector`, self-service signup, WhatsApp channel.

## Risks to the plan
| Risk | Mitigation |
|---|---|
| 2 GB RAM too tight for n8n plus Postgres | Phase 0 measurement and swap; fall back to smaller n8n settings, or move Postgres to a second tiny instance |
| n8n webhook routing spike fails | Fallback: small router service in front (amend ADR 006) |
| Owners find BotFather step hard | Illustrated step-by-step in the setup bot; operator does it on a call for the pilot |
| LLM parse accuracy on Hinglish | Labelled set, few-shot examples, confirm step, form fallback |
| Scope creep into ordering | Module boundary in the module doc; ordering is a separate module |

## Open questions for Piyush
1. **Bot per shop or one shared bot?** Recommended: one bot per shop (ADR 006), because only that gives each owner their own bot name. A shared bot with shop codes is simpler for a pilot. Which do you want first?
2. **Postgres on the same EC2?** Recommended (ADR 003). Alternative: SQLite or a managed database. Is about 200 MB of RAM acceptable on the 2 GB host?
3. **Is this for shops you run and support, or a product you will sell to many shops?** It affects self-service signup, billing and how soon RLS and per-shop cost limits matter.
4. **Languages for owners at launch**: English, Hindi, Hinglish only, or others?
5. **Which model and STT provider** for parsing and voice? Cheap hosted small model is assumed; any provider you already have a key for?
6. **Who creates owner invites** during the pilot: you by hand (assumed)?
7. **First pilot shop type** and whether they already keep a product list or sheet that we can import.
8. **Data retention**: are the periods in ADR 014 acceptable for your target region?
