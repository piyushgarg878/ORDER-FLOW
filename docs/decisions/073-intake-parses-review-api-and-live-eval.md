# 073. A review API for parses and a live evaluation task
Status: Accepted · Date: 2026-12-26
## Context
After the key was added we need to see how the model really reads customer messages, and later the shop owner and Piyush need to review quality and cost. The build session cannot reach the dev host, and reading the database directly would need its connection secret.
## Decision
- `GET /bots/{id}/intake-parses?limit=` (session auth, account-scoped, another account's bot is a 404) returns recent parses: raw text, status and reason, validated items, resolved lines, problems, confidence, provider, model, latency and tokens. This is also what a dashboard view will use.
- Server ops task `intake-eval` runs `deploy/intake-eval.py` on the box: a throwaway shop with a 13-item catalog, 17 fixed messages (English, Hindi, Hinglish, wrong unit, ambiguous, unknown item, not an order, four injection attempts) sent through web chat, then reads the parses through the API above and prints outcomes, latency and token use plus a cost estimate. Test data only, uses the temporary open sign-in (ADR 043), prints no secrets.
## Consequences
Quality and cost can be re-checked after any model, prompt or provider change by one workflow run. Each run leaves one more test shop. The message set is small and fixed; it is a smoke test of behaviour, not a benchmark.
