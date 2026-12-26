# 056. Widget is one dependency-free script served by the backend
Status: Accepted · Date: 2026-12-26
## Context
Sellers paste one snippet into any site (Shopify, WordPress, plain HTML). The page must not be affected by the host site's CSS or scripts.
## Options
1. A React component in the Next.js app, embedded through an iframe. Heavier, needs the frontend host up and a build.
2. A single vanilla JS file with Shadow DOM, served by the Rust backend with `include_str!`.
3. A third-party chat widget. Cost, data leaves our control.
## Decision
Option 2. `GET /web/v1/widget.js` (cached 1 hour, `nosniff`) reads `data-key` from its own script tag and mounts a floating launcher in a closed-style Shadow DOM. The hosted chat page is a minimal HTML shell that loads the same script in full-page mode. No build step, no npm, no iframe. All text is set with `textContent`.
## Reason and trade-offs
Zero cost, one artifact to version with the backend, small (about 6 KB). Styling options are limited to the shop settings (title, greeting, colour) for now. Because the script is served from the API host, a backend outage also removes the widget from shop sites; the script fails silently so the host page is never broken.
