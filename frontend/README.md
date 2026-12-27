# Order Flow frontend

Next.js (App Router) + TypeScript + Tailwind. Screens: login, bots dashboard, create bot (type chooser), bot page with the Telegram link flow. Design: `docs/platform-architecture.md` and ADRs 018-026 (PR #4).

## Run

```
cd frontend
npm install
npm run dev        # http://localhost:3000, mock mode, no backend needed
npm run build
```

Mock mode (default): any email plus a password of 8+ characters logs in; data lives in browser localStorage; the Telegram link simulates progress over about 12 seconds.

## Switch to the real backend

Copy `.env.example` to `.env.local`, set `NEXT_PUBLIC_API_MODE=http` and `BACKEND_URL`. The browser calls `/api/*`, which Next rewrites to the Rust backend (cookie sessions, ADR 020/024).

## Contract the backend must provide

`POST /auth/login`, `POST /auth/logout`, `GET /me` (401 if no session), `GET /bot-types`, `GET/POST /bots`, `GET /bots/{id}`, `POST /bots/{id}/telegram/link` (returns `deepLink`, `expiresAt`), `POST /bots/{id}/telegram/token`. Types: `src/lib/api/types.ts`.

## Layout

`src/app` pages · `src/components` shared UI · `src/lib/api` client interface, mock and http implementations.

## Design

Ink green and saffron on warm paper, English and Hindi, light and dark. Tokens are CSS variables in `src/app/globals.css`; copy is in `src/lib/i18n.ts`; language and theme toggles live in `src/components/Prefs.tsx`. Decisions: `docs/decisions/0001-product-name-order-flow.md` and `0002-frontend-design-system.md`.

## Shop screens
The bot page has tabs Overview, Orders, Catalog, Telegram and Web chat. Orders shows the shop's orders (filter by status, refresh every 15 s) with the owner pairing card on top; Catalog manages products and prices. Both work against the mock client and the real API. See ADR 076.
