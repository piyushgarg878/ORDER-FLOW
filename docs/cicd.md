# CI/CD

How code gets checked and shipped. Decisions: [033](decisions/033-github-actions-over-jenkins.md), [034](decisions/034-defer-ecs-stay-on-compose.md).

## Pipeline overview
1. **CI** (`.github/workflows/ci.yml`): runs on every pull request to `dev` and every push to `dev`. (Done)
2. **Image build** (`.github/workflows/images.yml`): on merge to `dev`, builds the backend Docker image and pushes it to GHCR as `ghcr.io/<owner>/order-flow-backend:<commit-sha>`. See [035](decisions/035-container-images-ghcr-sha-tags.md). The frontend is not containerised: it deploys on its managed host (ADR 026).
3. **Deploy** (`.github/workflows/deploy.yml`, `deploy/deploy-backend.sh`): after each image build, the backend is deployed automatically to the `dev` environment (the EC2 box). A `production` environment with a required reviewer is added later without changing the workflow. See [036](decisions/036-dev-environment-first-production-later.md) and [037](decisions/037-ssh-deploy-with-health-check-rollback.md).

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

### 1. Create the GitHub environment and secrets (you do this)
Settings > Environments > New environment, name it exactly `dev` (leave "Required reviewers" off). In that environment add **Environment secrets**:

| Secret | Value |
|---|---|
| `EC2_HOST` | the box's public DNS name or IP |
| `EC2_USER` | `ec2-user` |
| `EC2_SSH_KEY` | the **private** half of a key made only for deploys (see below) |
| `EC2_KNOWN_HOSTS` | recommended: output of `ssh-keyscan -t ed25519 <host>`; pins the server so nobody can impersonate it |

Until `EC2_HOST`, `EC2_USER` and `EC2_SSH_KEY` exist, the deploy job skips itself with a warning instead of failing.

Make the deploy key on your laptop: `ssh-keygen -t ed25519 -f ~/.ssh/order-flow-deploy -C order-flow-deploy -N ""`. Put the `.pub` line in `~ec2-user/.ssh/authorized_keys` on the server and paste the private file into the GitHub secret. Never paste it in chat.

### 2. One-time server setup (documented, nothing automatic)
On the box, in `/opt/order-flow`:
- Create `/opt/order-flow/backend.env` (mode 600, root) with the variables from `backend/.env.example`; use `bin/set-secret` for each value. Steps 2 and 4 to 6 of `backend/DEPLOY.md` still apply (secrets, tunnel hostname, n8n side, first account).
- Port 22 must accept connections from GitHub's runners (security group). Keep password login off.

Then add this to the server `README.md` (Layout and Commands) and `Changelog`:
- Layout: `backend/` (compose file and `current_image` / `previous_image`, written by CI), `backend.env` (secrets), `deploys.log` (one line per deploy event).
- Commands: logs `sudo docker compose -p order-flow-backend -f backend/docker-compose.yml logs -f backend`; manual rollback: Actions > Deploy > Run workflow with an older commit SHA.
- Changelog: `<date>: Added the backend service, deployed by GitHub Actions (dev environment) over SSH using a dedicated deploy key. See repo docs/cicd.md and ADRs 036, 037.`

### 3. What a deploy does
Copy `docker-compose.yml`, copy `deploy-backend.sh`, log in to GHCR with a one-run token, pull `order-flow-backend:<sha>`, `compose up -d`, wait up to 60 s for `/health`. On failure it redeploys the previous image and the job turns red; `deploys.log` shows what happened.

### Adding `production` later
Create a `production` environment (required reviewers, its own `EC2_*` secrets for the production server), add `production` to the options in `deploy.yml`'s manual trigger, and run Deploy with a SHA that already ran on dev.

### Not covered yet
The frontend (running on this box today, built by hand per the server README) is not deployed by CI.
