# 017. Create seller bots with Telegram Managed Bots; BotFather as fallback
Status: Proposed · Date: 2026-12-22 · Amends [006](006-bot-per-seller-with-shared-router.md)
## Context
Piyush wants the user to create a bot and have us handle everything else. Since Bot API 9.6 (April 2026), Telegram supports Managed Bots: a manager bot sends the user a link, the user taps confirm on a pre-filled creation screen, the manager bot receives a `managed_bot` update and fetches the new bot's token with `getManagedBotToken`; `replaceManagedBotToken` rotates it. Reported constraints (from secondary sources; confirm in Telegram's docs at build time): Bot Management Mode is switched on once for the manager bot in BotFather's mini app, and the request button works in private chats only.
## Options
1. Seller creates the bot in BotFather and pastes the token.
2. Managed Bots from our setup bot: one tap to create, token goes straight to the backend.
3. We create bots through a user account (MTProto automation). Against Telegram's terms in spirit and fragile.
## Decision
Option 2 as the main path, Option 1 as the fallback if the feature is unavailable or a seller already has a bot. Option 3 is rejected. The setup bot becomes the **manager bot**.
## Reason and trade-offs
Matches "user creates a bot, the rest is ours": no token copy-paste and no token in chat. Cost: a dependency on a recent Telegram feature (phase 0 spike must prove the full flow, including webhook registration for a child bot and name changes) and the child bot's owner on Telegram's side remains the seller.
