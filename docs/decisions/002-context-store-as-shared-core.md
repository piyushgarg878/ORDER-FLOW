# 002. Context store is a shared core; the Telegram bot is a module on top
Status: Proposed · Date: 2026-12-22
## Context
Piyush wants a plugin that stores context for everything, starting with module one: a Telegram bot that collects seller data. Later modules (customer ordering bot, inventory MCP server, daily summaries, WhatsApp) need the same data.
## Options
1. Build the bot with its own tables, extract a shared store later.
2. Build the context store first as its own component with a stable contract; modules only talk to it through that contract.
3. Use a third-party memory or vector product.
## Decision
Option 2. Module boundaries: **channel adapters** (Telegram) never touch tables; **modules** (seller-data bot, later ordering) call the store contract; the **store** owns schema, validation, history and tenancy.
## Reason and trade-offs
Extraction later is costly and the plan already has a second consumer (the inventory MCP server). Cost: a little upfront design before the first feature. Option 3 adds a service and spend that a 2 GB server cannot justify yet.
