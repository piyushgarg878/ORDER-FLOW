# CI/CD

How code gets checked and shipped. Decisions: [033](decisions/033-github-actions-over-jenkins.md), [034](decisions/034-defer-ecs-stay-on-compose.md).

## Pipeline overview
1. **CI** (`.github/workflows/ci.yml`): runs on every pull request to `dev` and every push to `dev`. (Done)
2. **Image build** (`.github/workflows/images.yml`): on merge to `dev`, builds the backend and frontend Docker images and pushes them to GHCR as `ghcr.io/<owner>/order-flow-{backend,frontend}:<commit-sha>`. See [035](decisions/035-container-images-ghcr-sha-tags.md) and [042](decisions/042-frontend-on-the-box-built-in-ci.md). The frontend image is built for dev (http mode, backend at `https://api.eightbytes.space`).
3. **Deploy** (`.github/workflows/deploy.yml`, `deploy/deploy-service.sh`): after each image build, backend then frontend are deployed automatically to the `dev` environment (the EC2 box). A `production` environment with a required reviewer is added later without changing the workflow. See [036](decisions/036-dev-environment-first-production-later.md) and [037](decisions/037-ssh-deploy-with-health-check-rollback.md) (superseded in part by [038](decisions/038-deploy-via-ssm-with-github-oidc.md)).

## What CI runs
| Job | Runs when | Steps |
|---|---|---|
| backend | `backend/Cargo.toml` exists | `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test` (cargo cache) |
| frontend | `frontend/package.json` exists | `npm ci`, `npm run lint` (type check), `npm test` if defined, `npm run build` |
| ci-ok | always | Single summary check; fails if any job failed. Use this one in branch protection. |

The backend job switches on by itself once the Rust backend lands in `dev`. Nothing here needs secrets.

## Branch protection (you must set this in GitHub)
Settings > Branches > Add branch ruleset (or classic rule) for `dev`:
- Require a pull request before merging
- Require status checks to pass: select **ci-ok** (it appears after CI has run once)
- Require branches to be up to date before merging
- Block force pushes and deletion

Tip: requiring only `ci-ok` means the rule keeps working whether the backend job runs or is skipped.

## Learning notes
- A *workflow* is a YAML file; it has *jobs*; jobs have *steps*. Each job gets a fresh Ubuntu VM.
- `concurrency` cancels outdated runs, saving free minutes.
- Caching (`rust-cache`, `setup-node cache`) reuses downloaded dependencies between runs.
- `permissions: contents: read` gives the workflow the minimum token rights.

## Deploying to the `dev` environment

Access path: GitHub OIDC -> short-lived AWS role -> SSM Run Command ([038](decisions/038-deploy-via-ssm-with-github-oidc.md)). No SSH, no stored AWS keys.

### 1. One-time AWS setup (you do this)
On your Mac with the AWS CLI signed in as an admin:

    ./infra/github-oidc/setup.sh <instance-id> <region>

It (a) adds GitHub as an OIDC identity provider, (b) creates role `order-flow-github-deploy` that only this repo's `dev` environment can assume (both the name and the numeric-id forms of the OIDC `sub` claim are accepted), allowed to describe instances, start **that** instance and run shell commands on **that** instance, and (c) makes sure the instance has a role with `AmazonSSMManagedInstanceCore` so the SSM agent (preinstalled on Amazon Linux 2023) can register. It prints the values below. It is safe to re-run.

### 2. GitHub environment (you do this)
Settings > Environments > New environment, name exactly `dev`, no required reviewers. Under **Environment variables** (variables, not secrets; none are sensitive) add:

| Variable | Value |
|---|---|
| `AWS_ROLE_ARN` | `arn:aws:iam::<account>:role/order-flow-github-deploy` (printed by the script) |
| `AWS_REGION` | the instance's region, e.g. `ap-southeast-2` |
| `EC2_INSTANCE_ID` | `i-...` |

Until all three exist, the deploy job skips itself with a warning instead of failing. The old `EC2_HOST`, `EC2_USER`, `EC2_SSH_KEY`, `EC2_KNOWN_HOSTS` secrets are no longer used; delete them if you created them.

