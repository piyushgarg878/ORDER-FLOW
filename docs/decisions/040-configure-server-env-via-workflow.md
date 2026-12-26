# 040. Fill the server's env file from a manual workflow, secrets via SecureString
Status: Accepted · Date: 2026-12-26
## Context
`backend.env` had to be created by hand on the box, which is slow and error prone. Piyush asked us to do it. Rule: secrets never appear in chat, git or logs.
## Options
1. Keep manual `bin/set-secret` steps. Safe, but needs a person on the server for every environment.
2. A manual GitHub workflow runs a versioned script on the box through the existing SSM path. Generated keys are created on the server and never leave it; the one external secret (`DATABASE_URL`) comes from a GitHub environment secret.
3. Put all secrets in SSM Parameter Store and have the app read them at start. Cleaner long term, but an app change and a standing IAM grant to the instance.
## Decision
Option 2. `.github/workflows/configure-server.yml` (manual, `dev`) runs `deploy/configure-env.sh` as root on the box. It generates `TOKEN_ENC_KEY` and `N8N_HMAC_SECRET` only when missing and never overwrites them, syncs the HMAC into n8n's `.env`, writes the non-secret settings from ADR 039, keeps files at mode 600, and prints key names only. `DATABASE_URL` is not put in the SSM command text (command history stores it); the workflow writes it as a `SecureString` parameter under `/order-flow/<env>/tmp/`, the server reads it with its instance role, and the workflow deletes it at the end, always.
## Reason and trade-offs
No secret in chat, git, workflow logs or command history. Cost: two extra IAM statements (the deploy role can put and delete only that temporary path; the instance role can read only that path), added by `infra/github-oidc/setup.sh`. The generated `TOKEN_ENC_KEY` exists only on the server, so it must be backed up somewhere else by Piyush (ADR 012). Revisit option 3 when production needs rotation.
