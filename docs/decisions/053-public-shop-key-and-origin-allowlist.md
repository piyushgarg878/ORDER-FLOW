# 053. Per-shop public key, origin allow-list and hosted chat page
Status: Accepted · Date: 2026-12-26
## Context
Each shop needs its own widget or link. The key ends up in public page source, so it can identify a shop but must never authorise anything sensitive. Seller data must never cross shops.
## Options
1. Use the bot id (uuid) in the widget. Leaks an internal id used elsewhere.
2. A separate random public key `wk_...` per web channel, stored as `bot_channels.external_id` (unique per channel), rotatable.
3. A signed token embedded in the snippet. Needs a key service and still public.
## Decision
Option 2. The key resolves to exactly one bot. Everything the widget can reach is scoped by that bot: config, sessions, messages. Cross-origin use is allowed only for origins in the shop's `allowed_origins` setting; the default list is empty, which means the widget works only on the hosted chat page `GET /web/v1/{key}/chat` served by the backend itself (the shareable chat link). Origins must be exact `https://host[:port]` values, with `http://localhost` forms accepted only for local testing. A rotate endpoint replaces the key if it is abused. Requests with an unknown key, a paused bot or a wrong origin get the same 404 or 403 and never reveal another shop's data.
## Reason and trade-offs
The origin allow-list stops other sites embedding a shop's chat, but it is not authentication: non-browser clients can send any Origin or none. Abuse control therefore rests on rate limits and caps (055), not on the allow-list. Fail-closed default means a seller must add their site before embedding, a deliberate one-time step. The key is stored in `external_id`, so the existing link flow, uniqueness check and `bot_channels` shape are reused.
