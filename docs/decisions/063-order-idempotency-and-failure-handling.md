# 063. Order idempotency and failure handling
Status: Accepted · Date: 2026-12-26 · Builds on [028](028-dispatcher-inbox-hmac-n8n.md)
## Context
Delivery from the backend to n8n is at-least-once (ADR 028), so the same message can reach the workflow more than once, and a step in the middle can fail after a write.
## Decision
- `orders` has a unique key `(bot_id, event_id)` where `event_id` is the inbound event row id the backend sends. A retry returns the same order (`created: false`) and never makes a second one, including under a concurrent race (unique violation is re-read).
- Order numbers are per bot, allocated in the same transaction as the insert (`bots.order_seq`), so a failed insert burns no number.
- If the backend or an owner notification fails, the workflow throws, n8n answers 500 and the backend retries with backoff (up to 6 times). A retried event re-sends owner notifications: a duplicate message is possible, a lost one is not.
- A failure to tell the customer after the owner decided does not fail the event (retrying would find the order already decided and could not resend); the owner is told that the customer could not be reached.
- Decisions are compare-and-set, so retries and double taps are harmless.
- Backend errors surfaced to n8n carry only the route and status, never request or response bodies (customer text).
## Consequences
No stock reservation and no inventory yet: confirming an order does not change stock (next slice, with the seller-data module). Orders are not auto-expired; a pending order waits for the owner.
