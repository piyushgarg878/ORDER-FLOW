# 013. Give data back through chat answers and CSV first, Sheets later
Status: Proposed · Date: 2026-12-22
## Context
"The bot gives him the data." Owners need quick answers and a way to take the data away.
## Options
1. Chat answers only.
2. Chat answers, commands, and CSV export sent as a Telegram file.
3. Live Google Sheet mirror with two-way sync.
## Decision
Option 2 for the first release: `/products`, `/stock`, "how much atta left?", low-stock list, `/export` (CSV). Sheets is a later one-way mirror, then optional two-way import.
## Reason and trade-offs
Two-way Sheets sync is a conflict problem and an OAuth burden for small value at first. CSV opens in any spreadsheet. Cost: owners who live in Sheets wait for phase 4.
