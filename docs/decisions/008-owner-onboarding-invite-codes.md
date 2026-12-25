# 008. Seller onboarding: self-service in the setup bot, invite codes as a gate
Status: Deferred, see [018](018-defer-auth-and-backups.md) (design kept as the target) · Date: 2026-12-22
## Context
The product is for any seller, not only shops we know: "a user creates a bot, we do the rest in the backend". Only that seller (and helpers they add) may change their data. Anyone can message a public bot.
## Options
1. Operator creates every account by hand.
2. Open self-service signup in the setup bot.
3. Self-service signup behind a switch: `signup_mode` = `invite_only` (single-use codes) or `open`. Telegram user id of the signer becomes the account `owner`.
## Decision
Option 3. Start in `invite_only` for the pilot (codes random, single use, expire in 48 hours, stored hashed), flip to `open` later with per-user rate limits and a cap on free accounts. Roles: `owner`, `helper`. Owners add helpers with an invite link. Messages from non-members of an account get a fixed reply and are logged.
## Reason and trade-offs
Self-service is the product goal, but an open door on day one risks abuse and runs into the free database limits (ADR 015). The switch gives control without a code change. Cost: the operator hands out the first codes by hand.
