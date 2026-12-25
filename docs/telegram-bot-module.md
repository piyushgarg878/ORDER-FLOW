# Module One: Seller-Data Telegram Bot

Status: draft v0.2 (seller-based, hosted Postgres, managed bots) · Builds on the [context store](context-store.md) · Fits the [product plan](product-plan.md) and [architecture](architecture.md)

## 1. What it is
A Telegram bot, one per seller, that the **seller** talks to. A seller is anyone who sells something: a local shop, a home business, or an online store such as Shopify (ADR 016). The seller creates the bot with one tap; everything else is handled by our backend. They tell it about their business (products, stock, prices, business info) in plain text, voice or a form, and later ask it for that data. Each seller customizes their own bot: name, greeting, languages and what it collects.

It is the seller-facing half of ORDER-FLOW. The customer ordering bot (module two) will reuse the same bot token, router and store, with the customer role added.

## 2. Goals and non-goals
Goals
1. An owner can set up a bot and load first products in under 30 minutes, with no technical skill.
2. Data entry is by natural message ("atta 50 kg, rate 45") or by form, always with a confirm step.
3. The owner can ask for data back at any time, in chat or as CSV.
4. Each seller controls name, greeting, languages and collected fields without a deploy.
5. Runs within the existing 2 GB server and under about US$5/month in model cost for a seller.

Non-goals (this module): taking customer orders, payments, delivery, WhatsApp, a web dashboard.

## 3. Roles

| Role | Can do |
|---|---|
| Owner | Everything for their seller: edit data, settings, helpers, export, delete seller |
| Helper | Edit stock and prices, read data; no settings, no delete |
| Operator (Piyush) | Set signup mode, create invites, see health and costs; no access to seller content by default |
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
| 2 | Dispatcher | Resolve seller and role, load session, pick handler by command, button callback or intent | Writes data |
| 3 | Handlers | One sub-workflow per job; each calls the store contract | Raw SQL |
| 4 | Parser | Message to a proposal checked against the collector schema | Write, or invent numbers |
| 5 | STT | Voice to text (phase 3) | |
| 6 | Sender | Send, edit, answer callbacks, upload CSV; respects rate limits | |

## 5. Owner journeys

**Onboarding** (ADR 006, 008, 012)
1. The seller opens the setup bot (ADR 008). In pilot, a single-use invite code is needed; later signup is open. Their Telegram user id becomes the account owner.
2. Setup bot asks language, business name, what they sell (shop, online store, other), and offers collector templates (products, stock, prices, business info).
3. Setup bot, acting as the **manager bot** (ADR 017), sends a "create your bot" link with a suggested name. The seller taps confirm on Telegram's pre-filled screen. The backend receives the `managed_bot` update, fetches the token, stores it encrypted (ADR 012), registers the webhook with a fresh secret, and the new bot sends its first message. The seller never sees a token.
4. Fallback if managed bots are unavailable or the seller has a bot already: BotFather steps and token paste, with the message deleted after storing.
5. From then on the seller uses their own bot. Until the bot exists the setup bot serves them.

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
- `/settings` opens menus: display name (shown in texts), greeting, languages, tone, working hours, reminder time, collectors on or off, fields per collector, helpers, rotate token, delete seller.
- Each save creates a config version; `/settings rollback` returns to the previous.

## 6. Customization surface

| Setting | Where stored | Notes |
|---|---|---|
| Bot name and picture | Telegram, mirrored in config | Chosen at creation; later changes through Telegram or BotFather, bot guides the owner |
| Greeting and tone | `seller_config` | Template with `{seller}` and `{owner}` |
| Languages | `seller_config` | Owner language for replies: English, Hindi, Hinglish; templates per language |
| Collectors | `collector` | Fields, units, prompts, JSON Schema; starter templates |
| Reminders | `seller_config` | Time and days |
| Helpers | `member` | Invite based |

## 7. Languages
Fixed messages use per-language templates (cheap, predictable). The model parses owner input in English, Hindi and Hinglish, including Hindi unit words (kilo, paav, dedh), and fills only free text. A message in another language gets a templated apology and the form path.

## 8. LLM use and cost
- One small-model call per owner message that is not a command or button (parse). Typical 600 to 1,000 tokens in, under 200 out.
- Commands, menus, queries and replies are code and templates: no model.
- Rough load: an active owner sends 30 to 60 messages a day, so a few cents to low dollars per month with a small model; measured in phase 1 and tracked per seller (tokens logged per call, alert at 2x expected).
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
| Hosted database cold or down | Slow or failed replies | Telegram acknowledged first (ADR 009); retry with backoff; templated "try again soon"; details in the context-store doc |
| Managed bot flow fails or Telegram changes it | Cannot create new bots | BotFather fallback path; phase 0 spike proves the flow before we build on it |
| Telegram rate limit (about 1 msg/s per chat, 30/s overall) | Delayed replies | Sender queue with backoff; bulk replies are batched into one message |
| Server down | Bot silent | Telegram holds updates for a short time; health check pages the operator; EC2 start/stop Lambda already exists in `infra/ec2-power` |
| Abuse by strangers | Noise, cost | Membership check before any LLM call; per-chat rate limit |

## 10. Security
- Public surface: one webhook path through the tunnel; requests without a valid secret get 401.
- Only members act; role checked in the dispatcher on every update.
- Tokens encrypted, secrets hashed, nothing secret in git, prompts or logs.
- Owner text is data: it goes to the parser as quoted input and can only yield a schema-valid proposal that the owner must confirm.

## 11. Observability
- Inbox status per update, execution error workflow to the operator chat, per-call token log (stage, model, tokens, seller), daily counts of messages, proposals, confirms and parse failures.
- Metrics for module one: proposal confirmed without edit (target 85 percent or higher), parse failure under 5 percent, median reply under 5 seconds for commands and under 10 for parsed messages.

## 12. How it connects to later modules
- The customer ordering bot reuses router, sessions and store; `product` records written here are the catalog it searches.
- The inventory MCP server (architecture.md section 3) reads and writes through the same `ctx_*` functions, so stock set by the owner and stock reserved by orders live in one place.
