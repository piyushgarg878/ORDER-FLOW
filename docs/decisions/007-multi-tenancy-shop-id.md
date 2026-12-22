# 007. Multi-tenancy by shop_id, enforced in the functions
Status: Proposed · Date: 2026-12-22
## Context
Many shops share one database. A bug must never show shop A's data to shop B.
## Options
1. Database per shop. Strong isolation, heavy on 2 GB.
2. Schema per shop. Migrations multiply.
3. Shared tables with `shop_id` on every row; all access through `ctx_*` functions that require `shop_id`; add Row Level Security later as a second lock.
## Decision
Option 3. `shop_id` is derived server-side from the bot (ADR 006) and the sender's membership, never from message text. Tests include cross-shop read attempts.
## Reason and trade-offs
Cheapest and simple. Risk is a missing filter, hence one access path (ADR 004), mandatory tests, and RLS in phase 4.
