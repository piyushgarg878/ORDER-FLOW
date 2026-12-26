# Architecture overview

A short, plain map of what is built so far. Details live in the linked docs and ADRs. No secret values appear here or anywhere in the repo.

## What it is
Order Flow is an AI order assistant for sellers. A seller connects a Telegram bot; customers message it; the backend stores and forwards each message to n8n, which works out what to do and sends a reply. A web dashboard lets the seller manage their bots.

## Diagram

```
 Customer (Telegram)                         Seller (browser)
        |                                           |
        v                                           v
  Telegram servers                   https://agentflow.eightbytes.space
        |  webhook                                  |  /api proxy
        v                                           v
 +--------------------- Cloudflare Tunnel (no open ports) ---------------------+
 |                                                                             |
 |  EC2 box (Docker Compose, 2 GB RAM)                                         |
 |                                                                             |
 |   Backend (Rust) <--------- signed HTTP (HMAC) ---------> n8n workflows     |
 |   api.eightbytes.space           reply / POST /internal/send                |
 |        |                                                                    |
 |   Frontend (Next.js)  agentflow.eightbytes.space                            |
 +-----------|-----------------------------------------------------------------+
             v
     Neon Postgres (free, Sydney)
```

## Components
| Component | What it does | Where |
|---|---|---|
| Backend (Rust, Axum) | Receives Telegram webhooks, saves each event in Postgres, hands it to n8n, relays the reply, holds bot tokens (encrypted), serves the REST API | `backend/`, [ADR 022](decisions/022-rust-backend-control-plane-n8n-workflows.md), [027](decisions/027-channel-adapter-pattern.md), [029](decisions/029-backend-structure-and-persistence.md) |
| n8n | Runs the order workflows (understand message, decide, reply). Never sees bot tokens | EC2, `backend/n8n/` |
| Frontend (Next.js) | Seller dashboard: login, bots list, create and link a bot. Mock mode or http mode against the backend | `frontend/`, [ADR 024](decisions/024-frontend-architecture.md), [0002](decisions/0002-frontend-design-system.md) |
| Postgres (Neon Free, Sydney) | All data: accounts, bots, conversations, inbound event queue | hosted, [ADR 015](decisions/015-hosted-postgres-neon-free-tier.md) |
| Channel adapters | One per messaging platform (Telegram first) so other channels can be added later | [ADR 027](decisions/027-channel-adapter-pattern.md) |

## How a message flows
1. A customer messages the seller's Telegram bot; Telegram calls `api.eightbytes.space/webhooks/telegram`.
2. The backend saves the event in `inbound_events` (duplicates ignored) and answers 200 quickly ([ADR 009](decisions/009-webhook-ingestion-and-idempotency.md)).
3. A worker picks the event up and POSTs it to n8n, signed with an HMAC ([ADR 028](decisions/028-dispatcher-inbox-hmac-n8n.md)).
4. n8n replies in the response, or later calls `POST /internal/send`. The backend adds the bot token and sends it through Telegram.
5. If n8n is down, the worker retries with growing delays (up to 6 attempts), then marks the event `failed`.

## Hosting
- **EC2** (Sydney, 2 GB): backend, frontend and n8n run as Docker containers, bound to localhost only.
- **Cloudflare Tunnel** publishes three hostnames: `api.`, `n8n.` and `agentflow.eightbytes.space`. No inbound ports are open ([ADR 039](decisions/039-backend-hostname-api-eightbytes-space.md), [042](decisions/042-frontend-on-the-box-built-in-ci.md)).
- **Lambda `ec2-power`**: start, stop or check the one EC2 instance through a token-protected URL, so the box can be off when idle (`infra/ec2-power/`).
- Stack choice: [ADR 018](decisions/018-platform-stack-nextjs-rust-postgres.md); hosting split: [026](decisions/026-hosting-and-deployment-split.md); Compose now, ECS later: [034](decisions/034-defer-ecs-stay-on-compose.md).

## CI/CD
```
PR to dev -> CI (fmt, clippy, tests, lint, build) -> merge -> build images -> GHCR (tag = commit SHA)
          -> deploy: GitHub OIDC -> short-lived AWS role -> SSM Run Command -> EC2
             pull image, compose up, health check, roll back on failure
```
- GitHub Actions, not Jenkins ([033](decisions/033-github-actions-over-jenkins.md)); images in GHCR ([035](decisions/035-container-images-ghcr-sha-tags.md)).
- Deploy goes through SSM with OIDC, so there is no SSH and no stored AWS keys ([038](decisions/038-deploy-via-ssm-with-github-oidc.md), [037](decisions/037-ssh-deploy-with-health-check-rollback.md)). The deploy starts the instance if the Lambda stopped it.
- `dev` environment first; `production` with a required reviewer comes later ([036](decisions/036-dev-environment-first-production-later.md)).
- Server tasks (configure env, tunnel route, status) are manual workflows ([040](decisions/040-configure-server-env-via-workflow.md), [041](decisions/041-server-ops-workflow.md)). Full detail: [cicd.md](cicd.md).

## Secrets
- Kept only in GitHub environment secrets and in mode-600 files on the server (`backend.env`, `.env`), never in git or chat ([ADR 012](decisions/012-secrets-handling.md)).
- `bin/set-secret` and the Configure server env workflow write them without printing them.
- Bot tokens are encrypted in the database with `TOKEN_ENC_KEY`; losing that key means sellers re-enter their tokens, so it is backed up off the server.
- n8n and the backend share one HMAC secret to sign requests.

## Failure modes
| What fails | Effect | Mitigation |
|---|---|---|
| n8n down | Replies delayed | Events stay queued in Postgres and retry |
| Backend deploy bad | Service unhealthy | Health check, automatic rollback to the previous image; manual rollback by SHA |
| Neon asleep or down | First query slow, or errors | Free tier wakes on use; 6-hour restore window only |
| EC2 stopped | Everything offline | Deploy or Lambda starts it |
| Memory pressure (2 GB) | Containers killed | Per-container limits; no builds on the box |
| Data loss | Beyond Neon's restore window | No backups or login yet ([032](decisions/032-defer-auth-and-backups.md)); test data only |

## Cost
Roughly a small EC2 instance plus a tiny Lambda; Neon, GitHub Actions, GHCR and Cloudflare Tunnel are on free tiers; Telegram is free. LLM calls are the main variable cost ([cost-and-risks.md](cost-and-risks.md)).

## Not built yet
Login and signup gating and daily DB backups (deferred, 032), the real n8n order workflow (only an echo workflow exists), managed-bot one-tap linking (returns 501 until a spike), and the `production` environment.

## More
[Decision log](decisions/README.md) · [Product plan](product-plan.md) · [Platform architecture](platform-architecture.md) · [Context store](context-store.md) · [Build plan](build-plan.md)
