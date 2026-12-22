# 012. Bot tokens encrypted in the database, key in server env
Status: Proposed · Date: 2026-12-22
## Context
Per-shop bot tokens (ADR 006) are credentials that grant full control of a bot. Project rule: no secrets in chat or git.
## Options
1. One n8n credential per shop. Does not scale, hard to automate.
2. Plaintext in the database.
3. Encrypt each token with AES-256-GCM using a key held in the server's environment (`/opt/order-flow`, not in git); the database holds ciphertext only. Webhook secrets are stored as SHA-256 hashes.
## Decision
Option 3. The key is created on the server by the operator and never printed. Tokens entered by owners are deleted from the chat after storing. Rotation is a `/rotate` command plus the same BotFather revoke flow.
## Reason and trade-offs
A database dump alone leaks nothing. Cost: key loss means owners re-enter tokens, so the key is backed up separately and the procedure is in the server README.
