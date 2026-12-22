# 030. Accounts are created by an operator command during the pilot
Status: Proposed · Date: 2026-12-22 · Implements the invite-only choice in [020](020-auth-backend-owned-sessions.md)
## Context
The frontend needs login now. Self-signup needs email verification, reset mail and abuse controls that are not built.
## Options
1. Build signup plus email now. 2. Seed accounts with a CLI command. 3. A hard-coded demo user.
## Decision
Option 2: `orderflow-backend create-account <email>` reads the password from stdin (never from arguments, history or the process list) and stores an argon2id hash. Login sets an HttpOnly, SameSite=Lax cookie holding a random session id; Postgres stores only its SHA-256. Failed logins are throttled in memory (5 per email per 15 minutes) and unknown emails still cost one argon2 verification. State-changing browser requests are checked against `ALLOWED_ORIGINS`.
## Reason and trade-offs
Safe enough for a handful of pilot sellers with no mail dependency. Cost: no self-service signup, no password reset, throttle resets on restart and is per instance. Email flows and Google sign-in remain future work under ADR 020.
