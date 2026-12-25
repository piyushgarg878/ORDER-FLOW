# Context Store: Design

Status: draft v0.1 · Decisions: [002](decisions/002-context-store-as-shared-core.md), [015](decisions/015-hosted-postgres-neon-free-tier.md) (supersedes 003), [016](decisions/016-seller-as-tenant-platform-agnostic.md), [004](decisions/004-store-interface-sql-functions-and-subworkflows.md), [005](decisions/005-generic-records-plus-event-log.md), [007](decisions/007-multi-tenancy-seller-id.md)

## 1. Purpose
One place that remembers context for every ORDER-FLOW module: who the seller is (a physical shop or an online store such as Shopify), what it sells, what changed and when, and what each conversation is doing. Modules do not own tables. They call the store's contract.

## 2. Boundaries

```
 Channel adapters      Modules                    Context store               Storage
 (Telegram, later  ->  (seller-data bot, ordering,->  contract: ctx_put/get/    -> Hosted Postgres (Neon)
  WhatsApp)             MCP inventory server)       find/history/session         (one DB, seller_id on rows)
```

- The store knows nothing about Telegram, LLMs or prices. It validates, versions, records history and isolates sellers.
- Modules know nothing about tables.
- Channels know nothing about the store.

## 3. Data model

| Table | Purpose | Key columns |
|---|---|---|
| `seller` | The tenant: one account per seller | id, display_name, business_type, status, created_at |
| `bot` | A Telegram bot attached to a seller (or the setup bot) | id, seller_id, username, token_ciphertext, secret_hash, status |
| `member` | Who may act for a seller | seller_id, telegram_user_id, role (`owner`, `helper`) |
| `invite` | Single-use onboarding codes | code_hash, seller_id, role, expires_at, used_at |
| `seller_config` | Versioned settings | seller_id, version, config jsonb, created_by, created_at |
| `collector` | What a seller collects | seller_id, kind, version, json_schema, prompts jsonb, enabled |
| `ctx_record` | Current state of any thing | id, seller_id, type, key, attrs jsonb, version, updated_at, deleted_at |
| `ctx_event` | Append-only history | id, seller_id, record_id, actor, action, before jsonb, after jsonb, source (`chat`,`import`,`system`), at |
| `session` | Conversation state per chat | bot_id, chat_id, state jsonb, expires_at |
| `inbox` | Raw Telegram updates | bot_id, update_id (unique together), payload, status, tries, error |

Notes
- `ctx_record` uniqueness: `(seller_id, type, key)` among non-deleted rows. Examples: type `product`, key `atta-loose`; type `business_info`, key `hours`.
- Stock changes are events too: `after.stock` with a `delta` and actor, so "who set this to 0?" is answerable.
- Indexes: `(seller_id, type)`, GIN on `attrs` for filters, trigram index on a generated `search_text` for fuzzy names and aliases.
- Soft delete via `deleted_at`; the event keeps the previous value for undo.

## 4. Contract (the plugin surface)

| Function | Does | Guards |
|---|---|---|
| `ctx_put(seller_id, type, key, attrs, actor, source, expected_version?)` | Upsert one record; write event in the same transaction | Validates against the collector's JSON Schema; optimistic version check; rejects unknown type |
| `ctx_put_many(seller_id, items[], actor, source)` | Atomic batch (an import or "confirm all") | All or nothing |
| `ctx_get(seller_id, type, key)` | One record | Never crosses sellers |
| `ctx_find(seller_id, type, filter, text?, limit)` | Filtered or fuzzy search | Hard cap on limit |
| `ctx_history(seller_id, record_id, limit)` | Event trail | |
| `ctx_undo(seller_id, event_id, actor)` | Apply the inverse of an event | Only latest event of a record |
| `ctx_session_get/set(bot_id, chat_id, ...)` | Conversation state with expiry | |
| `cfg_get/cfg_put(seller_id, ...)` | Versioned config | New version per change |

n8n wrappers: one sub-workflow per function, named `ctx.put`, `ctx.get`, and so on. Inputs and outputs are JSON, errors come back as `{ok:false, code, message}` so callers can branch instead of crashing.

## 5. Data flow (write)
1. Module builds a proposal `{type, key, attrs}` from the owner's message.
2. Module shows it for confirmation (module's job).
3. On confirm: `ctx.put` -> function validates -> upsert record -> insert event -> returns record and event id.
4. Module replies with the stored values (read back from the result, not from the proposal).

## 6. Failure modes

| Failure | Effect | Handling |
|---|---|---|
| Schema validation fails | Write rejected | Error code returned; module asks the owner to fix the field |
| Concurrent edits to one record | Lost update risk | `expected_version`; loser gets `conflict` and re-reads |
| Database unreachable (free-tier outage, network, cold start timeout) | Reads and writes fail | Retry with backoff in the sub-workflows; bot replies "try again soon" from a template; if the inbox write fails, answer non-2xx so Telegram retries; health check alerts the operator |
| Free-tier limit reached (1 GB storage, compute hours) | Writes refused or throttled | Alert at 70 percent of each limit; upgrade to a paid plan (ADR 015) |
| Disk full | Writes fail | Disk alert at 80%, inbox cleanup job (ADR 014) |
| Bad import | Many wrong rows | `ctx_put_many` is atomic; events carry a `batch_id` so a whole import can be undone |
| Cross-seller leak bug | Severe | Single access path, tests, RLS in phase 4 |
| Backup missing | Data loss; the free tier only restores about 6 hours back | Daily `pg_dump` from the EC2 box to object storage, 7 daily + 4 weekly copies, monthly restore test, procedure in the server README |

## 7. Cost and capacity
- Host: Postgres is off the EC2 box, so the 2 GB host runs only n8n and the tunnel client (n8n about 400 to 600 MB, to be measured), with a small swap file as headroom.
- Database: Neon Free gives 1 GB and 100 compute hours a month (ADR 015). A seller with 500 products and a year of edits is a few MB, so roughly a few hundred sellers fit. Upgrade triggers are set at 70 percent of either limit.
- Latency: n8n in Sydney to a database in the same region, a few milliseconds when warm; the first query after 5 idle minutes pays a cold start of about a second or less (to be measured). Telegram is acknowledged first (ADR 009), so users see only a slightly slower reply.
- Connections: always the pooled endpoint; no session-level `SET`.
- No per-call spend; only the LLM parse step costs money (see the module doc).

## 8. Extension points
- Embeddings: add a `ctx_embedding` table with `pgvector` for semantic recall once context grows beyond product lists (conversation summaries, owner notes).
- A second runtime (the inventory MCP server) calls the same functions.
- Provider swap: only plain Postgres features are used, so `pg_dump` and restore moves the data to Supabase, RDS or self-hosted. If the contract outgrows SQL functions, put an HTTP service in front (ADR 004, option 2).
- Connectors: records carry optional `sku`, `external_id`, `source` so Shopify, CSV or POS syncs can write into the same store (ADR 016).
