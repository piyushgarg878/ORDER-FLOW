# 008. Owner onboarding with invite codes and a user-id allowlist
Status: Proposed · Date: 2026-12-22
## Context
Only the shop owner (and chosen helpers) may change shop data. Anyone can message a public bot.
## Options
1. Open registration by username.
2. Operator creates a single-use invite code; owner opens `t.me/<setup bot>?start=<code>`, the code binds their Telegram user id to the shop as owner.
3. Phone number verification.
## Decision
Option 2. Codes are random, single use, expire in 48 hours, stored hashed. Membership roles: `owner`, `helper`. Owners add helpers by forwarding a new invite. Messages from non-members get a polite fixed reply and are logged.
## Reason and trade-offs
Simple, free, no personal data collected. Cost: the operator generates the first code by hand until a self-service signup exists (a later phase).
