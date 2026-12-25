# 033. GitHub Actions for CI/CD, not Jenkins

Status: Accepted · Date: 2026-12-25

## Context
ORDER-FLOW needs automated checks on every change and a repeatable way to build images and deploy to one EC2 box. The code already lives on GitHub, the team is one person, and cost must stay near zero.

## Options
1. Jenkins on its own server. Very flexible, but it is another machine to pay for, patch, secure and back up, and its plugin ecosystem is a failure mode of its own.
2. GitHub Actions. Runs where the code is, no server to run, free minutes for the volume we have, built-in secrets, environments and manual approvals.
3. Another hosted CI (CircleCI, GitLab CI). Works, but adds a second vendor and second place for secrets with no benefit here.

## Decision
Option 2. Workflows live in `.github/workflows/`. Secrets are stored as GitHub Secrets and never in the repo. Production deploys go through a `production` GitHub Environment that requires manual approval.

## Consequences
- No CI server to operate; cost is zero at current volume.
- We are tied to GitHub's runners and YAML format. Workflows only call plain scripts (`deploy.sh`, `npm`, `cargo`), so moving to another CI later is a rewrite of thin YAML, not of the logic.
- Private-repo minutes are limited (check the plan); caching and path filters keep usage low.
- Revisit if: monthly minutes are regularly exhausted, or we need builds on our own hardware (then use a self-hosted runner first, Jenkins only if that is not enough).
