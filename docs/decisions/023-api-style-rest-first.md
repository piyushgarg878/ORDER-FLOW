# 023. API style: REST + JSON now, SSE/WebSocket later, gRPC not planned
Status: Proposed · Date: 2026-12-22
## Context
Piyush listed REST, WebSockets and gRPC. Each has a use, but adding all now is overbuilt.
## Options
1. REST only. 2. REST plus WebSockets for live updates. 3. gRPC between services as well.
## Decision
REST/JSON with an OpenAPI spec generated from Axum (`utoipa`); the frontend client types come from it. Live bot-link status uses polling in v1, then Server-Sent Events (simpler than WebSockets for one-way updates). WebSockets only if a two-way live feature (live chat view) appears. gRPC only if a separate high-throughput internal service appears; n8n calls plain HTTPS.
## Reason and trade-offs
Fewest moving parts and easy to debug. Cost: polling delay of about 2 seconds in v1, acceptable for a one-time link flow.
