# 006. One Telegram bot per seller, one shared webhook router
Status: Proposed (amended by [017](017-managed-bots-for-seller-bot-creation.md)) · Date: 2026-12-22
## Context
Each owner wants a bot with their own name and greeting. A bot's display name and avatar are set only through BotFather, per bot token. n8n's Telegram Trigger node binds one credential per workflow, which does not scale to many sellers.
## Options
1. One shared bot for all sellers; owners identified by a seller code. Easy, but one name for everyone, so "my own bot" is only cosmetic.
2. One bot per seller (owner creates it in BotFather and gives the token). True customization. Needs dynamic routing.
3. One bot per seller created by our platform through Telegram's Managed Bots feature (see ADR 017), so the seller never handles a token.
## Decision
Option 2 (and 3 as the way to get there, ADR 017), with a shared **setup bot** ("ORDER-FLOW Setup") that onboards sellers and holds each seller bot's token on the backend. A single n8n Webhook node receives every bot's updates. The bot is identified by Telegram's `secret_token` header (unique per bot, stored hashed), so there is one fixed public path and no per-seller workflow. Outgoing calls use plain HTTP Request nodes with the token loaded per call. A seller with no token yet can run on the setup bot meanwhile.
## Reason and trade-offs
Real customization and clean isolation, with workflows that do not multiply per seller. Cost: the router must handle many `setWebhook` registrations. A spike in phase 0 confirms the single-webhook approach on this n8n version.
