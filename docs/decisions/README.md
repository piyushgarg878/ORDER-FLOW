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
| [004](004-store-interface-sql-functions-and-subworkflows.md) | Context-store interface: SQL functions plus n8n sub-workflows | Superseded by 022 |
| [005](005-generic-records-plus-event-log.md) | Generic JSONB records plus an append-only event log | Proposed |
| [006](006-bot-per-seller-with-shared-router.md) | One Telegram bot per seller, one shared webhook router | Proposed (router part superseded by 022) |
| [007](007-multi-tenancy-seller-id.md) | Multi-tenancy by seller_id, enforced in the functions | Proposed (amended by 019) |
| [008](008-owner-onboarding-invite-codes.md) | Seller onboarding: self-service in the setup bot, invite codes as a gate | Proposed (amended by 021) |
| [009](009-webhook-ingestion-and-idempotency.md) | Webhook ingestion: secret header, fast 200, dedupe by update_id | Proposed (moves to Rust, 022) |
| [010](010-llm-proposes-code-commits.md) | LLM proposes, owner confirms, code commits | Proposed |
| [011](011-customization-via-versioned-config-and-collectors.md) | Customization through versioned seller config and collectors | Proposed |
| [012](012-secrets-handling.md) | Bot tokens encrypted in the database, key in server env | Proposed (done in Rust, 022) |
| [013](013-owner-output-chat-and-csv-first.md) | Give data back through chat answers and CSV first, Sheets later | Proposed |
| [014](014-retention-and-deletion.md) | Retention and deletion rules | Proposed |
| [015](015-hosted-postgres-neon-free-tier.md) | Hosted Postgres on Neon's free tier | Accepted |
| [016](016-seller-as-tenant-platform-agnostic.md) | Seller as the tenant; platform-agnostic, connectors later | Proposed (amended by 019) |
| [017](017-managed-bots-for-seller-bot-creation.md) | Create seller bots with Telegram Managed Bots; BotFather as fallback | Proposed |
| [018](018-platform-stack-nextjs-rust-postgres.md) | Platform stack: Next.js, Rust + Axum, PostgreSQL | Proposed |
| [019](019-multi-bot-model-and-account-tenant.md) | Multi-bot model: accounts own bots, bot types from a registry | Proposed |
| [020](020-auth-backend-owned-sessions.md) | Auth: backend-owned sessions, email + password first | Proposed (implementation deferred, 032) |
| [021](021-telegram-linking-flow-from-web.md) | Telegram linking flow started from the web app | Proposed |
| [022](022-rust-backend-control-plane-n8n-workflows.md) | Rust backend is the control plane; n8n runs bot workflows | Proposed |
| [023](023-api-style-rest-first.md) | API style: REST now, SSE/WebSocket later, no gRPC | Proposed |
| [024](024-frontend-architecture.md) | Frontend: Next.js App Router, typed client with mock mode | Proposed |
| [025](025-redis-deferred-postgres-queue.md) | Defer Redis; Postgres for sessions, limits, queue | Proposed |
| [026](026-hosting-and-deployment-split.md) | Frontend on managed host, backend and n8n on EC2 | Proposed (frontend part superseded by 042) |
| [032](032-defer-auth-and-backups.md) | Defer auth and database backups until core functionality works | Accepted |
| [033](033-github-actions-over-jenkins.md) | GitHub Actions for CI/CD, not Jenkins | Accepted |
| [034](034-defer-ecs-stay-on-compose.md) | Stay on Docker Compose on EC2, defer ECS | Accepted |
| [035](035-container-images-ghcr-sha-tags.md) | Backend image in GHCR, tagged by commit SHA | Accepted |
| [036](036-dev-environment-first-production-later.md) | EC2 box is the `dev` environment; `production` later | Accepted |
| [037](037-ssh-deploy-with-health-check-rollback.md) | Deploy over SSH with versioned script, health check, rollback | Superseded by 038 (access method) |
| [038](038-deploy-via-ssm-with-github-oidc.md) | Deploy through AWS SSM with GitHub OIDC instead of SSH | Accepted |
| [039](039-backend-hostname-api-eightbytes-space.md) | Backend public hostname: api.eightbytes.space | Accepted |
| [040](040-configure-server-env-via-workflow.md) | Fill the server env file from a manual workflow; secrets via SecureString | Accepted |
| [041](041-server-ops-workflow.md) | Named server tasks as a manual workflow (Server ops) | Accepted |
| [042](042-frontend-on-the-box-built-in-ci.md) | Frontend runs on the EC2 box from a CI-built image | Accepted |
| [043](043-temporary-open-signin-dev-only.md) | Temporary open sign-in on the dev site (accepted risk, expiry) | Accepted (temporary) |
| [044](044-n8n-workflow-import-via-server-ops.md) | Import and activate n8n workflows with a server-ops task | Accepted |
| [045](045-friendly-api-errors-and-telegram-retry.md) | Friendly API errors in the UI and one retry on Telegram calls | Accepted |
| [052](052-web-chat-channel-and-transport.md) | Web chat is a ChannelAdapter, JSON over HTTPS with short polling | Accepted |
| [053](053-public-shop-key-and-origin-allowlist.md) | Per-shop public key, origin allow-list, hosted chat page | Accepted |
| [054](054-anonymous-visitor-sessions.md) | Anonymous visitors: opaque hashed session token scoped to the shop | Accepted |
| [055](055-web-chat-abuse-protection.md) | Abuse protection for the public chat endpoints | Accepted |
| [056](056-widget-served-by-backend-no-build.md) | Widget is one dependency-free script served by the backend | Accepted |
| [059](059-order-data-lives-in-backend-n8n-uses-signed-api.md) | Order data lives in the backend; n8n uses the signed internal API | Accepted |
| [060](060-workflow-logic-as-tested-js-built-into-workflow-json.md) | Workflow logic is tested JS built into the workflow JSON | Accepted |
| [061](061-llm-proposes-code-commits-for-orders.md) | Parser proposes, code prices and commits; rule-based parser first | Accepted |
| [062](062-owner-confirmation-via-paired-chat.md) | Owner confirms from a chat paired with a one-time code | Accepted |
| [063](063-order-idempotency-and-failure-handling.md) | Order idempotency and failure handling | Accepted |
| [064](064-order-smoke-task-on-the-box.md) | Server-ops task proves the live order chain with a throwaway shop | Accepted |
| [065](065-order-intake-engine-module-name-and-boundary.md) | ORDER-INTAKE-ENGINE: a separate module that reads customer input | Accepted |
| [066](066-model-provider-configurable-key-via-secure-path.md) | Model provider and model are configuration; key via the secure server path | Accepted |
| [067](067-model-proposes-code-validates-and-converts.md) | Model returns items only; code resolves, converts units and validates | Accepted |
| [068](068-model-output-is-untrusted-and-prompt-injection.md) | Model output is untrusted; prompt-injection defence | Accepted |
| [069](069-input-types-and-where-speech-plugs-in.md) | Input type field now, speech-to-text later | Accepted |
| [070](070-failure-modes-fallback-and-cost-limits.md) | Failure modes, fallback and cost limits | Accepted |
| [071](071-parse-storage-metadata-and-retention.md) | Every parse is stored with metadata; raw text kept 90 days | Accepted |
| [072](072-openrouter-as-model-provider.md) | OpenRouter as the model provider | Accepted |
| [073](073-intake-parses-review-api-and-live-eval.md) | Review API for parses and a live evaluation task | Accepted |
| [074](074-manual-server-power-workflow.md) | Manual start/stop workflow for the dev server | Accepted |
| [075](075-ambiguity-guard-in-code-and-unit-reply.md) | Ambiguous items decided in code; wrong unit gets the catalog unit | Accepted |
| [076](076-dashboard-orders-catalog-pairing-screens.md) | Dashboard orders, catalog and pairing screens; read-only orders API | Accepted |
| [077](077-payment-detection-staged-per-shop-gateway.md) | Payment detection: per-shop gateway, two stages | Proposed |
| [078](078-order-and-payment-state-machine.md) | Order state machine with payment | Proposed |
| [079](079-payments-table-and-amounts.md) | Payments table, paise, partial/duplicate/late | Proposed |
| [080](080-payment-webhook-security-and-reconciliation.md) | Payment webhook security and reconciliation | Proposed |
| [081](081-receipts.md) | Receipts from frozen order data | Proposed |
| [082](082-qr-delivery-and-expiry-per-channel.md) | QR/link delivery and expiry per channel | Proposed |
| [083](083-shop-gateway-credentials-handling.md) | Shop gateway credentials: secure path only | Proposed |
