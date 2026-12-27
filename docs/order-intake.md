# Order intake: customer message to confirmed order

Status: slice 1 built · ADRs [059](decisions/059-order-data-lives-in-backend-n8n-uses-signed-api.md) to [063](decisions/063-order-idempotency-and-failure-handling.md) · Workflow: `backend/n8n/`

## Scope of this slice
A customer writes an order in free text on any channel (Telegram or web chat). The system turns it into a draft order priced from the shop's catalog, tells the shop owner, and the owner confirms or rejects from chat. The customer is told the outcome. Not in this slice: stock, payments, delivery, voice. Dashboard screens for catalog, owner pairing and the orders list were added afterwards ([ADR 076](decisions/076-dashboard-orders-catalog-pairing-screens.md)); confirming stays in the owner chat.

## Components and boundaries

```
Customer ─ channel adapter ─> backend inbox ─ dispatcher ─(HMAC)─> n8n workflow
                                                                      │ parse (JS, proposes only)
                              backend internal API <──(HMAC)──────────┤ context / create order / decide / claim / send
                              │ validates, prices, commits            │
                              └─ Postgres: products, orders, bot_owners, owner_codes
Owner chat <─ adapter <─ /internal/send <──────────────────────────────┘
```

| Component | Owns | Never does |
|---|---|---|
| Channel adapters | Channel formats and tokens | Order logic |
| n8n workflow | Reading the message, choosing the reply, sequencing calls | Hold DB credentials or tokens, set prices |
| Backend internal API | Catalog, prices, totals, order state, who may decide | Interpret free text |
| Postgres | Durable state, idempotency keys | |

## Data flow
1. Message arrives, stored in `inbound_events` (deduped), dispatched to n8n.
2. Workflow verifies the signature, asks `/internal/context` for role (owner or customer) and catalog.
3. Customer text is parsed into lines. Any problem (unknown, ambiguous, wrong unit) gives a question, no order.
4. `/internal/orders` validates ids against the catalog, prices in integer paise, allocates the per-bot number, inserts (idempotent on `event_id`).
5. Owners get a notification via `/internal/send`; the customer gets the draft as the synchronous reply.
6. Owner replies `yes N` or `no N`; `/internal/orders/decide` checks the chat is paired, flips `pending_owner` once, and the customer is notified on their own channel.

## Failure modes

| Failure | Effect | Handling |
|---|---|---|
| n8n or backend call fails mid-flow | Event unfinished | Workflow throws, backend retries up to 6 times; order insert is idempotent; owner notice may duplicate, never lost |
| Duplicate delivery | Same order twice | Unique `(bot_id, event_id)` |
| Customer text tries to set a price | None | Parser output has no prices; backend ignores everything but product id and quantity |
| Non-owner sends `yes 12` | None | Backend returns 403; in the workflow a customer's text is just an order attempt |
| Owner double taps or retried decision | None | Compare-and-set on status |
| Customer unreachable after decision | Customer not told | Owner is told so they can call; event is not retried |
| No owner paired yet | Nobody is notified | Customer told the shop will review; order is stored as `pending_owner` |
| Backend down | n8n errors | Dispatcher backoff; web chat shows delayed state |

## Cost and capacity
No model calls in this slice, so no per-message spend. Each customer message costs one to three small backend calls and one or two Postgres queries; the catalog is capped at 500 products per shop and 500 characters per message. The n8n container already runs; the workflow adds no service.

## Next slices
LLM parsing is now the separate [ORDER-INTAKE-ENGINE](order-intake-engine.md); next: speech input, an evaluation set; stock check and reservation (needs the seller-data module); owner reminder when an order waits too long.
