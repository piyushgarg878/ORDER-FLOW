# 082. How the QR reaches the customer, per channel
Status: Proposed · Date: 2026-12-27

## Context
A QR on the same phone that shows it cannot be scanned, and Telegram URL buttons are limited to a few schemes (to confirm in the spike), so a `upi://` button may not work.

## Decision
Send both: a QR image (rendered server-side from the gateway's UPI string) and an https pay link (gateway-hosted page) that opens the UPI app on mobile. Caption states exact amount, order number and expiry time. Telegram: `sendPhoto` plus URL button; web widget: image plus link. On `paid`, the original QR message is followed by the receipt; on expiry the customer is told and can ask to reopen (owner approves). Each order gets one open request at a time.

## Reason and trade-offs
Covers customers paying from the same phone and customers at a desktop. Cost is a QR rendering dependency in the backend and one extra message per order.
