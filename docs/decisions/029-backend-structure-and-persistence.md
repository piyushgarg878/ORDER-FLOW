# 029. Backend structure: Axum library crate, sqlx runtime queries, migrations at startup
Status: Proposed · Date: 2026-12-22 · Implements [018](018-platform-stack-nextjs-rust-postgres.md)
## Context
The backend lives in `backend/`, runs on a 2 GB host next to n8n, and talks to Neon free Postgres.
## Options
1. sqlx compile-time checked macros: needs a live database or committed query metadata at build time, awkward in Docker builds.
2. sqlx runtime queries (`query_as`) with integration tests against real Postgres.
3. An ORM (SeaORM, Diesel): more weight, little gain at this size.
## Decision
Option 2, rustls for TLS (Neon requires TLS, no OpenSSL in the image), pool of 5 connections. A library crate (`orderflow`) plus a thin binary so integration tests can start the real router. Modules: `channel/` (adapters), `routes/` (HTTP), `dispatcher`, `crypto` (AES-256-GCM vault, HMAC), `auth`, `bot_types`. Migrations in `backend/migrations/` run at startup (idempotent, single instance). Errors are plain-text bodies, which the frontend client already surfaces.
## Reason and trade-offs
Fast, simple builds and a small binary. Cost: SQL typos show up in tests, not at compile time, so the end-to-end test is mandatory in CI. Startup migrations are fine for one instance; revisit if several run at once.
