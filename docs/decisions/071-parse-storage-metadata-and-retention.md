# 071. Every parse is stored with metadata; raw text is kept 90 days
Status: Accepted · Date: 2026-12-26
## Context
Piyush wants the structured output stored with metadata added by code. We also need to evaluate and debug the model and see cost.
## Decision
Table `intake_parses` (migration 0004), one row per inbound event: seller (`bot_id`), `channel`, `conversation_id`, `customer_name`, `input_type`, `raw_text` (the raw input reference), `status` and fallback `reason`, the validated `items`, resolved `lines`, `problems`, `confidence`, `provider`, `model`, `prompt_version`, `llm_called`, `latency_ms`, `tokens_in`, `tokens_out`, `created_at`. Orders carry `intake_parse_id`, so every order traces back to what the customer said and what the model proposed. `raw_text` is cleared after 90 days by an hourly job; the structured rows stay (they hold no free customer text beyond item words, capped at 80 characters).
## Consequences
Full audit trail and a ready evaluation set. Customer text is stored, so deleting a shop deletes its parses (cascade) and the retention period should be revisited with ADR 014 before real customers.
