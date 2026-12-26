# 074: Manual start/stop workflow for the dev server

## Context
Piyush asked to shut the dev server down between work sessions (cost). Stop/start existed only through the `ec2-power` Lambda, whose token is his, so threads and CI could not do it. Deploy and Server ops already start the box when needed.

## Options
1. Use the Lambda only (needs his token every time).
2. A manual GitHub workflow using the existing OIDC role, plus `ec2:StopInstances` on this one instance.
3. Power the box off over SSM (needs the instance shutdown behavior to be "stop"; unverifiable by the role).

## Choice
Option 2: workflow `Server power` with actions `status`, `stop`, `start`. The role gains `StopInstances` for this instance only; it still has no `TerminateInstances`, so nothing can delete the box. The role change is applied by re-running `infra/github-oidc/setup.sh` (safe to re-run).

## Reason
Same secure path as every other server task, auditable in Actions, no new secrets. Note: public IP changes on start; the Cloudflare tunnel does not depend on it. While stopped, the dev site, n8n and bots are offline.
