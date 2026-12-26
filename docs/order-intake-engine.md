# ORDER-INTAKE-ENGINE: reading customer input

Status: phase 1 built · ADRs [065](decisions/065-order-intake-engine-module-name-and-boundary.md) to [071](decisions/071-parse-storage-metadata-and-retention.md) · Code: `backend/src/order_intake_engine/` · Builds on [order-intake.md](order-intake.md)

## What it does
Takes raw customer input (text now, speech later), has a cheaper LLM turn it into **items only** as strict JSON, then code resolves the items against the shop's catalog, adds metadata and stores the result. It does not price, total or create orders: the workflow creates the order from the engine's validated lines and the catalog sets the prices (ADR 063).

## Components and data flow
```
n8n workflow ──(HMAC) POST /internal/intake/parse {bot_id, event_id, channel, conversation, input:{type,text}}──> engine
  engine: 1 validate input     2 stored result for event_id? return it (no second model call)
          3 load catalog       4 off / over daily cap / breaker open?  ──> status fallback
          5 prompt + schema ──> LLM provider (Anthropic or OpenAI-compatible)
          6 strict validation, product keys -> ids, unit conversion, quantity limits
          7 store intake_parses row (metadata) ──> {parse_id, status ok|unclear|fallback, lines, problems, confidence}
n8n: ok -> create order with lines + intake_parse_id | unclear -> ask customer | fallback -> rule-based parser
```
| Part | Responsibility | Never does |
|---|---|---|
| Provider clients (`provider.rs`) | One HTTP call, constrained JSON back, timeout | Interpret the content |
| Validation (`validate.rs`, `units.rs`) | Strict parse, catalog mapping, unit conversion, limits | Trust the model |
| Service (`mod.rs`) | Idempotency, caps, breaker, storage, retention | Prices, orders |
| n8n | Channel conversation, fallback choice | Hold the API key |

## Output contract
`status`: `ok` (all items resolved), `unclear` (some did not; `problems` say which), `fallback` (the engine could not help; `reason` says why). `lines`: `{product_id, qty_milli}`. `problems`: `{text, reason: unknown|unit|quantity, options?}`. `confidence`: share of items resolved to catalog products.

## Failure modes
See ADR 070: model off, timeout or provider error, circuit breaker, bad output, unclear items, per-shop daily cap, redelivered events, engine route down. In every case ordering still works through the rule-based parser or a question to the customer.

## Security
Customer text is data in the prompt, the model has no tools and no authority, output is schema-constrained and re-validated, product keys are mapped only within the catalog slice sent, the key is only in GitHub secrets and `backend.env` (ADR 066, 068).

## Cost
Per message: one model call with at most 200 catalog lines plus 500 characters in, a few dozen tokens out. Tokens are stored per call. Spend per shop is capped by `INTAKE_DAILY_LIMIT` (default 300 calls a day); the actual price depends on the chosen cheap model. Messages that do not need the model (menu, owner commands, voice, empty catalog) never reach it.

## Operating it
1. Add the GitHub environment secret `INTAKE_API_KEY` (Settings, Environments, dev, Secrets).
2. Run Actions, Configure server env, choosing `intake_provider` (`openrouter` for Piyush's setup, ADR 072) and `intake_model` (for example `google/gemini-2.5-flash-lite`). The backend restarts with the new settings.
3. Check with Server ops `order-smoke`; the parse rows show `llm_called`, model and tokens.
To turn it off, run the workflow after deleting the secret and clearing the provider (rules take over), or ask for a provider reset.

## Not in phase 1
Speech-to-text, a calibrated confidence score, shared or monthly budgets, per-shop prompt tuning, an evaluation set and dashboard view of parses.
