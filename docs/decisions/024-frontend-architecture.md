# 024. Frontend: Next.js App Router, typed API client with a mock mode
Status: Proposed · Date: 2026-12-22
## Context
The backend does not exist yet; the frontend should be demonstrable now and swap to the real API without rewrites.
## Options
1. Build UI against hard-coded data. 2. A typed API client behind an interface with two implementations: mock (in memory, localStorage) and http. 3. Wait for the backend.
## Decision
Option 2. Next.js (App Router), TypeScript strict, Tailwind CSS, no UI library at first. `NEXT_PUBLIC_API_MODE=mock|http` picks the client. In http mode the browser calls `/api/*`, which Next rewrites to the Rust backend so cookies are first-party and CORS is not needed (ADR 020). Route protection by a session check in a layout. The create-bot form is driven by the bot type descriptor (ADR 019). Components stay small: pages, `components/`, `lib/api/`.
## Reason and trade-offs
Contract-first: the interface in `lib/api/types.ts` is the draft of the OpenAPI contract. Cost: the mock must be kept in step with the backend until it exists.
