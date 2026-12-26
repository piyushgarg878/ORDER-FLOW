# Deployment notes for the EC2 box

For the server thread. Nothing here was run on the server by this PR. Follow the server README and changelog rule: record each step in `/opt/order-flow`'s README and changelog.

## Footprint
One container, capped at 192 MB RAM and 0.5 CPU in `docker-compose.yml`. Expect roughly 20 to 40 MB idle. Postgres is Neon (no database on the box), so n8n stays the main RAM user.

## Steps
1. **Image.** Build off the box (laptop or CI): `docker build -t orderflow-backend:0.1.0 backend/`. Rust compiles slowly and heavily; do not build on 2 GB. Move the image with a registry (GHCR) or `docker save | ssh ... docker load`.
2. **Secrets file** `/opt/order-flow/backend.env`, mode 600, outside git, created with `bin/set-secret` (see `docs/cicd.md`). Variables are listed in `backend/.env.example`. Generate `TOKEN_ENC_KEY` and `N8N_HMAC_SECRET` on the server without printing them; back up `TOKEN_ENC_KEY` somewhere other than Neon (ADR 012). Paste the Neon connection string by hand.
3. **Compose.** Put `docker-compose.yml` under `/opt/order-flow/backend/`, set `BACKEND_ENV_FILE=/opt/order-flow/backend.env`, `docker compose up -d`. It binds `127.0.0.1:8080` only.
4. **Public HTTPS route.** Telegram must reach `PUBLIC_BASE_URL/webhooks/telegram` over HTTPS. Add a Cloudflare Tunnel hostname (for example `api.<domain>`) to `http://localhost:8080`. Only `/webhooks/*` has to be public for Telegram; the rest is called by the frontend's `/api` rewrite, so it must be reachable too unless the frontend runs on the same host.
5. **n8n side.** Import `backend/n8n/order-intake-workflow.json` (Server ops `n8n-import` does this), set `ORDERFLOW_HMAC_SECRET` (same value as `N8N_HMAC_SECRET`), `N8N_BLOCK_ENV_ACCESS_IN_NODE=false` and `NODE_FUNCTION_ALLOW_BUILTIN=crypto` on the n8n container, activate the workflow, and put its production webhook URL into `N8N_WEBHOOK_URL`. Backend and n8n share the box, so the internal URL (`http://n8n:5678/webhook/orderflow-inbound` on a shared Docker network, or localhost) avoids a tunnel round trip.
6. **First account.** `printf '%s\n' '<password>' | docker compose run --rm -T backend orderflow-backend create-account <email>` (type the password interactively instead if the shell history is a concern).
7. **Smoke test.** `curl -fsS localhost:8080/health`; log in from the frontend in http mode; create a bot; link a BotFather token; message the bot.

## Operations
- Logs: `docker compose logs -f backend` (json-file, 3 x 10 MB). Tokens and secrets are never logged.
- Stuck or failed events: `SELECT status, count(*) FROM inbound_events GROUP BY 1;` and `last_error`.
- Rotating `N8N_HMAC_SECRET`: change both sides together; in-flight retries re-sign with the new key.
- Losing `TOKEN_ENC_KEY` means every seller re-enters their bot token.
