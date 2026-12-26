# 064. A server-ops task proves the live order chain with a throwaway shop
Status: Accepted · Date: 2026-12-26
## Context
The workflow runs inside the real n8n and talks to the backend over HMAC secrets that must never be read or pasted. Unit tests and the local smoke test cannot show that the deployed pieces work together, and the build session cannot reach the dev host directly.
## Options
1. Ask the owner to message the Telegram bot and report. Works, but slow and needs a catalog and pairing first.
2. A `server-ops` task `order-smoke` that runs on the box against `127.0.0.1:8080`, creates a throwaway shop (web chat, two products), pairs an owner session, places an order, and checks the owner notification and the confirmation.
## Decision
Option 2. It uses the temporary open sign-in (ADR 043) with a fixed test identity, test data only, and prints chat texts, never secrets. Each run leaves one extra test shop (there is no bot delete API yet).
## Consequences
Repeatable proof after each workflow change and deploy. It stops working when open sign-in is turned off (ADR 043 expiry); by then a dedicated test account or a CLI-created one replaces it.
