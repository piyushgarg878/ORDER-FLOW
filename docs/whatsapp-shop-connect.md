# WhatsApp shop-connect: design

Status: Proposed and **deprioritised** (ADR 051): design only, nothing built, simpler channels first. Decisions: [ADR 046 to 050](decisions/README.md). Sibling of the Telegram adapter ([ADR 027](decisions/027-channel-adapter-pattern.md)).

## The idea in one paragraph
On Telegram a shop makes its own bot and gives us (or lets us create) a token. WhatsApp has no equivalent, so we run **one Meta app** and each shop connects **its own number** to it through Meta's **Embedded Signup**, a pop-up where the shop logs in with Facebook, picks or creates a business, and verifies its phone number by SMS or call. The shop keeps owning the number and pays Meta directly. Our backend then receives the shop's messages at one webhook URL and finds the shop by the number's `phone_number_id`.

## Components
| Component | Job | New or existing |
|---|---|---|
| Meta app (ours) | Holds app secret, webhook URL, permissions, Embedded Signup config | New, in Meta dashboard |
| Frontend "Connect WhatsApp" button | Loads Meta's JS SDK, runs `FB.login` with our config, posts `code`, `waba_id`, `phone_number_id` to our backend | New page, same bot-link screen |
| `channel/whatsapp.rs` | Implements `ChannelAdapter`: verify, parse, send, identify, register, unlink | New file |
| `routes/webhooks.rs` | Adds GET handshake and signature path next to the Telegram path | Extended |
| `bot_channels` | Stores `phone_number_id`, encrypted business token, `meta` (waba_id) | Existing plus migration 0002 |
| Dispatcher, inbox, n8n | Unchanged; same normalized `Message` | Existing |