### 3. One-time server setup
**Easiest: the "Configure server env" workflow** (ADR 040). Add the environment **secret** `DATABASE_URL` (the Neon connection string) to `dev`, re-run `./infra/github-oidc/setup.sh <instance-id> <region>` once (it adds two small IAM permissions for the temporary secret handoff), then Actions > Configure server env > Run workflow. It fills `backend.env` for you: generated keys are only created when missing and never overwritten, nothing secret is printed. Back up `TOKEN_ENC_KEY` off the server afterwards. It does not edit the n8n container settings (the `ORDERFLOW_HMAC_SECRET` copy lands in `.env`, but n8n's compose file must pass it and the two env vars below through, then `docker compose up -d n8n`).

**Manual alternative** with `bin/set-secret`:
On the box (the repo checkout at `/opt/order-flow/repo` follows `dev`). `bin/set-secret` now takes an optional target file and can generate or copy secrets without ever showing them:

    cd /opt/order-flow
    git -C repo pull
    install -m 755 repo/infra/server/set-secret bin/set-secret
    bin/set-secret --gen base64 TOKEN_ENC_KEY backend.env
    bin/set-secret --gen hex N8N_HMAC_SECRET backend.env
    bin/set-secret --copy N8N_HMAC_SECRET backend.env ORDERFLOW_HMAC_SECRET .env   # n8n reads this one
    printf 'https://api.eightbytes.space\n' | bin/set-secret PUBLIC_BASE_URL backend.env
    printf 'https://n8n.eightbytes.space/webhook/orderflow-inbound\n' | bin/set-secret N8N_WEBHOOK_URL backend.env
    printf 'https://agentflow.eightbytes.space\n' | bin/set-secret ALLOWED_ORIGINS backend.env
    printf 'true\n' | bin/set-secret COOKIE_SECURE backend.env
    bin/set-secret DATABASE_URL backend.env        # hidden prompt: paste the Neon string yourself
    sudo docker compose up -d n8n                  # so n8n picks up ORDERFLOW_HMAC_SECRET

Where the non-secret values come from:

| Setting | Value | Why |
|---|---|---|
| `PUBLIC_BASE_URL` | `https://api.eightbytes.space` | The backend's own subdomain (ADR 026). Needs a tunnel route, below. |
| `N8N_WEBHOOK_URL` | `https://n8n.eightbytes.space/webhook/orderflow-inbound` | n8n host plus the webhook path in `backend/n8n/echo-workflow.json`. Production URL: only answers once the workflow is imported and active (not `/webhook-test/`). |
| `ALLOWED_ORIGINS` | `https://agentflow.eightbytes.space` | The frontend's host; the browser calls it and it proxies `/api`. |

Add the backend to the tunnel (`cloudflared/config.yml`, above the 404 rule), then:

        - hostname: api.eightbytes.space
          service: http://localhost:8080

    cloudflared tunnel route dns order-flow api.eightbytes.space
    sudo systemctl restart cloudflared-order-flow

On the n8n container also set `N8N_BLOCK_ENV_ACCESS_IN_NODE=false` and `NODE_FUNCTION_ALLOW_BUILTIN=crypto` (DEPLOY.md step 5).

**Frontend later:** the frontend image bakes `BACKEND_URL` at build time and defaults to `http://localhost:8080`, which from inside its container is the container itself. When it moves from mock to http mode, build it with `BACKEND_URL=https://api.eightbytes.space` and `FRONTEND_API_MODE=http`.

`backend.env` ends up mode 600, owned by you; the deploy runs as root and can read it. Back up `TOKEN_ENC_KEY` somewhere other than the server (ADR 012). Steps 4 to 6 of `backend/DEPLOY.md` (tunnel hostname, n8n workflow, first account) still apply. Port 22 no longer has to be open to the internet for deploys; close it in the security group if you do not log in over SSH.

Add this to the server `README.md` and `Changelog` (on the box; I cannot edit it from here):
- Layout: `bin/set-secret` (versioned in the repo at `infra/server/set-secret`), `backend/` (compose file, `current_image`, `previous_image`; written by CI), `backend.env` (secrets), `deploys.log` (one line per deploy event).
- Commands: logs `sudo docker compose -p order-flow-backend -f backend/docker-compose.yml logs -f backend`; manual rollback: Actions > Deploy > Run workflow with an older commit SHA.
- Notes: deploys arrive through AWS SSM (agent `amazon-ssm-agent`, instance role with `AmazonSSMManagedInstanceCore`); the deploy job starts the instance if the power Lambda stopped it.
- Changelog: `<date>: Updated bin/set-secret (target file, --gen, --copy); attached SSM instance profile; added the backend service deployed by GitHub Actions (dev environment) via SSM. See repo docs/cicd.md and ADRs 036, 037, 038.`

### 4. What a deploy does
Assume the AWS role, start the instance if it is stopped and wait for the SSM agent to be Online (up to about 6 minutes), send the compose file and `deploy-backend.sh` from the exact commit, log in to GHCR with a one-run token, pull `order-flow-backend:<sha>`, `compose up -d`, wait up to 60 s for `/health`. On failure it redeploys the previous image and the job turns red with the script's output in the log; `deploys.log` on the box has the history.

### Adding `production` later
Create a `production` environment (required reviewers, its own `AWS_ROLE_ARN` / `AWS_REGION` / `EC2_INSTANCE_ID` for the production server; re-run `setup.sh` with `production` as the third argument), add `production` to the options in `deploy.yml`'s manual trigger, and run Deploy with a SHA that already ran on dev.

### Not covered yet
The frontend (running on this box today, built by hand per the server README) is not deployed by CI.

## Server ops (manual tasks)
Actions > Server ops > Run workflow, pick `dev` and a task (ADR 041). All run through OIDC + SSM, print no secrets, keep timestamped backups of any file they change, and are safe to run twice.

| Task | What it does |
|---|---|
| `status` | Read-only: containers, tunnel service, local and public health codes, tunnel hostnames, memory/disk, last deploys |
| `tunnel-route` | Adds `api.eightbytes.space` to `cloudflared/config.yml` (validated), creates the DNS route, restarts the tunnel |
| `n8n-import` | Imports `backend/n8n/echo-workflow.json` into n8n (fixed id, so re-runs update it), activates it, restarts n8n and probes the webhook path (ADR 044) |
| `n8n-status` | Read-only: lists n8n workflows and probes `/webhook/orderflow-inbound` (404 = inactive) |
| `n8n-env` | Adds `ORDERFLOW_HMAC_SECRET`, `N8N_BLOCK_ENV_ACCESS_IN_NODE=false`, `NODE_FUNCTION_ALLOW_BUILTIN=crypto` to the n8n service in `docker-compose.yml`, validates, restarts n8n (needs `ORDERFLOW_HMAC_SECRET` in `.env`; run Configure server env first) |

Changelog lines for the server README (use the date of the run): `tunnel-route`: "Published api.eightbytes.space (tunnel -> localhost:8080) via the Server ops workflow"; `n8n-import`: "Imported and activated the ORDER-FLOW echo workflow in n8n via the Server ops workflow (ADR 044)"; `n8n-env`: "n8n now receives ORDERFLOW_HMAC_SECRET, N8N_BLOCK_ENV_ACCESS_IN_NODE=false, NODE_FUNCTION_ALLOW_BUILTIN=crypto".

### Frontend on the box
Both services follow the same path: CI copies `frontend/docker-compose.yml` to `/opt/order-flow/frontend/`, the script pulls `order-flow-frontend:<sha>`, starts it on `127.0.0.1:3000` (the tunnel already points `agentflow.eightbytes.space` there), waits for `/` to answer, and rolls back on failure. Run `Server ops > retire-old-frontend` once so the old on-box-build `frontend` service in `/opt/order-flow/docker-compose.yml` cannot start by accident (it would fight for port 3000). To redeploy or roll back one service: Actions > Deploy > Run workflow, pick the SHA and `service`.

Server README changelog line: `<date>: Frontend now runs from a CI-built image (frontend/docker-compose.yml, port 3000) deployed by GitHub Actions; removed the old frontend build service from docker-compose.yml. See ADR 042.`

## Temporary open sign-in (dev only)
ADR 043. Turn on: Actions > Configure server env > `auth_mode: open`. Turn off: run it again with `auth_mode: password` (the default). The backend is recreated automatically so it takes effect. While it is on, any email and password signs in as one shared account, the login page shows a banner and the backend logs a warning. The site is public, so keep test data only, and switch it off before any real seller data or production.
Server README changelog line: `<date>: Backend AUTH_MODE set to <open|password> via the Configure server env workflow (ADR 043).`
