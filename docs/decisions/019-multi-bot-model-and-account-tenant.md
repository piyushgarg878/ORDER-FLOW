# 019. Multi-bot model: accounts own bots, bot types come from a registry
Status: Proposed · Date: 2026-12-22 · Amends [007](007-multi-tenancy-seller-id.md) and [016](016-seller-as-tenant-platform-agnostic.md)
## Context
Several kinds of bots will exist. The first is order-flow. A user may run more than one bot, possibly of different types, on different channels.
## Options
1. One table per bot type. Simple per type, but every new type means schema and API work.
2. A generic `bots` table with a `bot_type` and a JSONB `config`, plus a registry that says what each type needs.
3. Plugin binaries per bot type. Overbuilt now.
## Decision
Option 2. Core entities:
- `accounts` (tenant; a person who logs in). **Tenant = account.** The `seller_id` of ADRs 007, 016 and the context store becomes `account_id`. A "seller" is simply an account that has an order-flow bot. Isolation rules of ADR 007 stay: every query scoped by `account_id`, tests for cross-account reads, RLS later.
- `bot_types` registry, defined in code (Rust enum plus a JSON descriptor served at `GET /bot-types`), mirrored in a table for foreign keys. A descriptor has: `key`, name, description, supported channels, config JSON Schema, and `status` (available, coming soon). First entry: `order_flow`, channel `telegram`.
- `bots`: `id`, `account_id`, `bot_type`, `name`, `status` (draft, linking, active, paused, error), `config` JSONB validated against the type's schema, timestamps.
- `bot_channels`: one row per linked channel of a bot (`telegram` now): external id, encrypted token, webhook secret hash, link state.
## Reason and trade-offs
New bot types are a descriptor plus a handler, with no frontend rewrite because the create form is rendered from the schema. Cost: JSONB config needs disciplined validation (done in the backend, versioned per ADR 011). Tables from PR #3 keep their shape; only `seller_id` is renamed to `account_id`.
