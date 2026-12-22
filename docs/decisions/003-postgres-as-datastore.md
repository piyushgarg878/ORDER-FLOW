# 003. Postgres as the datastore
Status: Proposed · Date: 2026-12-22
## Context
Needs: multi-shop data, concurrent writes from n8n executions, JSON documents, history, backups. Server: EC2 with 2 GB RAM, n8n already running there.
## Options
1. SQLite file. Lightest. But n8n has no first-class node for an app SQLite file, so access goes through custom code, and concurrent writers need care.
2. Google Sheets as the database. Familiar for owners, but slow, rate limited, no transactions, weak for history and tenancy.
3. Postgres in a container, tuned small (about 150 to 250 MB).
4. Managed Postgres (RDS or similar). Less ops, but a monthly bill that breaks the under-US$10 goal.
## Decision
Option 3, with `shared_buffers` about 128 MB and a connection cap of about 20. Sheets stay an export or mirror, never the source of truth.
## Reason and trade-offs
n8n has a native Postgres node, Postgres gives transactions, JSONB, row-level options and `pgvector` later for semantic recall. Cost: roughly 150 to 250 MB of RAM and a daily backup job (see build plan). Revisit if RAM is tight: the contract in ADR 004 allows swapping the backend.
