# 006. One Telegram bot per shop, one shared webhook router
Status: Proposed · Date: 2026-12-22
## Context
Each owner wants a bot with their own name and greeting. A bot's display name and avatar are set only through BotFather, per bot token. n8n's Telegram Trigger node binds one credential per workflow, which does not scale to many shops.
## Options
1. One shared bot for all shops; owners identified by a shop code. Easy, but one name for everyone, so "my own bot" is only cosmetic.
2. One bot per shop (owner creates it in BotFather and gives the token). True customization. Needs dynamic routing.
3. One bot per shop created by us through the Bot Management API. Not generally available to automate.
## Decision
Option 2 for real shops, with a shared **setup bot** ("ORDER-FLOW Setup") that onboards owners and takes their token. A single n8n Webhook node receives every bot's updates. The bot is identified by Telegram's `secret_token` header (unique per bot, stored hashed), so there is one fixed public path and no per-shop workflow. Outgoing calls use plain HTTP Request nodes with the token loaded per call. A shop with no token yet can run on the setup bot meanwhile.
## Reason and trade-offs
Real customization and clean isolation, with workflows that do not multiply per shop. Cost: owners do a 2-minute BotFather step, and the router must handle many `setWebhook` registrations. A spike in phase 0 confirms the single-webhook approach on this n8n version.
