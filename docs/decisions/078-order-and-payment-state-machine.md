# 078. Order state machine with payment
Status: Proposed · Date: 2026-12-27

## Context
Orders today are `pending_owner → confirmed | rejected` (migration 0003). We need payment, delivery, expiry and cancel without breaking shops that do not use payments (cash on delivery).

## Options
1. Add more values to the one `status` column and put payment details on the order.
2. Keep `status` for the order lifecycle and put payment facts in a separate `payments` table (ADR 079); the order derives `paid` from them.

## Decision
Option 2. Order `status` (compare-and-set transitions only, like ADR 062):

```
pending_owner --yes--> confirmed ------------------------> delivered   (shop without payments: unchanged)
pending_owner --no---> rejected
pending_owner --yes--> awaiting_payment --paid--> paid --delivered--> delivered   (shop with payments on)
awaiting_payment --expiry/owner cancel--> cancelled
paid --owner cancel--> cancelled (refund_due flag on the payment)
```
`confirmed` stays as the terminal "accepted, no payment tracked" state; payment-enabled shops move straight on to `awaiting_payment` in the same transaction as the owner's `yes`, and the total is frozen at that moment. Owner commands add `delivered N` and `cancel N`; Stage A adds `paid N`. A customer cannot move an order, only pay it.

## Reason and trade-offs
Separating money facts from order lifecycle lets one order have several payment attempts (duplicate, partial, late) without ambiguous order states, and keeps old orders valid. Cost: a migration (CHECK constraint widened, new table) and the dashboard Orders tab gains new status chips and counts.
