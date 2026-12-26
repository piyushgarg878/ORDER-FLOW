# 035. Backend image in GHCR, tagged by commit SHA
Status: Accepted, amended by 042 (frontend image added) · Date: 2026-12-25
## Context
The deploy step needs an image it can pull on EC2. The box has 2 GB RAM, so building there is not an option (DEPLOY.md already says so). We want to ship exactly what CI tested and be able to roll back.
## Options
1. Build on EC2. Slow, starves the box, not traceable to a commit.
2. Docker Hub. A second account and secret; limited private images.
3. GitHub Container Registry (GHCR). Same login as GitHub, pushes use the built-in `GITHUB_TOKEN`, free at our size.
## Decision
Option 3. Each merge to `dev` builds `ghcr.io/<owner>/order-flow-backend:<full-commit-sha>`. No moving `latest` tag, so a deploy or rollback always names an exact version. Only the backend is built: per ADR 026 the frontend runs on a managed host with its own git-based deploy, and a frontend container on the 2 GB box is deliberately avoided.
## Reason and trade-offs
Rollback is just redeploying an older SHA. The server needs a read-only GHCR pull credential (handled in the deploy PR). Old images accumulate in GHCR; add a retention rule later if it matters. If the frontend later moves to EC2 (see 026), add a second job here.
