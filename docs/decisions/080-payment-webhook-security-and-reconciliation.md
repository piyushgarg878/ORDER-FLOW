# 080. Payment webhook security and reconciliation
Status: Proposed · Date: 2026-12-27

## Context
The webhook is the only thing that flips an order to paid, so a forged call is free goods. Webhooks are also at-least-once and can be lost.

## Decision
- One endpoint per shop and provider, `POST /webhooks/payments/{provider}/{shop_token}`, token unguessable (random 32 bytes) and tied to the shop's stored webhook secret.
- Verify the provider HMAC over the **raw body** (Razorpay: `X-Razorpay-Signature`, HMAC-SHA256 with the shop's webhook secret) with constant-time compare before parsing. Bad signature → 401, logged without the body.
- Never trust the payload's amount or order: match `provider_ref` to a `payment_requests` row we created, compare amount to `amount_due`, and for high-value orders re-fetch the payment from the gateway API (`fetch_status`) before marking paid.
- Idempotent by unique provider payment id (ADR 079); respond 200 fast, do work in the same transaction, retries are no-ops.
- Reject events older than a tolerance when the provider supplies a timestamp.
- **Reconciliation job** every few minutes for `awaiting_payment` requests: ask the gateway for status, so a missed webhook still completes. Also runs before expiry closes a request.
- Rate limit per token; failures are metrics, not user-visible.

## Reason and trade-offs
Signature plus our own record of what we asked for stops forgery and replay; polling covers lost webhooks. Cost is one gateway API call per open request per poll, negligible at shop scale.
