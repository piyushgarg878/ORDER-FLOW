# 077. Payment detection: per-shop gateway accounts, shipped in two stages
Status: Proposed · Date: 2026-12-27

## Context
After the owner confirms an order, the customer should get a QR for that exact amount, and when it is paid the customer gets a receipt and the owner is told to deliver. A plain UPI QR (`upi://pay?pa=…&am=…`) pays the shop but gives nobody a signal, so detection needs something that sees the money. Piyush has no legal entity (ADR 051 context), and shops should keep their own money.

## Options
1. **Plain UPI QR/link, owner confirms by hand** (`paid N` in the owner chat). Cost 0, no signup, no detection.
2. **Our own gateway account (platform collects, pays shops out).** Needs a legal entity, KYC for us, and makes us hold shop money, which pulls in RBI payment-aggregator rules. Rejected.
3. **Per-shop gateway account (Razorpay or Cashfree).** The shop signs up and pastes keys; we create a single-use dynamic QR per order and get a signed webhook on payment. Money settles straight to the shop.
4. **Parse bank SMS / soundbox / UPI app notifications.** Needs a phone app per shop, fragile and hard to secure. Rejected.

## Decision
Option 3 is the target, built behind a `PaymentProvider` interface (Rust trait: `create_collect`, `verify_webhook`, `fetch_status`, `refund`). Ship in two stages:
- **Stage A (no gateway needed):** shop adds its UPI ID; the bot sends a QR/link for the exact amount with the order number in the note; the customer taps "I paid"; the owner confirms with `paid N`. Same state machine, receipts and notifications, so Stage B only swaps how `paid` is reached.
- **Stage B:** provider adapters. Razorpay first (QR Codes API: `single_use`, fixed amount, `qr_code.credited` webhook), Cashfree second (dynamic QR / payment links). Choose the first from a spike with a real test account.

## Reason and trade-offs
Per-shop accounts mean we never hold funds (no PA licence question), need no entity from Piyush, and the shop pays the gateway directly (consistent with Meta in ADR 051). Cost to us is near zero; the shop pays the gateway fee (Cashfree lists 1.95% plus tax for standard domestic; UPI MDR rules changed in 2026 and small-merchant UPI may be exempt, so each shop should confirm its own rate). Setup burden moves to the shop: gateway KYC takes days, which is why Stage A exists so the flow is usable on day one. Cost of staging: the manual confirm path stays as a permanent fallback when a gateway is down.
