# 032. Defer auth and database backups until core functionality works
Status: Accepted (2026-12-25, Piyush) · Date: 2026-12-25
## Context
Piyush wants the core functionality built first. Two items in the design were about hardening: authentication and signup control (ADRs 008, 020, 030) and the daily database dump (ADR 015, build plan phase 0).
## Options
1. Build both now, as planned.
2. Defer both until core functionality is built, and record the risk.
## Decision
Option 2.
- **Auth**: the designs in ADR 020 (backend sessions, email + password), 030 (operator-created accounts) and 008 stay as the target, but their implementation waits until the core functionality is built. Until then no login or signup gating beyond what Telegram gives (the user's Telegram id), the data model keeps `account`/`member`/`invite` shapes so auth can be added without migrating core data, and the setup bot is not announced publicly.
- **Backups**: no daily `pg_dump` yet. Neon's free instant restore (up to about 6 hours) is the only safety net.
## Reason and trade-offs
Faster path to a working bot. Risk: data loss beyond the restore window, and open signup if the setup bot link spreads. Mitigations: use test data only until backups exist, keep the bot unlisted, and revisit before the first real seller (the pilot in phase 5 is blocked until both are done).
## Revisit when
Core collect-and-query flow works (end of phase 3), and in any case before any real seller data is stored.
