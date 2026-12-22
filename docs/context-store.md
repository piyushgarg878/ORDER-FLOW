# Context Store: Design

Status: draft v0.1 · Decisions: [002](decisions/002-context-store-as-shared-core.md), [003](decisions/003-postgres-as-datastore.md), [004](decisions/004-store-interface-sql-functions-and-subworkflows.md), [005](decisions/005-generic-records-plus-event-log.md), [007](decisions/007-multi-tenancy-shop-id.md)

## 1. Purpose
One place that remembers context for every ORDER-FLOW module: who the shop is, what it sells, what changed and when, and what each conversation is doing. Modules do not own tables. They call the store's contract.

## 2. Boundaries

```
 Channel adapters      Modules                    Context store               Storage
 (Telegram, later  ->  (shop-data bot, ordering,->  contract: ctx_put/get/    -> Postgres
  WhatsApp)             MCP inventory server)       find/history/session         (one DB, shop_id on rows)
```

- The store knows nothing about Telegram, LLMs or prices. It validates, versions, records history and isolates shops.
- Modules know nothing about tables.
- Channels know nothing about the store.

## 3. Data model

| Table | Purpose | Key columns |
|---|---|---|
| `shop` | One row per shop | id, name, status, created_at |
| `bot` | A Telegram bot attached to a shop (or the setup bot) | id, shop_id, username, token_ciphertext, secret_hash, status |
| `member` | Who may act for a shop | shop_id, telegram_user_id, role (`owner`, `helper`) |
| `invite` | Single-use onboarding codes | code_hash, shop_id, role, expires_at, used_at |
| `shop_config` | Versioned settings | shop_id, version, config jsonb, created_by, created_at |
| `collector` | What a shop collects | shop_id, kind, version, json_schema, prompts jsonb, enabled |
| `ctx_record` | Current state of any thing | id, shop_id, type, key, attrs jsonb, version, updated_at, deleted_at |
| `ctx_event` | Append-only history | id, shop_id, record_id, actor, action, before jsonb, after jsonb, source (`chat`,`import`,`system`), at |
| `session` | Conversation state per chat | bot_id, chat_id, state jsonb, expires_at |
| `inbox` | Raw Telegram updates | bot_id, update_id (unique together), payload, status, tries, error |

Notes
- `ctx_record` uniqueness: `(shop_id, type, key)` among non-deleted rows. Examples: type `product`, key `atta-loose`; type `shop_info`, key `hours`.
- Stock changes are events too: `after.stock` with a `delta` and actor, so "who set this to 0?" is answerable.
- Indexes: `(shop_id, type)`, GIN on `attrs` for filters, trigram index on a generated `search_text` for fuzzy names and aliases.
- Soft delete via `deleted_at`; the event keeps the previous value for undo.

## 4. Contract (the plugin surface)

| Function | Does | Guards |
|---|---|---|
| `ctx_put(shop_id, type, key, attrs, actor, source, expected_version?)` | Upsert one record; write event in the same transaction | Validates against the collector's JSON Schema; optimistic version check; rejects unknown type |
| `ctx_put_many(shop_id, items[], actor, source)` | Atomic batch (an import or "confirm all") | All or nothing |
| `ctx_get(shop_id, type, key)` | One record | Never crosses shops |
| `ctx_find(shop_id, type, filter, text?, limit)` | Filtered or fuzzy search | Hard cap on limit |
| `ctx_history(shop_id, record_id, limit)` | Event trail | |
| `ctx_undo(shop_id, event_id, actor)` | Apply the inverse of an event | Only latest event of a record |
| `ctx_session_get/set(bot_id, chat_id, ...)` | Conversation state with expiry | |
| `cfg_get/cfg_put(shop_id, ...)` | Versioned config | New version per change |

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
| Postgres down or OOM | All modules stop | Container restart policy, health check workflow alerts the operator, bot replies "try again soon" from a cached string; inbox keeps nothing it could not write, Telegram retries |
| Disk full | Writes fail | Disk alert at 80%, inbox cleanup job (ADR 014) |
| Bad import | Many wrong rows | `ctx_put_many` is atomic; events carry a `batch_id` so a whole import can be undone |
| Cross-shop leak bug | Severe | Single access path, tests, RLS in phase 4 |
| Backup missing | Data loss | Daily dump and restore test, procedure in the server README |

## 7. Cost and capacity
- Memory: Postgres tuned to roughly 150 to 250 MB. Together with n8n (about 400 to 600 MB, to be measured) and the tunnel client, a 2 GB host fits with a 1 GB swap file as headroom. These are estimates; phase 0 measures them.
- Storage: a shop with 500 products and a year of edits is a few MB. Hundreds of shops still fit in a few GB.
- No per-call spend; only the LLM parse step costs money (see the module doc).

## 8. Extension points
- Embeddings: add a `ctx_embedding` table with `pgvector` for semantic recall once context grows beyond product lists (conversation summaries, owner notes).
- A second runtime (the inventory MCP server) calls the same functions.
- Backend swap: the contract is the stable part; if Postgres is outgrown, move behind an HTTP service (ADR 004, option 2).
