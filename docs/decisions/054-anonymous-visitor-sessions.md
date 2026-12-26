# 054. Anonymous visitor identity: opaque session token, hashed, scoped to the shop
Status: Accepted · Date: 2026-12-26
## Context
Visitors do not sign in. The shop and n8n need a stable conversation id; the visitor needs to keep their conversation after a reload; nobody else may read it.
## Options
1. Client-generated id (uuid in localStorage). Anyone who learns or guesses an id can read that chat.
2. Server-issued random token (256 bit) returned once, kept in the browser's localStorage, sent as `Authorization: Bearer`. The server stores only its SHA-256, plus a session uuid used as the `conversation_id`.
3. Cookie-based session. Third-party cookie rules break embeds, and cookies need CSRF handling.
## Decision
Option 2. Table `web_sessions(id, bot_id, token_hash unique, created_at, last_seen_at)`. Every lookup requires both the token hash and the bot id of the shop key in the URL, so a token from shop A is useless on shop B. n8n sees the session uuid as `conversation_id` and `sender.id`, with no name, IP or user agent. IPs are used for rate limiting in memory only and are never stored. Sessions idle for 30 days are deleted with their messages by an hourly purge task (cheap, bounded, supports ADR 014). Losing localStorage starts a new conversation; that is accepted.
## Reason and trade-offs
No cookies, no CSRF surface (the token is not sent automatically), no personal data collected by default. A visitor who wants the shop to know who they are says so in the chat; the order bot collects name and phone as part of ordering. The trade-off is that identity is per browser, not per person.
