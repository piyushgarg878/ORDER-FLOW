# ORDER-FLOW: Product Plan

Status: draft v0.1 (2026-12-21) · Owner: Piyush · Companion docs: [architecture.md](architecture.md), [cost-and-risks.md](cost-and-risks.md)

## 1. One-line pitch

ORDER-FLOW is an AI order assistant for small shops. Customers send a text or voice message to the shop's Telegram bot in English, Hindi or Hinglish. The bot understands the order, checks live stock, confirms with the customer, records the order and replies in the customer's language. Anything unclear or unhappy goes to the shop owner with a short summary. It runs on n8n with small, cheap models, so one shop can run it for a few dollars a month.

## 2. Problem

Small shops (kirana and grocery stores, pharmacies, bakeries, tiffin and sweet shops, hardware and stationery stores) already take orders informally on chat apps and phone calls. The owner or a helper reads each message, checks the shelf or a notebook, replies, and writes the order down. This causes:

- Slow replies, especially in busy hours, and lost orders when nobody answers.
- Mistakes: misheard quantities, items promised that are out of stock, orders forgotten.
- No record: the owner can't see what sold, what was asked for but unavailable, or who the repeat customers are.
- Existing tools (full e-commerce, WhatsApp Business APIs, POS suites) are too costly, too heavy or not multilingual for a one- or two-person shop.

## 3. Goals and non-goals

### Goals
1. A customer can place a correct order by chat or voice in under 2 minutes with no app install beyond Telegram.
2. Zero oversold items: stock is checked live and reserved before an order is confirmed.
3. The owner only touches the exceptions (complaints, unclear requests, out-of-stock decisions), not every order.
4. Total running cost for a typical shop under roughly US$10/month (see [cost-and-risks.md](cost-and-risks.md)).
5. Setup by a non-technical owner or a helper in under a day, using a catalog file or sheet they already have.

### Non-goals (for now)
- Online payments, delivery routing, or full accounting. Orders end in a "confirmed" record the owner fulfils.
- Replacing a POS. The inventory source is simple and the shop remains the source of truth.
- Open-ended chatbot conversation. The bot is task-focused and declines off-topic requests politely.
- WhatsApp in MVP (Telegram first, because the bot API is free and open). Added later behind the same core.

## 4. Target users

| Persona | Who | What they need |
|---|---|---|
| **Shop owner (buyer and admin)** | Owner of a kirana, medical store, bakery or similar. Phone-first, limited tech comfort, often Hindi or Hinglish speaking. | Fewer interruptions, no lost orders, one place to see the day's orders, low cost, easy stock updates. |
| **Regular customer (end user)** | Neighbourhood households, often repeat buyers. Types or sends a voice note in a mix of languages. | Order in their own words, fast reply, confirmation of what, how much and when. |
| **Shop helper (secondary)** | Staff who pack and deliver. | A clear order list with items and quantities, and what to substitute if stock is short. |

Initial beachhead: single-location grocery/kirana shops that already take orders over chat or phone and have a few hundred SKUs.

## 5. User stories

### Customer
- C1. As a customer, I can type "2 kg aata aur 1 litre doodh chahiye" and get a confirmation listing the items, quantities and total.
- C2. As a customer, I can send a voice note and get the same result.
- C3. As a customer, I get replies in the language I wrote in (English, Hindi in Devanagari or Roman script, Hinglish).
- C4. As a customer, I am told right away when an item is out of stock or short, and offered an alternative or a smaller quantity.
- C5. As a customer, I can confirm, edit or cancel with one tap before the order is final.
- C6. As a customer, I can repeat my last order ("same as last time").
- C7. As a customer, I can ask "is X available?" or "price of Y?" without ordering.
- C8. As a customer, I can raise a complaint or ask for a human and be told the owner has been informed.

