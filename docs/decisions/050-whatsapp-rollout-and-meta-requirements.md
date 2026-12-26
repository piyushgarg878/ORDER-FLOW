# 050. WhatsApp rollout: test number first, then Tech Provider verification and App Review
Status: Proposed · Date: 2026-12-26 · Builds on [036](036-dev-environment-first-production-later.md)
## Context
Embedded Signup for real shops requires our Meta app to be Live with advanced access to `whatsapp_business_management` and `whatsapp_business_messaging`, which needs Business Verification of our own business, Tech Provider onboarding and App Review (with a screencast of the flow). Review takes days to weeks and can be rejected.
## Decision
Three phases, each shippable on its own.
1. Dev: Meta app in development mode, free test number from the WhatsApp quickstart, up to 5 verified recipients, our own admin token pasted into dev config. Builds and tests the adapter (receive, reply, window logic, status webhooks) with no Meta approval.
2. Sandbox: claim a Partner Tools sandbox account (valid 90 days, one at a time) and run Embedded Signup end to end with app admins and testers' real numbers while the app is still in development mode.
3. Live: start Business Verification and App Review in parallel with phase 1 (they are the long pole), then switch the app to Live and open "Connect WhatsApp" to shops.
## Reason and trade-offs
Engineering is never blocked on Meta's queue, and nothing is built twice because the adapter is identical in all phases; only the way the token arrives changes. Until phase 3, WhatsApp is shown as "coming soon" for non-testers (bot type descriptor, ADR 019). Piyush needs a Meta business portfolio and a legal business identity for verification; that is his step, not ours.

## Update 2026-12-26
Checked against Meta's Tech Provider page: Business Verification of the business that owns the app comes first and gates App Review; App Review needs an app icon, privacy policy URL, app category, a video of a message sent from the app and received in WhatsApp, and a video of creating a template (a recording using the API setup cURL script and WhatsApp Manager is accepted instead). Piyush has no portfolio or registered entity yet, so phase 3 cannot start; steps are in `docs/whatsapp-shop-connect.md`. Phases 1 and 2 need no verification. Deferred by ADR 051.
