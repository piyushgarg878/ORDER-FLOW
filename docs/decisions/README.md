# Decision log (ADRs)

One short file per decision: `NNN-title.md`. Never edit history; to change a decision, add a new ADR that supersedes the old one and update the old one's status.

Statuses: **Proposed** (needs Piyush's yes), **Accepted**, **Superseded by NNN**.

## Template

```
# NNN. Title
Status: Proposed | Accepted | Superseded by NNN · Date: YYYY-MM-DD
## Context
## Options
## Decision
## Reason and trade-offs
```

## Index

| # | Decision | Status |
|---|---|---|
| [001](001-record-decisions-as-adrs.md) | Record every decision as an ADR in the repo | Accepted |
| [002](002-context-store-as-shared-core.md) | Context store is a shared core; the Telegram bot is a module on top | Proposed |
| [003](003-postgres-as-datastore.md) | Postgres as the datastore (on the EC2 box) | Superseded by 015 |
| [004](004-store-interface-sql-functions-and-subworkflows.md) | Context-store interface: SQL functions plus n8n sub-workflows | Proposed |
| [005](005-generic-records-plus-event-log.md) | Generic JSONB records plus an append-only event log | Proposed |
| [006](006-bot-per-seller-with-shared-router.md) | One Telegram bot per seller, one shared webhook router | Proposed |
| [007](007-multi-tenancy-seller-id.md) | Multi-tenancy by seller_id, enforced in the functions | Proposed |
| [008](008-owner-onboarding-invite-codes.md) | Seller onboarding: self-service in the setup bot, invite codes as a gate | Proposed |
| [009](009-webhook-ingestion-and-idempotency.md) | Webhook ingestion: secret header, fast 200, dedupe by update_id | Proposed |
| [010](010-llm-proposes-code-commits.md) | LLM proposes, owner confirms, code commits | Proposed |
| [011](011-customization-via-versioned-config-and-collectors.md) | Customization through versioned seller config and collectors | Proposed |
| [012](012-secrets-handling.md) | Bot tokens encrypted in the database, key in server env | Proposed |
| [013](013-owner-output-chat-and-csv-first.md) | Give data back through chat answers and CSV first, Sheets later | Proposed |
| [014](014-retention-and-deletion.md) | Retention and deletion rules | Proposed |
| [015](015-hosted-postgres-neon-free-tier.md) | Hosted Postgres on Neon's free tier | Proposed |
| [016](016-seller-as-tenant-platform-agnostic.md) | Seller as the tenant; platform-agnostic, connectors later | Proposed |
| [017](017-managed-bots-for-seller-bot-creation.md) | Create seller bots with Telegram Managed Bots; BotFather as fallback | Proposed |
