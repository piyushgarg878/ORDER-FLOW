# 037. Deploy over SSH with a versioned script, health check and rollback
Status: Superseded by 038 (SSH replaced by SSM; script, health check and rollback stay) · Date: 2026-12-25
## Context
The deploy must reach one EC2 box, pull a specific image, and never leave it broken. Server changes must be documented, and secrets must stay out of git and logs.
## Options
1. SSH from the CI runner, run a script. Simple, no agent; needs port 22 reachable from GitHub's runners.
2. AWS SSM Run Command (no open port, IAM instead of keys). Better isolation, but needs an instance role, IAM user or OIDC role, and more setup.
3. A pull-based agent on the box (watchtower, a cron). No inbound access, but less control, no health-gated rollback, harder to see in CI.
## Decision
Option 1 now. `deploy/deploy-backend.sh` (versioned in the repo, copied to the server on each deploy so the script always matches the commit) pulls `order-flow-backend:<sha>`, runs `docker compose up -d`, polls `/health` for 60 s, and on failure re-deploys the previous image and fails the job. It records `current_image`, `previous_image` and a line per event in `/opt/order-flow/deploys.log`. A short-lived `GITHUB_TOKEN` (read packages) logs the server in to GHCR for the pull only, then logs out, so no long-lived registry credential lives on the box. Host identity is pinned with an `EC2_KNOWN_HOSTS` secret.
## Reason and trade-offs
Cheapest path that has a real safety net. Risks: port 22 must accept GitHub runner IPs (they change; key-only login, no password), and the box being stopped (see `infra/ec2-power`) makes a deploy fail until it is started. Revisit with SSM when production is added or if opening 22 is unacceptable.
