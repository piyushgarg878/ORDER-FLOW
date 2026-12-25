# CI/CD

How code gets checked and shipped. Decisions: [032](decisions/032-github-actions-over-jenkins.md), [033](decisions/033-defer-ecs-stay-on-compose.md).

## Pipeline overview
1. **CI** (`.github/workflows/ci.yml`): runs on every pull request to `dev` and every push to `dev`. (Done)
2. **Image build** (`.github/workflows/images.yml`): on merge to `dev`, builds the backend Docker image and pushes it to GHCR as `ghcr.io/<owner>/order-flow-backend:<commit-sha>`. See [034](decisions/034-container-images-ghcr-sha-tags.md). The frontend is not containerised: it deploys on its managed host (ADR 026).
3. **Deploy** (planned): manual approval via the `production` environment, then SSH to EC2 and run `deploy.sh`.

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
