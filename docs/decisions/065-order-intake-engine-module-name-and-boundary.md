# 065. ORDER-INTAKE-ENGINE: a separate module that reads customer input
Status: Accepted · Date: 2026-12-26
## Context
Slice 1 (ADR 059 to 063) parsed orders with rules inside the n8n workflow. Piyush wants a proper separate module that takes raw customer input (text now, speech later), reads it with a cheaper LLM into structured items, then adds metadata and stores it. He named it **ORDER-INTAKE-ENGINE** (the coordinator's first suggestion, "Scribe", was dropped).
## Options
1. Keep growing the n8n workflow. Hard to test, mixes channel flow with model calls, and the API key would live in n8n.
2. A separate service. Clean boundary, but another container on a 2 GB box and another deploy.
3. A module inside the Rust backend with its own table, internal route and config. n8n calls it and keeps orchestrating.
## Decision
Option 3. Code: `backend/src/order_intake_engine/` (provider clients, validation, units, storage), route `POST /internal/intake/parse` (HMAC-signed like the other internal routes), table `intake_parses`, config `INTAKE_*`. It reads text into validated items and records metadata; it never prices, totals or creates orders. A separate service remains possible later because the boundary is one signed HTTP call.
## Where the name appears (to rename in one pass)
Directory `src/order_intake_engine`, constant `NAME` in its `mod.rs`, route file `routes/intake_route.rs`, path `/internal/intake/parse`, table `intake_parses` and column `orders.intake_parse_id` (migration 0004), env prefix `INTAKE_`, prompt version `intake-v1`, n8n `api.intake`, docs `docs/order-intake-engine.md`, ADRs 065 to 071.
## Consequences
Runs in the existing backend process, no new infrastructure. The module must stay free of order and pricing logic so it can be moved out.
