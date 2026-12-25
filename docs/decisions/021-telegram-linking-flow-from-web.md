# 021. Telegram linking flow started from the web app
Status: Proposed · Date: 2026-12-22 · Amends [008](008-owner-onboarding-invite-codes.md), builds on [017](017-managed-bots-for-seller-bot-creation.md)
## Context
Onboarding used to happen inside a Telegram setup bot with invite codes (ADR 008). Now the user already has a web account and starts from the dashboard. We still want ADR 017: the user taps once in Telegram and never touches a token.
## Options
1. Web asks the user to create a bot in BotFather and paste the token.
2. Web starts a managed-bot creation (ADR 017) tied to the account by a one-time code.
3. Telegram Login Widget as the only link.
## Decision
Option 2, with option 1 as fallback. Flow:
1. User creates a bot in the dashboard (type `order_flow`, name). Status `draft`.
2. User presses **Link Telegram**. Backend creates a `link_session` (random 128-bit code, hashed at rest, expires in 15 minutes, single use) and returns a deep link `https://t.me/<manager_bot>?start=<code>`.
3. User opens it in Telegram. The manager bot receives `/start <code>`, binds that Telegram user id to the account and bot, and replies with the managed-bot creation link (suggested name from the dashboard).
4. User taps confirm in Telegram. The manager bot receives a `managed_bot` update; the backend calls `getManagedBotToken`, encrypts the token (ADR 012), registers the webhook with a per-bot secret, and sets the bot `active`.
5. The dashboard polls `GET /bots/{id}` (SSE later, ADR 023) and shows progress: waiting, created, webhook set, live.
Fallback: the user pastes a BotFather token into a form; backend validates with `getMe`, then the same steps 4 onward. Failure modes: code expired (offer a new one), code reused (reject), user already linked to another account (reject with message), webhook registration fails (status `error` with retry button), token rotated (`replaceManagedBotToken`).
## Reason and trade-offs
No token in chat or browser; the one-time code prevents linking someone else's Telegram account. ADR 008's invite codes are replaced by account signup mode (invite-only at first, a flag on signup). Cost: depends on the Managed Bots feature, still to be proven in the phase 0 spike.
