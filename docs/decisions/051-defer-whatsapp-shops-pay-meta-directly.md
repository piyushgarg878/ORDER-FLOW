# 051. Defer WhatsApp for now; when built, shops pay Meta directly
Status: Accepted · Date: 2026-12-26 · Builds on [046](046-whatsapp-cloud-api-embedded-signup.md), [049](049-whatsapp-cost-and-24h-window.md), [050](050-whatsapp-rollout-and-meta-requirements.md)
## Context
Piyush's answers (2026-12-26): shops likely already use the WhatsApp Business app on their numbers; he has no Meta business portfolio or registered business entity, so Business Verification (a hard prerequisite for Tech Provider and App Review, see 050) cannot start yet; WhatsApp "seems too much for now"; shops should pay Meta directly.
## Options
1. Build WhatsApp now on the test number only. Delivers nothing a real shop can use, because onboarding real shops is blocked on verification.
2. Defer WhatsApp until a legal entity and Meta verification exist; keep the design and ADRs; put simpler channels first.
3. Go through a Business Solution Provider that already holds Tech Provider status. Skips our own verification but adds a vendor fee and a second dependency (ADR 046 option 2).
## Decision
Option 2. WhatsApp is deprioritised; the design in `docs/whatsapp-shop-connect.md` stays on the shelf and nothing is built. Simpler channels are examined first. Option 3 is the fallback if a shop-facing WhatsApp launch is wanted before our own verification completes.
Payment: shops pay Meta directly, by adding a card to their own Meta messaging account during onboarding (accepted). Reasons: no per-message cost or credit line on us, no billing code or invoicing, no tax or reseller obligations, shops keep their assets and can leave, and Meta requires a payment method on the account anyway. The only reason against is shop friction (a card in Meta's billing screen), which is small next to us fronting an open-ended usage bill.
## Reason and trade-offs
No effort is spent on a channel that cannot reach a real shop yet, and nothing already decided is lost. ADRs 046 to 050 stay Proposed and are revisited if WhatsApp returns; the coexistence requirement (ADR 046 update) is the main thing that design must handle.
