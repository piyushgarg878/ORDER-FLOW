# 062. The shop owner confirms from a chat paired with a one-time code
Status: Accepted · Date: 2026-12-26
## Context
Orders must be confirmed by the shop owner. The seller-data module (owner roles, invites) is not built, and the dashboard is being restyled in a separate thread, so there is no owner UI to build on.
## Options
1. Confirm in the dashboard only. Needs frontend work now and the owner must keep a tab open.
2. Treat the first person to message the bot as the owner. Unsafe: anyone can claim the shop.
3. Pair a chat with a single-use code created by the signed-in account (`POST /bots/{id}/owner-code`, 8 characters, 15 minutes, only its hash stored). The owner sends `/owner CODE` to their bot from the chat that should receive orders. Any channel can be paired.
## Decision
Option 3. Paired chats are rows in `bot_owners` and get a notification for each new order with `yes N` / `no N` instructions. Only a paired chat can decide, once: the update is compare-and-set on `status = pending_owner`, so a repeated or retried decision changes nothing. A paired chat can also place a test order with `order 2 atta`.
## Consequences
Works today on Telegram and web chat with no frontend change; the dashboard can later show the code and the order list using the same routes. Anyone who sees an unexpired code could pair, so codes are short-lived and single use. No owner removal route yet; deleting the row (or rotating by support) is manual. Several owners are allowed.
