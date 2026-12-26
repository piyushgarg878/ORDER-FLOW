# 039. Backend public hostname: api.eightbytes.space
Status: Accepted · Date: 2026-12-26
## Context
Telegram must reach the backend over HTTPS, and the frontend proxies `/api` to it. ADR 026 only said "its own subdomain". The server already publishes `n8n.` and `agentflow.` hostnames through the Cloudflare Tunnel.
## Options
1. `api.eightbytes.space`, another tunnel route to `localhost:8080`. Same pattern as the other hosts, no open ports, free TLS.
2. A path on the n8n or frontend host. Mixes services and complicates routing and cookies.
3. A new domain. Cost for no benefit now.
## Decision
Option 1. `PUBLIC_BASE_URL=https://api.eightbytes.space`; add the ingress entry and DNS route as in `docs/cicd.md`.
## Reason and trade-offs
Consistent with the existing hosts and keeps services separate. Move to a product domain later by changing the tunnel route and `PUBLIC_BASE_URL` (Telegram webhooks must then be re-registered).
