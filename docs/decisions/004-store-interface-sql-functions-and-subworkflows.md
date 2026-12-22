# 004. Context-store interface: SQL functions plus n8n sub-workflows
Status: Proposed · Date: 2026-12-22
## Context
"Plugin" must mean something concrete. Modules need one narrow, stable way to read and write context, and n8n is the only runtime today.
## Options
1. Modules write SQL directly in their workflows.
2. A separate HTTP service (Node or Python) in front of Postgres.
3. SQL functions (`ctx_put`, `ctx_get`, `ctx_find`, `ctx_history`) as the contract, wrapped by n8n sub-workflows that modules call with "Execute Workflow".
## Decision
Option 3. Modules never run raw SQL against tables. The wrappers are the plugin surface. If a second runtime appears (the inventory MCP server), it calls the same SQL functions.
## Reason and trade-offs
No extra process on a 2 GB box, one place to enforce tenancy and validation, easy to test in SQL. Cost: logic lives in SQL, which is harder to unit test than app code; mitigated by a small pgTAP or plain SQL test script. Option 2 is the upgrade path if load or team size grows.
