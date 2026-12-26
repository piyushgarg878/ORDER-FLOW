# 043. Temporary open sign-in on the dev site (accepted risk, with an expiry)
Status: Accepted (temporary) · Date: 2026-12-26
## Context
Real authentication (signup, invites, password reset) is deferred until core functionality exists (ADR 032). Piyush wants to use the dev site now with any email and password, instead of creating accounts by hand.
## Options
1. Keep password login and create an account by hand (CLI). Safest, but he asked not to.
2. Remove the login guard in the frontend. Frontend-only changes protect nothing: the API would still reject every request, or stay open to anyone.
3. A backend switch, `AUTH_MODE=open`, off by default and set only through the dev configuration. Login accepts any credentials and starts a normal session for one shared dev account.
## Decision
Option 3. With `AUTH_MODE=open` the backend skips the password check and signs the caller in as one shared account (`dev@orderflow.local`, created on first use with a random unusable password). The session, cookie and every API check behave exactly as before, so turning it off needs no other change. The backend logs a warning at startup and on each open login, `GET /auth/mode` reports it, and the login page shows a banner. The flag is only written by the "Configure server env" workflow when you choose `auth_mode: open`; its default is `password`, and production environments must never be run with `open`.
## Risk accepted, and when it ends
The dev site is on the public internet, so anyone who finds the address can sign in and use or change what is there. Everything in it is shared and must be test data only: no real sellers, customers, bot tokens or orders. **Expiry:** remove this mode (delete the flag, route and banner, or at least run Configure server env with `auth_mode: password`) before any real seller data or any production environment. Rate limiting is not applied in open mode.
## Consequences
All users share one account and see each other's bots. Reverting is one workflow run. The code is small and isolated (`open_login` in `auth_routes.rs`) so it can be deleted in one commit.
