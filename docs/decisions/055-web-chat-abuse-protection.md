# 055. Abuse protection for the public chat endpoints
Status: Accepted · Date: 2026-12-26 · Builds on [025](025-redis-deferred-postgres-queue.md)
## Context
These endpoints are public and every accepted message can cost an n8n run and, later, an LLM call. A flood against one shop must not exhaust the box, the Neon free tier or other shops.
## Options
1. Rely on Cloudflare only. Not shop-aware, and the origin is reachable by anything holding the tunnel hostname.
2. In-memory limiters in the backend (as for login, ADR 025), plus hard size caps and queue caps, plus Cloudflare rules at the edge as a second layer.
3. Redis-based limiter. Deferred by 025.
## Decision
Option 2. Limits, all per process and configurable constants in `limits.rs`:
- body at most 4 KB; text at most 1,000 characters, non-empty after trim;
- new sessions: 10 per hour per client IP, 300 per hour per shop;
- messages: 15 per minute per session, 60 per minute per IP, 600 per hour per shop;
- polls: 40 per minute per session;
- at most 5 visitor messages without a reply per session, and at most 200 pending web events per shop;
- the config endpoint counts toward a 120 per minute per IP limit.
Client IP comes from `CF-Connecting-IP` (header name configurable by `CLIENT_IP_HEADER`), because the origin is only reachable through the Cloudflare Tunnel (039); with no header the request falls into one shared "unknown" bucket, which is strict and safe. Limiter maps are bounded and swept, so a flood of random keys cannot grow memory without limit. Over-limit requests get 429 with `Retry-After`. The widget shows a polite wait message and never retries in a tight loop. A shop-wide cap that is hit returns 503 "busy" rather than letting one shop's flood starve the dispatcher.
## Reason and trade-offs
Free, shop-aware, no new infrastructure. Limits reset on a backend restart and are not shared between instances; there is one instance (034), and 025 names the Postgres or Redis exit. A determined distributed attacker can still fill a shop's hourly cap and deny that shop's visitors; that is contained to the shop and visible in logs, and Cloudflare rate-limit rules on `/web/v1/` are the documented next step. Messages are plain text, escaped by the widget with `textContent`, so there is no HTML injection path.