### Owner
- O1. As an owner, I get a Telegram message for each confirmed order, with customer, items, total and notes.
- O2. As an owner, I get a short summary (not a raw chat) for complaints, unclear requests and low-confidence orders, with a one-tap way to reply as myself.
- O3. As an owner, I can update stock and prices from a Google Sheet or by a simple command, without touching n8n.
- O4. As an owner, I can see a daily summary: orders, revenue, top items, items requested but out of stock.
- O5. As an owner, I can pause the bot (shop closed, "manual mode") and customers get a polite notice.
- O6. As an owner, I can mark an order as packed, delivered or cancelled and the customer is notified.

### Operator (whoever deploys it)
- P1. As an operator, I can configure shop name, languages, working hours, catalog source and owner chat in one config.
- P2. As an operator, I can see failures (STT errors, model errors, MCP timeouts) in a log and get alerted.

## 6. Scope

### MVP (Phase 1 to 2): "Order in, stock checked, owner informed"
- Telegram bot, text and voice notes.
- Languages: English, Hindi, Hinglish in and out.
- Extraction to structured order JSON (items, quantity, unit, notes, fulfilment type, language).
- Catalog matching against product names plus aliases (including Hindi and Hinglish names).
- MCP inventory server with tools: search products, check stock, reserve stock, release reservation, commit order.
- Confirmation step with inline buttons (Confirm, Edit, Cancel). Nothing is committed without customer confirmation.
- Order record stored (SQLite or Postgres, mirrored to a Google Sheet for the owner).
- Owner notification for each order, and escalation for complaints, unclear requests, repeated failures.
- Basic guardrails: off-topic refusal, max order size, rate limiting, no price or stock invention.
- Pickup or "owner will confirm delivery" only. Payment is cash or UPI outside the bot.

### Later
- Phase 3: repeat orders and favourites, substitutions, owner commands (stock update, pause, mark packed), daily summary, owner dashboard sheet, order status notifications.
- Phase 4: customer memory (address, usual items), delivery slots, low-stock alerts, a restock suggestion list, unit conversion refinement (kg/g/piece/packet).
- Phase 5: WhatsApp channel, UPI payment links, multi-shop (one deployment, many shops), multiple inventory backends (POS, Shopify, Tally export), analytics.

### Explicitly deferred
Payments, delivery tracking, loyalty, promotions engine, image-based ordering (photo of a handwritten list; a strong later feature).

## 7. Product principles
1. **Deterministic core, LLM at the edges.** The LLM extracts and phrases. Code and the MCP server decide stock, price and totals. The bot never states a price or availability the inventory did not return.
2. **Confirm before commit.** Every order is read back and tapped before it is recorded.
3. **Escalate early.** When unsure, hand to the owner with a summary rather than guess.
4. **Cheap by default.** Small models, short prompts, caching, and a larger model only as a rare fallback.
5. **Owner-friendly.** Everything the owner needs is in Telegram and a Google Sheet.

## 8. Architecture overview

Full detail in [architecture.md](architecture.md). Summary:

```
Customer (Telegram, text/voice)
   -> n8n Telegram Trigger
   -> Normalize (voice -> STT -> text, language detect)
   -> LLM extraction (small model, JSON schema) -> structured order draft
   -> Agent step (small model + MCP client) -> inventory MCP server: search / check / reserve
   -> Confirmation message in customer's language (inline buttons)
   -> On Confirm: commit order -> record -> notify owner
   -> On complaint / unclear / low confidence: escalate to owner with summary
```

## 9. Milestones

| Phase | Outcome | Rough effort (1 builder, part-time) | Exit criteria |
|---|---|---|---|
| 0. Discovery | Pick 1 pilot shop, collect 2 weeks of real messages, catalog with aliases, define escalation rules | 1 week | 100+ real messages labelled; catalog loaded |
| 1. Skeleton | n8n flow: Telegram in/out, text only, extraction to JSON, canned replies | 1 week | 90% of labelled English/Hinglish test messages extract correctly |
| 2. Inventory + confirm (MVP) | MCP inventory server, reservation, confirm buttons, order record, owner notify, voice notes, escalation | 2 to 3 weeks | End-to-end order with live stock; no oversells in test; all escalation cases route |
| 3. Pilot | One live shop, owner commands, daily summary, monitoring | 3 to 4 weeks | See success metrics below, for 3 consecutive weeks |
| 4. Harden and extend | Repeat orders, substitutions, memory, cost tuning | 3 to 4 weeks | Cost per order under target; owner satisfaction check |
| 5. Scale | Multi-shop, WhatsApp, payments | later | Decide based on pilot data |

