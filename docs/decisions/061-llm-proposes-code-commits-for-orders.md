# 061. Parser proposes, code prices and commits; rule-based parser first
Status: Accepted · Date: 2026-12-26 · Applies [010](010-llm-proposes-code-commits.md)
## Context
Customers type orders in free text ("2 kg atta aur 1 doodh"). A model can read that well, but ADR 010 says a model must never write data or invent numbers. A key and a per-message cost are also not available yet.
## Options
1. LLM parser from day one. Best on messy Hinglish, but needs an API key, adds cost and latency, and cannot be tested offline.
2. Rule-based parser first (quantity words and numbers, unit conversion g/kg and ml/l, dozen, Hinglish number words, fuzzy matching against names and aliases), with the same output contract an LLM would use.
## Decision
Option 2 now. The parser returns only `{product_id, qty_milli}` per line. The backend looks up price and name, computes the total in integer paise, and rejects unknown, inactive or other-shop products and quantities outside 0 to 100,000. Anything the parser cannot match exactly once (unknown, ambiguous, wrong unit) produces a question and no order at all; there are no partial or guessed orders. The owner must still confirm every order. The LLM step becomes a second parser behind the same contract (slice two), used when the rules leave problems, with the same validation.
## Consequences
Works and is testable with no key and no spend. Free-form messages outside the patterns get a clarifying question instead of an order. Prompt injection has nothing to act on: customer text can only select catalog items and quantities.
## Addendum (2026-12-26)
The LLM step arrived as the separate ORDER-INTAKE-ENGINE (ADR 065 to 071). The rule-based parser in n8n stays as the fallback.
