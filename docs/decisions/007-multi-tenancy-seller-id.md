# 007. Multi-tenancy by seller_id, enforced in the functions
Status: Proposed · Date: 2026-12-22
## Context
Many sellers share one database. A bug must never show seller A's data to seller B.
## Options
1. Database per seller. Strong isolation, heavy on 2 GB.
2. Schema per seller. Migrations multiply.
3. Shared tables with `seller_id` on every row; all access through `ctx_*` functions that require `seller_id`; add Row Level Security later as a second lock.
## Decision
Option 3. `seller_id` is derived server-side from the bot (ADR 006) and the sender's membership, never from message text. Tests include cross-seller read attempts.
## Reason and trade-offs
Cheapest and simple. Risk is a missing filter, hence one access path (ADR 004), mandatory tests, and RLS in phase 4.
