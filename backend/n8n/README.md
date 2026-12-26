# n8n workflow: order intake

`order-intake-workflow.json` (id `orderflowInbound01`) answers the backend's signed webhook `POST /webhook/orderflow-inbound`:

```
Webhook (raw body) → Verify signature (HMAC + freshness) → Handle message (Code) → Respond {"reply":{"text"}}
```

The backend relays the reply to the customer through the channel adapter. Everything else (owner notification, customer notification after a decision) goes out through the backend's signed `POST /internal/send`, so n8n never sees a channel token or a database credential. Design and decisions: [docs/order-intake.md](../../docs/order-intake.md), ADR 059 to 063.

## Layout

| Path | What |
|---|---|
| `src/parse.js` | rule-based parser, the fallback when the ORDER-INTAKE-ENGINE cannot answer (pure) |
| `src/handler.js` | commands, replies, owner and customer flow (pure, takes an `api`) |
| `src/api.js` | signed calls to the backend |
| `build.mjs` | bundles the three files into the Code nodes of the workflow JSON |
| `order-intake-workflow.json` | **generated**, committed, imported to the server |
| `test/` | `npm test` (node:test, no dependencies) |
| `smoke.mjs` | manual full-chain check against a throwaway backend and database |

Change the sources, run `npm run build`, commit both. CI runs the tests and `npm run check` (fails if the JSON is stale).

## Server

Actions → Server ops → `n8n-import` imports and activates the workflow and retires the old echo workflow; `n8n-status` lists workflows and probes the path (ADR 044). Container settings from `n8n-env` (ADR 044) are enough: `ORDERFLOW_HMAC_SECRET`, `$env` access and `crypto`. Optional `ORDERFLOW_BACKEND_URL` (default `https://api.eightbytes.space`).

## Chat commands

Customer: `menu`, or an order such as `2 kg atta, 1 milk`. Owner (paired chat): `yes 12`, `no 12`, `order 2 atta` (test order). Anyone: `/owner CODE` to pair.

## Setup for a shop (API, until the dashboard has screens for it)

1. `POST /bots/{id}/products` `{name, aliases?, unit, priceMinor}` (paise); `PATCH /bots/{id}/products/{pid}` `{priceMinor?, active?}`; `GET /bots/{id}/products`.
2. `POST /bots/{id}/owner-code` returns a code valid for 15 minutes; send `/owner CODE` to the bot from the owner's chat.

## Smoke test

Start a backend against a throwaway database with `AUTH_MODE=open`, `N8N_WEBHOOK_URL=http://127.0.0.1:5679/hook`, then `BACKEND=http://127.0.0.1:8080 HMAC=<N8N_HMAC_SECRET> node smoke.mjs`. It runs the committed Code nodes with n8n-like globals, drives a web-chat customer and a paired owner, and prints one `ok` line per check.
