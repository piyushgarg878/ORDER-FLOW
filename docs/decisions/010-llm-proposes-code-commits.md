# 010. LLM proposes, owner confirms, code commits
Status: Proposed · Date: 2026-12-22
## Context
Owners will type or speak loosely ("atta 50 kilo, rate 45"). A wrong silent write corrupts stock and price data.
## Options
1. LLM writes directly to the store.
2. Fixed menus and forms only, no LLM.
3. LLM turns a message into a structured proposal; code validates it against the collector schema; the owner confirms with a button; only then `ctx_put` runs.
## Decision
Option 3, with forms (option 2) as the fallback path and for first-time setup. Reads (lookups, lists, totals) are plain queries, and the LLM only helps parse the question and word the reply. The model never produces numbers that did not come from the store.
## Reason and trade-offs
Keeps cost and risk low (small model, short prompt, one call per message) and gives owners an undo. Cost: one extra tap per change; batched proposals ("12 items parsed, confirm all?") reduce it.
