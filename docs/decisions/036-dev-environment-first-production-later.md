# 036. The EC2 box is the `dev` environment; `production` comes later
Status: Accepted · Date: 2026-12-25
## Context
There is one EC2 box and no paying users. Piyush wants merges to `dev` to reach that box automatically, and production releases to stay a human decision later.
## Options
1. One "production" environment with manual approval on every deploy. Safe, but slows every dev iteration.
2. Auto-deploy to a `dev` GitHub Environment now; add a `production` Environment (required reviewer, separate server) later.
3. Branch-per-environment (`dev` and `main` branches). More merging ceremony, and the repo's default branch is `dev` already.
## Decision
Option 2. Deployment logic lives once, in a reusable workflow (`deploy.yml`) that takes an `environment` and a commit SHA. `images.yml` calls it with `dev` after each image build, with no approval. Adding production later means: create a `production` Environment in GitHub with required reviewers and its own `EC2_*` secrets, and add it to the `environment` choices of the manual "Run workflow" trigger. No workflow rewrite. Secrets have the same names in every environment, so the same YAML works for both.
## Reason and trade-offs
Fast feedback now, an approval gate where it matters later. Cost: until production exists, "dev" is the only live site, so a bad merge is visible to anyone using it; health check and automatic rollback limit that (see 037). Production will deploy a chosen SHA that already ran on dev, not a fresh build.
