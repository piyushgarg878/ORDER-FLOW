# 038. Deploy through AWS SSM with GitHub OIDC instead of SSH
Status: Accepted · Date: 2026-12-26 · Supersedes the access method of 037
## Context
037 deployed over SSH. That needs port 22 open to GitHub's changing runner IPs and a long-lived private key in GitHub. The box is also stopped and started by the `ec2-power` Lambda, so its public IP changes and it may be off at deploy time.
## Options
1. Keep SSH. Simplest; open port, stored key, IP changes break `EC2_HOST`.
2. SSM Run Command with GitHub OIDC. No inbound ports, no stored AWS keys (GitHub proves its identity to AWS per run), addressed by instance ID so IP changes do not matter, and AWS can start the instance first. Needs a one-time IAM setup and the SSM agent on the box.
3. Pull-based agent on the box. No access needed from outside, but no health-gated result visible in CI.
## Decision
Option 2. The deploy job assumes an IAM role through OIDC. The role trusts only this repo's `dev` environment: `repo:piyushgarg878/ORDER-FLOW:environment:dev`, or the same with numeric ids (`repo:piyushgarg878@118986313/ORDER-FLOW@1506030165:environment:dev`), because GitHub puts ids in the `sub` claim for this repo (found by printing the claims; the plain form was refused), and can only: describe instances, start **this** instance, and run `AWS-RunShellScript` on **this** instance. The job starts the instance if stopped, waits for the SSM agent to report Online, sends the same `deploy-backend.sh` (compose file and script bundled from the exact commit), and fails the job if the command fails. Health check and automatic rollback are unchanged (037). Per-environment GitHub **variables** (not secrets, none are sensitive): `AWS_ROLE_ARN`, `AWS_REGION`, `EC2_INSTANCE_ID`. A later `production` environment gets its own role whose trust names `environment:production`.
## Reason and trade-offs
Strictly less to leak: no SSH key, no open port, credentials expire in an hour. Costs: one-time IAM setup (`infra/github-oidc/setup.sh`), and the short-lived GHCR token appears in the SSM command record (expired within the run, read-only for packages). SSM Run Command is free. SSH port 22 can now be closed in the security group (the Cloudflare tunnel is outbound, so nothing else needs it); keep it only if you still log in that way.
