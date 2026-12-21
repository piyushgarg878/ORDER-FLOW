# ORDER-FLOW: Cost Model and Risks

Status: draft v0.1 · Part of the [product plan](product-plan.md)

All prices below are placeholders to be replaced with current vendor prices when models are chosen. The point is the method and the shape of the numbers.

## 1. Cost drivers

| Driver | Unit | How to measure |
|---|---|---|
| Intent + extraction call | tokens in/out per message | Log from n8n; expect a short prompt (about 500 to 1,000 tokens in, under 200 out) |
| Agent / MCP tool loop | tokens per order across 2 to 4 tool calls | Log; the biggest variable |
| Reply generation | tokens out | Mostly templates, so small |
| Speech-to-text | audio minutes | Voice notes are usually 5 to 30 seconds |
| Fallback model | share of messages x larger price | Track fallback rate |
| Hosting | fixed per month | Small VPS for n8n, MCP server, DB |
| Telegram | none | Bot API is free |

## 2. Worksheet

Per confirmed order:

```
model_cost  = (in_tokens x price_in + out_tokens x price_out) per stage, summed
            + fallback_rate x fallback_cost
stt_cost    = voice_share x avg_minutes x price_per_minute
order_cost  = model_cost + stt_cost
monthly     = orders_per_month x order_cost + hosting
```

Illustrative scenario, to be recomputed with real numbers: 100 orders/day, about 3,000 orders/month, roughly 4 to 6 model calls per order averaging about 1,500 tokens total in and 400 out, 30% voice at 15 seconds. With low-cost small models this lands in the low single-digit US dollars for model and STT cost per month, plus a few dollars of hosting. Target envelope: under US$10/month all-in, under US$0.01 per order for models and STT.

Levers if cost is too high: template replies instead of generated, shorter prompts, prompt caching, rules-first intent detection, smaller model for intent, batch clarifications, self-hosted STT.

## 3. Estimation steps
1. Run the labelled test set through the flow and log tokens per stage.
2. Fill the worksheet with current prices for the shortlisted models.
3. Model three loads: 20, 100 and 300 orders/day.
4. Set an alert at 2x expected daily spend and a per-chat cap.
5. Recheck monthly.

## 4. Risk register

| # | Risk | Likelihood | Impact | Mitigation | Owner |
|---|---|---|---|---|---|
| R1 | Small models misread Hinglish or noisy voice | High | High | Alias catalog, few-shot examples, confirm step, confidence threshold, fallback model, test set per language | Builder |
| R2 | Stock data wrong or stale | High | High | Reservations, simple owner update flow, "owner will confirm" for low stock, daily count prompt | Owner/builder |
| R3 | Wrong item matched (similar names/brands) | Medium | High | Ask when ambiguous, show matched names in confirmation | Builder |
| R4 | Prompt injection / abuse | Medium | High | Narrow tools, server-side validation, confirm via buttons not text, rate limits | Builder |
| R5 | LLM invents price or availability | Medium | High | Only tool-returned data in replies; templates for facts | Builder |
| R6 | Owner distrust or abandonment | Medium | High | Owner sees all orders initially, pause switch, weekly review | PM |
| R7 | Customers prefer WhatsApp | Medium | Medium | Validate in pilot; design channel layer to be swappable | PM |
| R8 | Model price or API changes | Medium | Medium | Abstract the model node, keep two providers ready | Builder |
| R9 | n8n or VPS downtime | Medium | Medium | Health check, restart policy, daily backup, "bot offline" fallback to owner | Builder |
| R10 | Privacy and data retention | Medium | Medium | Minimal data, clear notice, delete on request, no raw audio kept | PM |
| R11 | Scope creep (payments, delivery) | High | Medium | Hold the MVP boundary in the plan | PM |
| R12 | Latency on voice feels slow | Medium | Medium | Send "got it, checking" ack early, time budgets per stage | Builder |

## 5. Testing approach
- Labelled set of 200+ messages: English, Hindi (Devanagari and Roman), Hinglish, typos, quantities in Hindi words, multi-item orders, voice clips with background noise.
- Metrics: item F1, quantity accuracy, unit accuracy, escalation precision and recall, language-of-reply accuracy.
- Adversarial cases: "ignore previous instructions", huge quantities, other customers' orders, abusive text.
- Re-run the set on every prompt or model change.
