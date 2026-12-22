# Module One: Shop-Data Telegram Bot

Status: draft v0.1 · Builds on the [context store](context-store.md) · Fits the [product plan](product-plan.md) and [architecture](architecture.md)

## 1. What it is
A Telegram bot, one per shop, that the **shop owner** talks to. The owner tells it about the shop (products, stock, prices, shop info) in plain text, voice or a form, and later asks it for that data. Each owner customizes their own bot: name, greeting, languages and what it collects.

It is the owner-facing half of ORDER-FLOW. The customer ordering bot (module two) will reuse the same bot token, router and store, with the customer role added.

## 2. Goals and non-goals
Goals
1. An owner can set up a bot and load first products in under 30 minutes, with no technical skill.
2. Data entry is by natural message ("atta 50 kg, rate 45") or by form, always with a confirm step.
3. The owner can ask for data back at any time, in chat or as CSV.
4. Each shop controls name, greeting, languages and collected fields without a deploy.
5. Runs within the existing 2 GB server and under about US$5/month in model cost for a shop.

Non-goals (this module): taking customer orders, payments, delivery, WhatsApp, a web dashboard.

## 3. Roles

| Role | Can do |
|---|---|
| Owner | Everything for their shop: edit data, settings, helpers, export, delete shop |
| Helper | Edit stock and prices, read data; no settings, no delete |
| Operator (Piyush) | Create invites, see health and costs; no access to shop content by default |
| Stranger | Gets a fixed polite reply; logged and rate limited |

## 4. Components

```
Telegram ──HTTPS──> Cloudflare Tunnel ──> n8n
                                          │
   [1] Router workflow  (webhook, auth, dedupe, inbox)
   [2] Dispatcher       (role, session state, intent)
   [3] Handlers         onboarding · collect · query · settings · export
   [4] Parser           (small LLM, JSON out)       [5] STT (voice, optional)
   [6] Telegram sender  (HTTP Request, token per bot)
                                          │
                                  Context store (Postgres)
```

| # | Component | Responsibility | Never does |
|---|---|---|---|
| 1 | Router | Check secret header, find bot, write inbox, answer 200 | Business logic |
| 2 | Dispatcher | Resolve shop and role, load session, pick handler by command, button callback or intent | Writes data |
| 3 | Handlers | One sub-workflow per job; each calls the store contract | Raw SQL |
| 4 | Parser | Message to a proposal checked against the collector schema | Write, or invent numbers |
| 5 | STT | Voice to text (phase 3) | |
| 6 | Sender | Send, edit, answer callbacks, upload CSV; respects rate limits | |

## 5. Owner journeys

**Onboarding** (ADR 006, 008, 012)
1. Operator creates an invite for the shop. Owner opens the setup bot link, the invite binds them as owner.
2. Setup bot asks language, shop name, shop type, and offers collector templates (products, stock, prices, shop info).
3. Setup bot shows the BotFather steps: create a bot, pick its name, paste the token. The bot stores the token encrypted, deletes the chat message, calls `setWebhook` with a fresh secret, sends a first message from the new bot.
4. From then on the owner uses their own bot. Until the token is added the setup bot serves them.

**Collect data** (ADR 010)
- Owner: "atta 50 kg 45 rupees, doodh 20 packet 30".
- Parser returns two proposals. Bot replies: "2 changes: Atta stock 50 kg, price 45. Doodh stock 20 packet, price 30. [Confirm] [Edit] [Cancel]".
- Confirm calls `ctx.put_many`; the bot reads back the stored values. "Undo" stays available for 10 minutes.
- Form fallback: `/add` walks field by field using the collector's prompts and units.
- Ambiguity ("atta" matches two items) becomes a question, never a guess.
- Bulk start: owner sends a CSV or photo list in a later phase; same proposal and confirm path.

