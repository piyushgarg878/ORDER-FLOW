# 060. Workflow logic is plain JS with unit tests, built into the workflow JSON
Status: Accepted · Date: 2026-12-26
## Context
Logic written directly inside n8n Code nodes cannot be linted, unit tested or diffed sensibly, and the JSON file is the only thing the server imports (ADR 044). The echo workflow was small enough not to matter; order handling is not.
## Options
1. Hand-edit the logic in the n8n editor and export. Not reviewable, easy to drift from git.
2. Many small n8n nodes (IF, Set, HTTP Request). Visual, but branching on parsed text and signing requests is awkward, and none of it is testable outside n8n.
3. Source modules in `backend/n8n/src` (`parse.js`, `handler.js`, `api.js`) with `node --test` tests, and `build.mjs` that bundles them into the Code nodes of `order-intake-workflow.json`. CI fails if the committed JSON is stale.
## Decision
Option 3. The workflow has four nodes: Webhook, Verify signature, Handle message, Respond. The modules are pure except through an injected `api`, so the same code runs in tests, in the smoke test and in n8n. The old echo workflow is removed and its webhook path is taken over by workflow id `orderflowInbound01`; `n8n-import` retires `orderflowEcho01` so only one workflow answers the path.
## Consequences
Changes go through a PR, tests and the existing import task. Less visual in the n8n editor (the logic is one Code node), which is accepted. The Code node needs only settings already in place (ADR 044): `$env` access, `crypto`, `ORDERFLOW_HMAC_SECRET`. The backend URL comes from optional `ORDERFLOW_BACKEND_URL`, defaulting to `https://api.eightbytes.space`.
## Addendum (2026-12-26)
First import failed with "conflict with one of the webhooks": unpublishing the old workflow only takes effect in the running n8n after a restart. `n8n-import` now restarts n8n between retiring the old workflow and publishing the new one (two restarts in total, about a minute of n8n downtime; the backend retries meanwhile).
