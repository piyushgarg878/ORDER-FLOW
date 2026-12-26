# Example n8n workflow

`echo-workflow.json`: Webhook (raw body) → Code (verify HMAC and freshness, build reply) → Respond to Webhook with `{"reply":{"text":"Hi <name>, you said: <text>"}}`. The backend relays that text to the customer through the channel adapter.

Preferred: Actions > Server ops > `n8n-import` (ADR 044) imports and activates it with no clicking; `n8n-status` checks it.

Manual alternative: n8n → Workflows → Import from file. Required container settings: `N8N_BLOCK_ENV_ACCESS_IN_NODE=false`, `NODE_FUNCTION_ALLOW_BUILTIN=crypto`, and `ORDERFLOW_HMAC_SECRET`. The workflow is inactive on import; activate it and copy the **production** URL into the backend's `N8N_WEBHOOK_URL`.

Not yet tested inside a real n8n instance (the backend side is tested against a fake n8n that implements the same signature check). Check the first import on n8n.eightbytes.space.

Real bot logic replaces the Code node later; keep the verify step first.
