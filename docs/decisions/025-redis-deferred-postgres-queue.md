# 025. Defer Redis; use Postgres for sessions, rate limits and the job queue
Status: Proposed · Date: 2026-12-22
## Context
Piyush listed Redis as a possible service. A 2 GB server already hosts n8n and the Rust backend.
## Options
1. Add Redis now. 2. Use Postgres for sessions, job queue (`SKIP LOCKED`) and simple rate limits; add Redis when a measured need appears.
## Decision
Option 2. Trigger to revisit: login or webhook rate-limit checks add noticeable database latency, queue depth grows beyond what Postgres handles comfortably, or we need pub/sub for live updates across several backend instances.
## Reason and trade-offs
One less service, no extra RAM or cost, and fewer failure modes. Cost: more load on the free Neon tier (compute hours, ADR 015), which is watched with alerts.
