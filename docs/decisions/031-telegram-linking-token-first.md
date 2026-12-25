# 031. Telegram linking ships with the BotFather token path first
Status: Proposed · Date: 2026-12-22 · Amends the order of work in [021](021-telegram-linking-flow-from-web.md)
## Context
ADR 021 prefers one-tap linking through Managed Bots, which the phase 0 plan still has to prove. The fallback (paste a token) needs no unproven feature and is enough to run the whole message path.
## Options
1. Wait for the Managed Bots spike. 2. Ship the token path now; `POST /bots/{id}/telegram/link` answers 501 with a clear message until the spike is done.
## Decision
Option 2. `link_channel` is channel-neutral: `identify` (getMe), reject a Telegram bot already linked to another bot (409), `register_webhook` with a fresh 256-bit per-bot secret (`setWebhook` with `secret_token`, `allowed_updates: ["message"]`, drop pending updates), store the token encrypted (AES-256-GCM, key from env, ADR 012) and the secret as a SHA-256 hash, mark the bot `active`. A webhook registration failure sets the bot to `error` so the UI can offer a retry. The managed-bot flow later only changes how the token is obtained.
## Reason and trade-offs
The user must handle a token once (the frontend tells them to), but everything after is the final design. Known gaps: no unlink or token rotation endpoint yet, and the token is shown in the user's browser request body once over TLS.
