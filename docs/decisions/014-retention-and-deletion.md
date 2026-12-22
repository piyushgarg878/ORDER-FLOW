# 014. Retention and deletion rules
Status: Proposed · Date: 2026-12-22
## Context
The store keeps owner phone-chat identifiers, business data and raw updates. Privacy was listed as risk R10.
## Options
1. Keep everything forever.
2. Fixed retention per data class plus a delete-on-request command.
## Decision
Option 2. Raw inbox rows 30 days; voice files deleted right after transcription; events kept 2 years; shop data kept while the shop is active. `/delete_shop` (owner only, double confirm) removes all rows for a shop; an operator runbook covers backups, which age out after 30 days.
## Reason and trade-offs
Small footprint and clear answers for owners. Cost: a nightly cleanup job to build and monitor.
