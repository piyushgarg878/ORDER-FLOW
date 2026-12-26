# 044. Import and activate n8n workflows with a server-ops task
Status: Accepted · Date: 2026-12-26
## Context
The backend sends each customer message to n8n at `/webhook/orderflow-inbound`, signed with an HMAC (ADR 028). The workflow that answers it (`backend/n8n/echo-workflow.json`) lived only in the repo, so someone had to click through the n8n UI to import and activate it. That step is manual, easy to forget and not recorded anywhere.
## Options
1. Import by hand in the n8n UI. Simple, but not repeatable and invisible in the changelog.
2. Call the n8n REST API from CI. Needs an n8n API key stored as a secret and exposes more surface.
3. A `server-ops` task that runs the n8n CLI inside the container (`import:workflow`, activate, restart). Same OIDC + SSM path as the other ops (ADR 041), no new secret.
## Decision
Option 3: tasks `n8n-import` (import the versioned workflow file, activate it, restart n8n, probe the webhook) and `n8n-status` (list workflows, probe the path). The workflow carries a fixed `id`, so re-running updates it in place. The probe sends an unsigned empty request and prints only the HTTP code: 404 means inactive, anything else means the workflow answered.
## Consequences
Workflow changes go through a PR and are applied by one workflow run; the file in git is the source of truth. A restart briefly interrupts n8n (the backend retries events, ADR 028). Activation through the CLI needs a restart on n8n 1.x. The CLI command names changed between n8n releases, so the task tries both forms; if neither applies, the output says so.
