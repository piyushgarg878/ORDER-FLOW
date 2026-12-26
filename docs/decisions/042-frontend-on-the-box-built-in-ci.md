# 042. Frontend runs on the EC2 box from a CI-built image
Status: Accepted · Date: 2026-12-26 · Supersedes the frontend part of 026, amends 035
## Context
ADR 026 planned the frontend on a managed host, but in practice it already ran on this box (built by hand from a git checkout, mock mode, 512 MB limit) and nobody had set up a managed host. The box has about 1.9 GB RAM; building Next.js on it is slow and risks starving n8n and the backend. Piyush chose to keep it on the box.
## Options
1. Keep building on the box (`docker compose up -d --build frontend`). No registry, but heavy builds on a small host, nothing traceable to a commit, no rollback.
2. Move to a managed host (Vercel, Cloudflare Pages). Cheap and fast, but a second platform and, for Vercel, a commercial-use plan decision (026).
3. Build the image in CI, push to GHCR, deploy it with the same SSM script, health check and rollback as the backend.
## Decision
Option 3. `frontend/Dockerfile` builds Next.js standalone output; `images.yml` builds `order-flow-frontend:<sha>` with `NEXT_PUBLIC_API_MODE=http` and `BACKEND_URL=https://api.eightbytes.space`; the deploy job runs backend first, then frontend, each with health check and rollback. The old on-box-build service is removed from the main compose file by the `retire-old-frontend` server task.
## Reason and trade-offs
No builds on the box, exact version per commit, rollback by SHA. Cost: Next.js bakes the API mode and backend URL into the image, so this image is specific to the dev environment; production will need its own build arguments (a second build, or a runtime-config change to the app). The frontend uses about 100 to 200 MB of RAM on the box. Revisit managed hosting if the box runs short of memory or traffic grows.
