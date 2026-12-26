# 059. Order data lives in the backend; n8n reaches it through the signed internal API
Status: Accepted · Date: 2026-12-26
## Context
The first real workflow needs a product catalog, orders and a list of chats that may confirm orders. The older design notes (context-store.md) assumed n8n would talk to Postgres through SQL functions. The backend has since become the control plane that owns the database and every secret (ADR 022, 028).
## Options
1. n8n connects to Neon with its own Postgres credential and runs SQL. Fewer lines of Rust, but a second database client with a full-access secret inside n8n, tenant checks repeated in every workflow, and logic that cannot be unit tested in CI.
2. The backend exposes a few narrow HMAC-signed routes (`/internal/context`, `/internal/orders`, `/internal/orders/decide`, `/internal/owner/claim`) and n8n only orchestrates.
## Decision
Option 2. Tables `products`, `orders`, `bot_owners`, `owner_codes` (migration 0003) are tenant-scoped by `bot_id`, which belongs to one account. The signature check is the same as `/internal/send` (shared `verify_signed`).
## Consequences
n8n holds no database credential, so a leaked workflow export or n8n compromise cannot read the database directly. All invariants (prices, totals, who may decide, single decision) sit in one tested place. Cost: each new capability needs a backend route. The context-store design (generic `ctx_record`, event log) is not used for this slice; it remains the option for module one (seller-data bot) and can sit behind the same style of route later.
