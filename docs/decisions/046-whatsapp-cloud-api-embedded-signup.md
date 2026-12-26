# 046. WhatsApp via the official Cloud API, one platform app, Embedded Signup per shop
Status: Proposed · Date: 2026-12-26 · Builds on [027](027-channel-adapter-pattern.md), [019](019-multi-bot-model-and-account-tenant.md)
## Context
Each shop has its own WhatsApp number and must connect it itself, like it creates its own Telegram bot. Telegram gives each shop a bot token. WhatsApp has no token the shop can paste: numbers belong to Meta business assets.
## Options
1. Unofficial libraries that drive WhatsApp Web (QR scan). No Meta approval, but breaks on protocol changes and risks number bans. Not acceptable for a shop's real number.
2. A Business Solution Provider (Twilio, 360dialog...). Less Meta paperwork, but a per-message or monthly fee on top of Meta's, and a second vendor in the data path.
3. Meta's WhatsApp Business Platform (Cloud API) directly: one Meta app owned by us (as Tech Provider), and each shop connects its number through Embedded Signup.
## Decision
Option 3. We own one Meta app. A shop clicks "Connect WhatsApp" in the dashboard, completes Embedded Signup (Meta login, business portfolio, number verification), and our backend receives `waba_id`, `phone_number_id` and a code it exchanges server-side for a shop-scoped business token. The shop owns its WhatsApp assets and pays Meta directly (card on its own Messaging account), so we never resell messages or hold a credit line.
## Reason and trade-offs
Official, no extra vendor fee, shops keep ownership and can leave. Cost: we must pass Business Verification and App Review before real shops can onboard (until then only app admins/testers can), and a shop that already uses the WhatsApp Business app on that number needs the coexistence variant of Embedded Signup. Meta's docs mark the account model (WABA) as evolving, so IDs are stored as opaque strings and the Meta calls live in one module. Onboarding is capped at 10 new accounts per rolling 7 days until verification and review are done (then 200); fine for us.

## Update 2026-12-26
Shops likely already use the WhatsApp Business app, so the **coexistence** variant of Embedded Signup is the default path, not an edge case. Checked on Meta's docs: the shop keeps using the Business app on its phone alongside our bot, history syncs, the shop confirms with a code in the app (app version 2.24.17 or newer), throughput for such numbers is fixed at 20 messages per second, messages sent from the phone app stay free, and only Cloud API sends are priced. If a customer wrote just before onboarding, no window exists, so the first reply must wait for the customer's next message or use a template. Becoming a Tech Provider needs verified business status first, see ADR 050 and 051. WhatsApp is deferred by ADR 051.
