# 012. Bot tokens encrypted in the database, key in server env
Status: Proposed · Date: 2026-12-22
## Context
Per-seller bot tokens (ADR 006, 017) are credentials that grant full control of a bot. Project rule: no secrets in chat or git.
## Options
1. One n8n credential per seller. Does not scale, hard to automate.
2. Plaintext in the database.
3. Encrypt each token with AES-256-GCM using a key held in the server's environment (`/opt/order-flow`, not in git); the database holds ciphertext only. Webhook secrets are stored as SHA-256 hashes.
## Decision
Option 3. The key is created on the server by the operator and never printed. With managed bots (ADR 017) the token never passes through the seller's chat: the backend fetches it itself. Where a token is pasted (BotFather fallback), the message is deleted after storing. Rotation is `/rotate`, calling `replaceManagedBotToken` where possible. The database connection string is a server environment secret too, never in git or workflows.
## Reason and trade-offs
A database dump alone leaks nothing. Cost: key loss means owners re-enter tokens, so the key is backed up separately (outside the hosted database provider) and the procedure is in the server README.
