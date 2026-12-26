# 026. Hosting: frontend on a managed host, backend and n8n on the EC2 box
Status: Proposed, frontend part superseded by 042 · Date: 2026-12-22
## Context
The EC2 instance has 2 GB RAM and already needs n8n plus the Rust backend. Next.js server rendering adds more.
## Options
1. Everything on EC2 behind Caddy or nginx. 2. Frontend on Vercel, backend and n8n on EC2. 3. Frontend static export on S3/CloudFront.
## Decision
Option 2 to start. Vercel's free Hobby plan is for non-commercial use, so the frontend moves to a paid plan or to Cloudflare Pages or EC2 before real paying sellers. The backend sits behind a reverse proxy with TLS on its own subdomain; the frontend's `/api` rewrite targets it. Server changes follow the server README and changelog rule and are not part of this PR.
## Reason and trade-offs
Keeps RAM on EC2 for what must run there. Cost: two hosts, and a commercial-use plan decision later.
