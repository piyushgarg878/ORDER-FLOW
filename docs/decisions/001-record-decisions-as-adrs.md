# 001. Record every decision as an ADR in the repo
Status: Accepted · Date: 2026-12-22
## Context
Piyush wants every decision noted. Chat history is not a durable record and is invisible to later sessions and collaborators.
## Options
1. Notes in chat or memory only.
2. One long decisions document.
3. One short file per decision in `docs/decisions/`.
## Decision
Option 3. Each file has context, options, decision, reason. Superseding is done by a new ADR, not by rewriting.
## Reason and trade-offs
Small files diff cleanly in PRs, can be reviewed one by one, and keep history. Cost: a little writing per decision, which is the point.
