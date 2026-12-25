# ORDER-FLOW platform: architecture

Status: draft v0.1 · Date: 2026-12-22 · Decisions: [ADRs 018-026](decisions/README.md)

Scope widened from "an order bot" to a **multi-bot platform**. Users log in to a web app, create bots of different types, and link each to a channel. The first type is the order-flow bot, linked to Telegram. The earlier docs ([architecture](architecture.md), [context store](context-store.md), [Telegram module](telegram-bot-module.md)) describe the order-flow bot and the data layer; this document is the layer above them.

## 1. Components and boundaries

```
 Browser ──► Next.js frontend (TS/React) ──/api──► Rust + Axum backend ──► PostgreSQL (Neon)
                                                     │  ▲                     (accounts, bots, sessions,
                                    Telegram webhook │  │ internal API         context store, job queue)
                          Telegram ────────────────►─┘  │ (HMAC-signed)
                                                     ▼  │
                                                    n8n (bot workflows: LLM, STT, MCP agent)
```

| Component | Owns | Never does |
|---|---|---|
| Frontend (Next.js) | Screens, forms, session-aware routing, mock mode | Holds secrets, talks to Telegram or the DB |
| Backend (Axum) | Auth, accounts, bots, bot-type registry, token vault, Telegram ingestion and linking, context store API, job queue | Run LLM prompts (n8n does) |
| n8n | Per-bot-type workflows: parsing, voice, agent steps | Touch the DB or raw tokens; it uses the internal API |
| PostgreSQL | Single source of truth | Hold plaintext tokens |
| Telegram | Channel | |

Redis is deferred (ADR 025). gRPC is not planned (ADR 023).

## 2. Data model (core)

- `accounts(id, email, password_hash, status, created_at)` is the tenant (ADR 019).
- `sessions(id_hash, account_id, expires_at, ...)` (ADR 020).
- `bot_types(key, name, channels, config_schema, status)`, mirrored from code.
- `bots(id, account_id, bot_type, name, status, config jsonb)`.
- `bot_channels(bot_id, channel, external_id, token_enc, webhook_secret_hash, link_state)`.
- `link_sessions(code_hash, bot_id, expires_at, used_at)` (ADR 021).
- `jobs(...)` for events waiting for n8n (ADR 022).
- Context store tables from [context-store.md](context-store.md) with `account_id` in place of `seller_id`.

Every query is scoped by `account_id`; cross-account tests are mandatory.

## 3. Key flows

**Login.** `POST /auth/login` sets an HttpOnly session cookie. The frontend asks `GET /me`; 401 sends the user to `/login`.

**Create bot.** `GET /bot-types` fills the type chooser; the form comes from the type's config schema. `POST /bots` creates a `draft` bot.

**Link Telegram.** See ADR 021: one-time code, deep link, manager bot, managed-bot creation, token stored encrypted, webhook set, bot `active`. The dashboard polls bot status.

**Message handling.** Telegram posts to one Rust endpoint; Rust verifies the secret, dedupes by `update_id`, answers 200, writes a job; a worker posts a signed event to n8n; n8n calls back for context and to send replies.

## 4. Failure modes

| Failure | Behaviour |
|---|---|
| Link code expired or reused | Rejected; user can request a new link |
| Managed Bots unavailable | BotFather token paste fallback |
| Webhook registration fails | Bot `error`, retry button |
| n8n down | Jobs retry with backoff; bot shows `degraded` |
| Neon limit hit | Alerts at 70 percent; ADR 015 exit path |
| Session theft suspected | Revoke sessions from settings; password reset revokes all |
| Telegram retries | Dedupe by `update_id` |

## 5. Security

Argon2id passwords; opaque cookie sessions; origin check on writes; login rate limits; tokens encrypted with a key from server env, never logged or returned by the API; HMAC between backend and n8n; secrets never in git (project rule).

## 6. Cost

Neon free, EC2 as-is (Rust adds roughly 30 to 60 MB RAM), frontend on a free managed host for the pilot (ADR 026, non-commercial limit), transactional email free tier. LLM and speech costs stay as in [cost-and-risks](cost-and-risks.md).

## 7. What changed from PR #3

| ADR | Now |
|---|---|
| 004 | Superseded by 022: the store is reached through the Rust internal API |
| 006 | Per-seller bots stand; router moves from n8n to Rust (022) |
| 007, 016 | Tenant is `account_id` (019) |
| 008 | Onboarding starts from the web app (021) |
| 009, 012 | Same rules, implemented in Rust (022) |
| 002, 005, 010, 011, 013, 014, 015, 017 | Unchanged |

## 8. Build order

1. Backend skeleton: health, Postgres, migrations, auth, bot types, bots CRUD.
2. Frontend wired to it (scaffold already runs in mock mode).
3. Telegram linking (spike first, as in the phase 0 plan).
4. Ingestion, job queue, n8n handoff, context store API.
5. Order-flow bot logic.

## 9. Open questions (recommended answers)

1. Auth methods at launch: **email + password, then Google** (ADR 020).
2. Signup mode: **invite-only for the pilot**, a flag later opens it.
3. Frontend host: **Vercel free for the pilot**, move before commercial use (ADR 026).
4. Transactional email provider: **Resend or Brevo free tier**.
5. Backend repo layout: **`backend/` folder in this repo** (monorepo) with `frontend/`.
6. Backend hosting domain: need a domain or subdomain with TLS; which one?
