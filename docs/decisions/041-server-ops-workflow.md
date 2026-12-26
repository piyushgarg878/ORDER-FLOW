# 041. Named server tasks as a manual workflow ("Server ops")
Status: Accepted · Date: 2026-12-26
## Context
Besides deploys, the box needs a few one-off or occasional changes (publish a hostname in the tunnel, give n8n new environment settings) and a way to see its state. Doing these by hand leaves no record; free-form remote shell from CI would be too powerful.
## Options
1. By hand on the server. No audit trail, easy to forget the changelog.
2. A workflow that runs arbitrary commands typed into an input. Flexible, but anyone who can run workflows can run anything as root.
3. A manual workflow with a fixed menu of tasks, each a function in a versioned script (`deploy/server-ops.sh`).
## Decision
Option 3. Tasks: `status` (read-only), `tunnel-route` (adds `api.eightbytes.space` to the tunnel ingress, DNS route, restarts the tunnel), `n8n-env` (passes `ORDERFLOW_HMAC_SECRET` and the two code-node settings into the n8n service and restarts n8n). Each change takes a timestamped backup, validates before applying, is idempotent, and never prints secrets. New tasks are added by pull request, so they are reviewed and in git history.
## Reason and trade-offs
Auditable and reviewable, and the run log is the changelog evidence. Cost: the script edits the server's compose and tunnel files in place, so it depends on their current layout (it fails with a clear message when an anchor line is not found, instead of guessing). Restarting n8n or the tunnel briefly interrupts them.
