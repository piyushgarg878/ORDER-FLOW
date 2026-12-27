# Payments: QR, detection, receipt (design, not built)

Decisions: ADR 077-083 (all Proposed until Piyush approves).

## Flow
1. Customer orders; owner replies `yes N` (ADR 062). Total is frozen and the order becomes `awaiting_payment` (shops with payments off keep `confirmed`).
2. Backend asks the shop's gateway for a single-use QR/link for the exact amount, stores a `payment_request`, and the bot sends QR image + https pay link + expiry to the customer.
3. Customer pays. Gateway calls our signed webhook; a reconciliation poll backs it up.
4. Backend verifies, records a `payment`, sets the order `paid`, writes an immutable receipt, sends it to the customer, and tells the owner "Order N paid, deliver".
5. Owner replies `delivered N`; customer is told.

## Components and boundaries
- Backend (Rust): `payments` module with `PaymentProvider` trait and adapters (Razorpay, Cashfree, plus the Stage A manual provider), webhook route, expiry/reconcile task, receipt writer. It owns all money state.
- n8n: only relays messages and owner commands (`paid N`, `delivered N`, `cancel N`); no keys, no money logic (same rule as intake).
- Channels: send QR image and link per ADR 082.
- Dashboard: new status chips; shop settings page for gateway keys (ADR 083), write-only.

## Failure modes
| Case | Behaviour |
|---|---|
| Webhook lost | Reconcile poll completes it |
| Webhook forged/replayed | Signature + our own request match + unique payment id |
| Partial payment | Stay awaiting, new QR for balance |
| Duplicate/over payment | Paid once, extra flagged refund_due, owner told |
| Late payment (after expiry) | Recorded, owner decides reopen or refund |
| Gateway down | Owner falls back to `paid N` |
| Customer says paid but not | Order stays awaiting until verified |
| Refund | Manual in gateway first; webhook records it |

## Cost
Ours: near zero (a few API calls and rows per order). Shop: its own gateway fee; confirm current rate and UPI MDR treatment per shop.

## Open questions for Piyush
1. Approve staging (manual `paid N` first, gateway second)?
2. Razorpay or Cashfree first (decide after a test-account spike)?
3. Default expiry 30 minutes ok?