## 10. Success metrics

Pilot targets (to be calibrated in Phase 0):

| Area | Metric | Target |
|---|---|---|
| Accuracy | Orders confirmed by customer without edits | at least 80% |
| Accuracy | Item-level extraction accuracy on labelled set | at least 95% (text), 90% (voice) |
| Integrity | Oversold items / wrong-stock confirmations | 0 |
| Automation | Orders completed with no owner touch | at least 70% |
| Speed | Median time from message to confirmation prompt | under 10 s text, under 20 s voice |
| Experience | Customers who abandon mid-order | under 15% |
| Escalation quality | Escalations the owner rates "needed and clear" | at least 85% |
| Cost | Total cost per confirmed order (models + STT) | under US$0.01; monthly shop total under about US$10 |
| Adoption | Share of the shop's chat orders going via the bot after 4 weeks | at least 50% |
| Reliability | Messages answered within 60 s | at least 99% |

## 11. Cost estimate approach

Method, not a quote. Details and a worksheet are in [cost-and-risks.md](cost-and-risks.md).
1. Measure tokens per order stage (extraction, agent/tool loop, reply) on real pilot messages.
2. Multiply by current per-token prices of the chosen small models, plus STT per audio minute.
3. Add fixed costs: n8n hosting (self-hosted small VPS or a low plan), database, domain if any.
4. Model three loads (20, 100, 300 orders/day) and set a per-order budget alert.
5. Re-run monthly; prices change.

## 12. Key risks (top 6, full list in cost-and-risks.md)
1. Hinglish and voice accuracy with small models. Mitigation: alias catalog, few-shot examples, confirmation step, escalation on low confidence, fallback model.
2. Wrong stock data. Mitigation: simple stock-update flow for owner, reservations with expiry, "owner will confirm" wording for low-stock items.
3. Prompt injection or abuse through chat. Mitigation: LLM has no write access except through narrow MCP tools; server validates all inputs.
4. Owner trust and adoption. Mitigation: owner sees every order at first, easy pause switch.
5. Privacy of customer data (names, phones, addresses). Mitigation: store minimum, document retention, no data in prompts beyond need.
6. Telegram reach: some customers prefer WhatsApp. Mitigation: validate with the pilot shop; WhatsApp is Phase 5.

## 13. Open questions

Product
1. Which shop type is the first pilot, and do they already have a digital catalog or stock sheet?
2. Is the product for one shop you run or support, or a multi-shop service you plan to sell? This changes tenancy, onboarding and pricing.
3. Will customers really use Telegram? Is WhatsApp required earlier for the target market?
4. Fulfilment: pickup only, or delivery with address capture and slots?
5. Prices and totals: should the bot quote prices and totals, or only quantities? How are loose items (per kg) priced?
6. Payments: cash and UPI outside the bot at first, agreed?
7. How should substitutions work: auto-suggest, or owner decides?

Technical
8. Inventory backend for the pilot: Google Sheet, SQLite, or an existing POS export? Who maintains stock counts?
9. Which models: hosted small models (cost per token) or self-hosted open models? Any data residency concerns?
10. STT choice for Hindi and Hinglish voice: hosted API or self-hosted Whisper-class model?
11. Where does n8n run (own VPS, cloud plan, shop's PC)? Who handles uptime?
12. Customer identity: Telegram ID only, or collect phone and address?

Business
13. Pricing model if sold: flat monthly per shop, or per order?
14. Compliance: consent notice and data retention expectations in the target region.
15. Success bar for the pilot: which metrics must be met to continue?

## 14. Immediate next steps
1. Answer the open questions marked 1 to 5 and 8.
2. Pick the pilot shop and collect real message samples and a catalog.
3. Build Phase 1 skeleton in n8n and the MCP inventory server stub.
4. Create a labelled test set (English, Hindi, Hinglish, voice) to measure accuracy before the pilot.
