# 045. Friendly API errors in the UI and one retry on Telegram calls
Status: Accepted · Date: 2026-12-26
## Context
During the first live link test the UI showed "Telegram is linked" and, under it, a raw Cloudflare "502 Bad gateway" HTML page. The backend log shows a 502 after 7.3 s one second before the successful link, so a first call failed upstream (a slow or failed hop to Telegram or through the Cloudflare proxy path) and the frontend printed the response body as the error.
## Options
1. Leave it; it is dev. Users would see markup on any proxy hiccup.
2. Show a friendly message in the frontend for anything that is not a short plain-text message from our own backend.
3. Option 2 plus one retry in the Telegram adapter on network failure or timeout.
## Decision
Option 3. The frontend client replaces HTML bodies, empty or long bodies and all 5xx with a short sentence (502/503/504 say the server is busy and to retry). Short 4xx text from our backend is kept, since it is written for the seller. The adapter retries a call once after 500 ms when the request itself fails (no HTTP answer). Telegram API errors (bad token and so on) are not retried.
## Consequences
Transient failures are mostly absorbed and the rest read well. A retried `sendMessage` could in rare cases duplicate a reply; judged better than losing one. Not fixed here: the frontend proxies to the backend through the public Cloudflare hostname, an extra hop that can itself 502. Calling the backend directly on the box is a possible follow-up.
