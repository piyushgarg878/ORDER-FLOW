# 079. Payments table, integer paise, and partial/duplicate/late payments
Status: Proposed · Date: 2026-12-27

## Context
Real UPI payments arrive twice, short, late, or never. The order total must be unambiguous and every money event must be auditable.

## Decision
- Amounts are integer paise (`bigint`), never floats. Currency INR only for now.
- `payment_requests` (one per QR/link we issue): order_id, provider, provider_ref (gateway QR/link id, unique), amount_due, expires_at, status `open|paid|expired|closed`.
- `payments` (one per money event): order_id, request_id, provider_payment_id **unique per provider** (idempotency key), amount, status `captured|refunded|failed`, raw event JSON (retention as ADR 071), received_at.
- Order is `paid` when the sum of captured payments is at least the frozen total.
- Rules: **partial** → order stays `awaiting_payment`, customer is told the balance and gets a new QR for the remainder (old one closed). **Duplicate/overpay** → order is paid once, the extra is flagged `refund_due` and the owner is told. **Late** (after expiry) → still recorded; owner is told and chooses reopen or refund (never auto-deliver). **Expiry** default 30 min, owner-configurable; expiry job closes the QR at the gateway first, then marks cancelled. **Refunds** start manual (owner refunds in the gateway dashboard; webhook marks `refunded`), API refund later.

## Reason and trade-offs
Unique provider payment id makes webhook retries harmless. Extra rows and a periodic expiry job are the cost; the benefit is that no money event can be lost or double-applied.
