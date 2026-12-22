# 020. Authentication: backend-owned sessions, email + password first
Status: Proposed · Date: 2026-12-22
## Context
Users log in to the web app. Bot tokens and business data sit behind it, so auth must be simple to reason about and revocable.
## Options
1. Managed provider (Clerk, Auth0). Fast, but another vendor, cost at scale, and the Rust backend must still verify tokens.
2. Auth.js in Next.js with JWTs. Tied to the frontend; Rust must trust its tokens.
3. Backend-owned: Axum issues an opaque session id in an HttpOnly, Secure, SameSite=Lax cookie, stored server-side in Postgres. Passwords hashed with argon2id.
## Decision
Option 3. Email + password with email verification and password reset first; **Sign in with Google** (OIDC) as the second method; Telegram Login as an optional later method. CSRF protection via SameSite plus an origin check on state-changing requests. Rate limits on login. Sessions: 30 days sliding, revocable, listed in settings.
## Reason and trade-offs
One source of truth, instant revocation, no JWT pitfalls, no vendor. Cost: we own password handling and email delivery (a transactional email service, free tier, is needed). The frontend never sees tokens, only the cookie.
