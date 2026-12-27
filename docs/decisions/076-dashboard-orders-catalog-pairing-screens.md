# 076: Dashboard screens for orders, catalog and owner pairing; read-only orders API

## Context
The order flow worked end to end on the backend, but a shop owner could only set up the catalog and the owner pairing code through API calls, and could not see orders at all. The product promise (create a shop, connect Telegram, customer orders, order shows in the shop's list) was not complete.

## Options
1. One global Orders page across shops (the sidebar already shows a "Soon" Orders item).
2. Per-shop tabs on the existing bot page: Orders and Catalog, with owner pairing on the Orders tab.
3. Let the dashboard also confirm or reject orders.

## Choice
Option 2. New tabs `Orders` and `Catalog` on the bot page. Backend adds two session-auth, account-scoped, read-only routes: `GET /bots/{id}/orders` (newest first, optional `status`, `limit` up to 100, cursor `before` = order number, plus per-status counts) and `GET /bots/{id}/owners` (channel, name, date; chat ids are not exposed). Catalog and pairing reuse the existing `POST/PATCH /bots/{id}/products` and `POST /bots/{id}/owner-code`. The orders list refreshes every 15 s while the tab is visible. Confirm and reject stay in the owner chat (ADR 062).

## Reason
A shop is the unit of setup and of order ownership, so tabs on the shop match the data and the existing 404-for-other-accounts rule. Paging on the unique, monotonic order number never skips or repeats rows when new orders arrive. Keeping decisions in chat avoids a second write path that would need its own idempotency and notification rules; it can be added later on the same compare-and-set. Option 1 waits until there are several shops per account to justify it.

## Failure modes and cost
Another account's shop is a 404. A slow or failed load shows the existing error state with retry; background refresh failures are silent and keep the last list. Each refresh is two indexed queries on `orders(bot_id, created_at)`/`number`; 15 s polling per open tab is negligible at this scale. Prices are shown from the order's own snapshot, so later catalog edits never change past orders.
