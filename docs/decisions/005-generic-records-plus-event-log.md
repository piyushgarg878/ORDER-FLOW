# 005. Generic JSONB records plus an append-only event log
Status: Proposed · Date: 2026-12-22
## Context
Each seller customizes what the bot collects (products, stock, prices, seller info, later anything). A table per concept would need migrations for every customization. Owners also need to know what changed and when.
## Options
1. Typed tables per entity (product, stock, price).
2. Pure event sourcing with projections rebuilt on read.
3. Generic `ctx_record` (type, key, JSONB attributes, version) holding current state, plus `ctx_event` append-only history written in the same transaction.
## Decision
Option 3. Per-seller collector definitions (ADR 011) hold a JSON Schema that every write is validated against. Hot lookups use expression and GIN indexes.
## Reason and trade-offs
New data kinds need a collector definition, not a migration. History and undo come from the event log. Cost: weaker DB-level typing, so validation must be strict in `ctx_put`. Volumes (hundreds of SKUs per seller) make JSONB queries a non-issue; if one entity grows hot, it can be promoted to a typed table behind the same functions.
