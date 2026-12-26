# 070. Failure modes, fallback and cost limits
Status: Accepted · Date: 2026-12-26
## Context
The model is an outside service with latency, outages and a price per call.
## Decision
| Failure | Handling |
|---|---|
| No key or provider set | status `fallback`, reason `disabled`; workflow uses the rule-based parser |
| Timeout (8 s default) or network or 5xx or 429 | `timeout` or `provider_error`; fallback to rules; no retry in the same request |
| Repeated provider errors | circuit breaker: 5 consecutive failures open it for 60 s (`provider_down`), then one probe call; no model calls while open |
| Bad JSON, schema break, absurd values | `bad_output`; fallback to rules |
| Items the catalog cannot resolve | status `unclear`; customer is asked, no order |
| Per-shop spend | `INTAKE_DAILY_LIMIT` model calls per shop per 24 h (default 300); beyond it `limit` and rules only |
| Redelivered event | result stored under `(bot_id, event_id)` and returned as is; the model is never called twice for one event, including after a failure |
| Engine route itself down | workflow catches it and uses the rules |
If the rules also fail the customer gets the usual "please rephrase" question. Cost: a call sends the catalog (at most 200 items, ranked by word overlap for bigger shops) plus at most 500 characters, and asks for a few dozen tokens back; tokens in and out are stored per call. Worst case per shop is the daily cap times the per-call cost of the chosen cheap model, so spend is bounded without a global switch; removing the key turns the model off.
## Consequences
Ordering never depends on the model being up. The breaker is per process (one backend instance). A shared budget across shops and a monthly cap are not built; the stored token counts allow adding them.