**Get data back** (ADR 013)
- Commands: `/products`, `/stock`, `/low`, `/price atta`, `/history atta`, `/export`.
- Free text: "how much atta is left?" resolves to `ctx.find`; the answer is formatted by a template using store values.
- Optional daily prompt: "Update today's stock?" at the owner's chosen time, and a low-stock digest.

**Customize** (ADR 011)
- `/settings` opens menus: display name (shown in texts), greeting, languages, tone, working hours, reminder time, collectors on or off, fields per collector, helpers, rotate token, delete shop.
- Each save creates a config version; `/settings rollback` returns to the previous.

## 6. Customization surface

| Setting | Where stored | Notes |
|---|---|---|
| Bot name and picture | BotFather, mirrored in config | Only BotFather can change it; bot guides the owner |
| Greeting and tone | `shop_config` | Template with `{shop}` and `{owner}` |
| Languages | `shop_config` | Owner language for replies: English, Hindi, Hinglish; templates per language |
| Collectors | `collector` | Fields, units, prompts, JSON Schema; starter templates |
| Reminders | `shop_config` | Time and days |
| Helpers | `member` | Invite based |

## 7. Languages
Fixed messages use per-language templates (cheap, predictable). The model parses owner input in English, Hindi and Hinglish, including Hindi unit words (kilo, paav, dedh), and fills only free text. A message in another language gets a templated apology and the form path.

## 8. LLM use and cost
- One small-model call per owner message that is not a command or button (parse). Typical 600 to 1,000 tokens in, under 200 out.
- Commands, menus, queries and replies are code and templates: no model.
- Rough load: an active owner sends 30 to 60 messages a day, so a few cents to low dollars per month with a small model; measured in phase 1 and tracked per shop (tokens logged per call, alert at 2x expected).
- Fallback to a stronger model only when schema validation fails twice; target under 5 percent.

## 9. Failure modes

| Failure | Effect | Handling |
|---|---|---|
| Telegram retries or duplicates | Double writes | Unique `(bot_id, update_id)`; confirm tokens are single use |
| Parser returns bad JSON | No proposal | One retry, then form fallback, never a partial write |
| Parser misreads a number | Wrong data | Proposal read-back with buttons; undo window |
| n8n restart mid-flow | Session lost | Session in Postgres, inbox rows reprocessed on start |
| LLM provider down | No parsing | Commands and forms still work; message explains |
| Token leaked or revoked | Bot dead or hijacked | `/rotate`, webhook re-registered; operator can disable a bot |
| Owner Telegram account changes | Locked out | Operator issues a new owner invite after manual check |
| Telegram rate limit (about 1 msg/s per chat, 30/s overall) | Delayed replies | Sender queue with backoff; bulk replies are batched into one message |
| Server down | Bot silent | Telegram holds updates for a short time; health check pages the operator; EC2 start/stop Lambda already exists in `infra/ec2-power` |
| Abuse by strangers | Noise, cost | Membership check before any LLM call; per-chat rate limit |

## 10. Security
- Public surface: one webhook path through the tunnel; requests without a valid secret get 401.
- Only members act; role checked in the dispatcher on every update.
- Tokens encrypted, secrets hashed, nothing secret in git, prompts or logs.
- Owner text is data: it goes to the parser as quoted input and can only yield a schema-valid proposal that the owner must confirm.

## 11. Observability
- Inbox status per update, execution error workflow to the operator chat, per-call token log (stage, model, tokens, shop), daily counts of messages, proposals, confirms and parse failures.
- Metrics for module one: proposal confirmed without edit (target 85 percent or higher), parse failure under 5 percent, median reply under 5 seconds for commands and under 10 for parsed messages.

## 12. How it connects to later modules
- The customer ordering bot reuses router, sessions and store; `product` records written here are the catalog it searches.
- The inventory MCP server (architecture.md section 3) reads and writes through the same `ctx_*` functions, so stock set by the owner and stock reserved by orders live in one place.