## Connect flow
1. Owner opens a bot, chooses WhatsApp, clicks Connect. Backend creates a `bot_channels` row, link step `waiting`, and returns a one-time `state` value tied to the session (stops a stranger's callback from attaching to our bot).
2. Meta pop-up runs. On success the SDK returns a short-lived `code`; a session message gives `waba_id` and `phone_number_id`.
3. Frontend posts them with `state`. Backend, server to server: exchange `code` for the shop's business token (step `created`, token stored encrypted); register the number for Cloud API (skipped for coexistence numbers); subscribe our app to the shop's account for webhooks (step `webhook_set`).
4. Backend sends a test message to the owner's own WhatsApp, or waits for the first inbound message; either moves the step to `live`.
5. Shop must add a payment method on its Meta account (Meta shows this in Signup / WhatsApp Manager), otherwise Meta stops delivering once the free tier is used. The dashboard shows a reminder.

## Message flow
```
Customer ──► Meta ──POST /webhooks/whatsapp (signed)──► backend
                                  verify HMAC ─► find bot by phone_number_id ─► inbox (dedupe wamid) ─► 200
inbox ─► dispatcher ─► n8n (HMAC envelope, unchanged) ─► reply JSON or /internal/send
backend ─► window check ─► Meta Graph API (shop's token) ─► Customer
Meta status webhooks (delivered, failed, pricing category) ─► backend, stored, not sent to n8n
```

## Failure modes
| Failure | Effect | Handling |
|---|---|---|
| Bad or missing signature | Forged request | 401, no parsing, logged by count only |
| Unknown `phone_number_id` | Number unlinked or removed | 200 and drop (4xx would make Meta disable the webhook) |
| Our backend or n8n down | Messages pile up | Meta retries for days; inbox plus dispatcher backoff already handle it (ADR 028) |
| Duplicate delivery | Double processing | Dedupe on `wamid` |
| Reply outside 24h window | Meta error | `WindowClosed`, recorded, no retry; template path is a later feature (ADR 049) |
| Shop token revoked or expired (401) | Replies fail | Channel set `needs_reconnect`, dashboard asks owner to reconnect |
| No payment method on shop account | Meta stops delivery | Detected via failed status webhooks, dashboard banner |
| Shop number quality drops or hits messaging limit | Throttled sends | Surface Meta's quality and tier in the dashboard; new numbers start with low limits |
| Meta changes pricing or account model (both evolving) | Docs and costs go stale | IDs opaque, Meta calls isolated in one module, rates never hard-coded |
| Our app secret leaks | Forged webhooks | Rotate through the env workflow (ADR 040); verification is the only gate, so keep it out of logs |
| App Review rejected or delayed | No real shops | Phases 1 and 2 still deliver working adapter (ADR 050) |

## Cost
- Meta Cloud API: no monthly fee. Verified against Meta's pricing page (updated 2026-12-15): since 2026-10-01 service replies are no longer blanket free. Each shop number gets 1,000 free service messages a month, then the utility rate by country (third-party summary: India about $0.0014 each, US $0.0034, UK $0.022; confirm on the rate card). Utility templates sent inside the window are charged too. Click-to-WhatsApp ad entries are free for 72 hours. **This corrects the earlier assumption that replies within 24h are free.**
- Paid by each shop to Meta (card on the shop's account). We carry no per-message cost and no credit line.
- Ours: unchanged EC2 box, a few more webhook requests. Business verification and App Review cost time, not money.
- A shop answering 3,000 customer messages a month in India: 2,000 billable at $0.0014, about $2.80.

## Answers so far (2026-12-26)
1. Shops likely use the WhatsApp Business app, so coexistence is the default onboarding path (ADR 046 update): shop keeps its phone app, our bot runs beside it.
2. Piyush has no Meta business portfolio or registered business entity yet. Steps below.
3. Shops pay Meta directly (accepted, ADR 051).

## What Piyush needs to do for Meta verification
Only needed when WhatsApp goes live for real shops. Dev and sandbox work needs none of it.
1. **A legal business to verify.** Meta verifies a business, not a person: it matches the legal name and registration number to an official record, or you upload a document. Meta offers business types including sole proprietorship, partnership and private company. Which registration fits (and is cheapest) depends on your country; ask an accountant. Documents Meta lists as acceptable: a registration or incorporation certificate, business licence, government tax registration, or a business bank statement or utility bill as supporting proof. For India, guides name the GST certificate, certificate of incorporation or business PAN (third-party sources, not Meta's own list; Meta's upload screen shows the exact accepted types).
2. **A public website on HTTPS** for the business (name, address, phone must match the documents) and a **privacy policy URL**. The app needs these too.
3. **Create a Meta business portfolio** (business.facebook.com) with the exact legal name and address, and a Meta developer account.
4. **Create the Meta app** with the WhatsApp use case and link it to that portfolio.
5. **Run Business Verification** in Meta Business Suite, Security Centre: choose the use case, business type, enter legal name and number, upload a document if no match, confirm connection by email, phone or domain. Meta publishes no review time; third-party guides say days to a couple of weeks, longer after a rejection.
6. **Tech Provider onboarding** in the app dashboard, then **App Review** for advanced access to `whatsapp_business_messaging` and `whatsapp_business_management`: app icon, category, privacy policy, a video of a message sent and received, a video of creating a template.
7. After approval, switch the app to Live and onboard shops. Limit: 10 new shop accounts per rolling 7 days, rising to 200 after verification, review and access verification.

Without a legal entity the shortcut is a **Business Solution Provider** that already holds this status (for example Twilio, 360dialog): shops connect through their Embedded Signup, we call their API. Trade-off: their fee on top of Meta's, and one more vendor. Not verified here; compare rates before choosing.

## Other channels instead of WhatsApp (for the coordinator's channel review)
| Channel | Verification needed | Cost | Fit |
|---|---|---|---|
| Telegram (built) | None | Free | Works today; customers must have Telegram |
| Web order link or QR code per shop (hosted page, no app) | None | Hosting only | Works for any customer phone; needs a small frontend page and fits the existing normalized `Message` path |
| Email to a shop address | None | Near zero | Slow, but trivial to add; weak for chatty orders |
| SMS | Sender registration (India has DLT rules) | Per message | Reaches everyone, but paid and regulated |
| Instagram or Messenger | Same Meta verification | Free-ish | No gain over WhatsApp |
Recommendation: Telegram plus a web order link first; return to WhatsApp, directly or through a BSP, once a legal entity exists and shops ask for it.

## Verify in the spike (not confirmed from docs)
Business token lifetime and refresh; exact coexistence steps; webhook field list to subscribe (`messages` expected); Meta's current rate for the shops' countries.
