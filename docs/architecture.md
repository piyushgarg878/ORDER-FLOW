# ORDER-FLOW: Architecture

Status: draft v0.1 · Part of the [product plan](product-plan.md)

## 1. Components

| Component | Role | Notes |
|---|---|---|
| Telegram Bot API | Customer and owner channel | Free; webhook into n8n. Inline keyboards for Confirm, Edit, Cancel. |
| n8n | Orchestration of every flow | Self-hosted community edition keeps cost low. Holds credentials and workflow logic. |
| STT service | Voice note to text | Telegram sends OGG/Opus. Pick a model that handles Hindi and Hinglish; hosted API or self-hosted Whisper-class model. |
| Extraction LLM | Message to structured JSON | Small, cheap model with JSON-schema or function-calling output. |
| Agent LLM + MCP client | Calls inventory tools, decides next step | n8n AI Agent node with the MCP Client Tool. Same small model class. |
| Inventory MCP server | Single gateway to catalog and stock | Owns validation, pricing, reservations. The only writer of stock and orders. |
| Datastore | Catalog, stock, reservations, orders, conversation state | SQLite or Postgres. A Google Sheet mirror gives the owner a view and an easy edit surface. |
| Owner channel | Escalations, order alerts, commands | The owner's Telegram chat (or a small group with the helper). |

## 2. Order flow

1. **Receive.** Telegram Trigger gets an update. Dedupe on `update_id` so retries never double-process.
2. **Normalize.** If voice: download the file, transcribe, keep the transcript and a confidence signal. Detect language and script (English, Devanagari Hindi, Roman Hindi, mixed).
3. **Classify intent.** One cheap call (or rules first, model second): `order`, `availability_query`, `repeat_order`, `edit_or_confirm_reply`, `complaint`, `human_request`, `other`.
4. **Extract (orders).** The model returns JSON validated against a schema:
   ```json
   {
     "language": "hinglish",
     "intent": "order",
     "items": [{"raw": "aata", "qty": 2, "unit": "kg", "note": null}],
     "fulfilment": "unspecified",
     "confidence": 0.86
   }
   ```
   Invalid JSON gets one retry, then escalates.
5. **Match and check stock.** The agent calls MCP tools. For each item: `search_products` (name, aliases, fuzzy match), then `check_stock`. Ambiguity ("which atta: Aashirvaad or loose?") becomes a clarifying question, never a guess.
6. **Reserve.** `reserve_items` holds stock for a short window (e.g. 10 minutes) and returns authoritative prices and total.
7. **Confirm.** The bot reads back the order in the customer's language with buttons. Shortages show alternatives.
8. **Commit.** On Confirm: `commit_order` converts the reservation to an order and decrements stock atomically. On Cancel or timeout: `release_reservation`.
9. **Notify.** The owner gets the order card. The customer gets the confirmation.
10. **Escalate** at any step when: complaint, human requested, extraction confidence low, same clarification failed twice, tool error, order value above a limit, or abusive content. The owner receives a summary: who, what they want, what the bot already tried, suggested reply.

## 3. MCP inventory server (tool surface)

| Tool | Purpose | Guardrails |
|---|---|---|
| `search_products(query, lang)` | Fuzzy match to catalog incl. Hindi/Hinglish aliases | Returns top N with ids, units, price |
| `check_stock(product_id, qty, unit)` | Availability | Read-only |
| `reserve_items(session_id, items[])` | Holds stock, returns totals | Idempotent per session; auto-expire |
| `release_reservation(session_id)` | Frees hold | |
| `commit_order(session_id, customer_ref, fulfilment)` | Creates order, decrements stock | Only after the customer's confirm flag from n8n, not from the LLM |
| `get_order_status(order_id)` | For status questions | Scoped to the requesting customer |
| `suggest_alternatives(product_id)` | Substitutes | Owner-curated mapping |

Rules: the server validates all arguments, never trusts model output for price, and exposes no tool that deletes data or reads other customers' data. The confirm flag comes from the Telegram button callback handled by n8n, so a prompt-injected message can't commit an order.

## 4. Language handling
- Reply in the language and script the customer used (Hinglish in, Hinglish out).
- Catalog stores canonical English names plus aliases ("atta/aata/आटा", "doodh/milk/दूध", "chawal/rice").
- Units and quantities: kg, g, litre, ml, piece, dozen, packet, plus Hindi words (kilo, aadha, dedh, dhai, paav). Normalised in extraction, validated in server.
- Reply templates for fixed messages (confirmations, errors) in each language; the model only fills the free-text parts. This keeps cost, latency and mistakes down.

## 5. Model strategy
- Tier 1 (default): small, cheap model for intent, extraction and replies.
- Tier 2 (fallback): a stronger model used only when Tier 1 fails validation or confidence is low. Target under 5% of messages.
- Prompts are short, with few-shot Hinglish examples and the catalog passed through tools, not stuffed in the prompt.
- Log tokens per stage per order to track cost.

## 6. State and data
- Conversation state per chat: current draft, reservation id, language, last intent, retry counters. Expire after inactivity.
- Orders: id, customer ref, items with price at time of order, total, status (confirmed, packed, delivered, cancelled), timestamps.
- Retention: keep order data as the owner needs; drop raw voice files after transcription; document what is stored.

## 7. Deployment
- One small VPS (or the shop's always-on machine) running n8n, the MCP server and the database in containers.
- Secrets in n8n credentials / environment, never in prompts.
- Health check workflow pings the bot and alerts the owner/operator if it's down.
- Backups of the database daily.

## 8. Security and abuse controls
- Per-chat rate limit and max items/quantity per order.
- LLM tools are narrow; money and stock logic lives in the server.
- Strip or neutralise instructions found in customer text; treat all customer text as data.
- Owner commands accepted only from the owner's Telegram user id.
- Log every tool call for audit.

## 9. Observability
- n8n execution log plus a simple error workflow that messages the operator.
- Per-order record of: transcript, extraction JSON, tool calls, model used, token counts. This also feeds the accuracy test set.
