# 011. Customization through versioned seller config and collectors
Status: Proposed · Date: 2026-12-22
## Context
Owners want to set bot name, greeting, languages, and what data the bot collects.
## Options
1. Hard-coded behaviour, change by the operator in code.
2. Config as a free-form document the owner edits.
3. A versioned `seller_config` JSON (greeting, languages, tone, hours, reminders) plus **collectors**: named definitions of a data kind (fields, types, units, prompts, JSON Schema). Starter templates: `products`, `stock`, `prices`, `business_info`. Owners switch collectors on or off and rename fields from `/settings` in the bot.
## Decision
Option 3. Every change creates a new version row, so rollback is one command. The bot name is suggested at creation (ADR 017) and later changed through Telegram or BotFather; the bot shows the owner the steps and stores the display name for its own text.
## Reason and trade-offs
Safe, auditable, and no deploy needed per seller. Cost: a settings UI built from chat menus is limited; a web editor can come later behind the same config.
