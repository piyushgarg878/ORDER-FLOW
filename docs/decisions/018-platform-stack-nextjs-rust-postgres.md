# 018. Platform stack: Next.js frontend, Rust + Axum backend, PostgreSQL
Status: Proposed · Date: 2026-12-22
## Context
Piyush widened the scope: a multi-bot platform. Users log in to a web frontend, create and link bots of several types; the first type is the order-flow bot linked to Telegram. His stated stack: Next.js, TypeScript, React; Rust with Axum; PostgreSQL, Redis and other services as needed.
## Options
1. Keep everything in n8n plus a Telegram setup bot (the PR #3 shape). No web UI, no accounts.
2. Next.js frontend + Rust/Axum backend + Postgres, n8n kept for bot workflows (ADR 022).
3. Next.js full-stack (route handlers and server actions as the backend).
## Decision
Option 2, using Piyush's stack. Backend: Axum, `sqlx` (compile-checked SQL, plain Postgres), `tokio`, `tracing`. Database stays Neon free tier (ADR 015). Redis is deferred (ADR 025).
## Reason and trade-offs
Gives a real product surface (accounts, many bot types) that n8n cannot. Rust is light on a 2 GB box next to n8n. Cost: more code to own than option 1, and Rust is slower to iterate on than option 3; accepted because the backend holds secrets and tenancy rules, where type safety pays off.
