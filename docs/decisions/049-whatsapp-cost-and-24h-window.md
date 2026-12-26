# 049. WhatsApp cost model: reply inside the 24h window, templates only for deliberate notices
Status: Proposed · Date: 2026-12-26 · Builds on [013](013-owner-output-chat-and-csv-first.md)
## Context
Checked against Meta's pricing page (updated 2026-12-15). Since 2026-10-01 Meta charges per delivered message. Free replies no longer exist as a blanket rule. Facts: a customer message opens a 24h window in which the shop may send free-form (service) messages; each number gets 1,000 free service messages per calendar month, then the utility rate of the customer's country (a third-party summary lists India about $0.0014, US $0.0034, UK $0.022; confirm on Meta's rate card). Template messages (marketing, utility, authentication) can be sent any time and are charged per message. Messages within a free entry point window (click-to-WhatsApp ads) are free. Cloud API has no monthly fee. A payment method on the shop's Messaging account is required or Meta stops delivering. Meta Business Agent (Meta's own AI) is token-priced; we do not use it.
## Options
1. Treat WhatsApp like Telegram: send anything any time. Fails outside the window and surprises the shop with charges.
2. Window-aware sending: backend tracks `last_inbound_at` per conversation; inside 24h send free-form, outside send only an approved template or refuse and tell the caller.
## Decision
Option 2. `send_reply` for WhatsApp checks the window. Outside it, the reply is dropped with a typed error (`WindowClosed`) that core records, unless the caller names a template. v1 sends only replies (customer writes first), so expected cost per shop is zero up to 1,000 replies a month, then roughly 0.1 to 0.3 US cents each in India. Templates (for example "your order is confirmed") are a later, opt-in feature, each approved by Meta first.
## Reason and trade-offs
Cost is bounded and visible: we record `pricing.category` and `billable` from status webhooks per message and show the shop its usage. Risk: Meta changes prices quarterly and has changed them in each of the last four quarters, so rates are never hard-coded; only the free-tier and window behaviour are encoded, and ADR 049 is re-read when Meta's pricing page changes. Our own cost is only the EC2 box we already run.

## Update 2026-12-26
Who pays: shops pay Meta directly, accepted by Piyush (ADR 051). With coexistence, messages the shop types in its phone app stay free; only our Cloud API sends are priced.
