# 058. Web chat settings screen in the dashboard
Status: Accepted · Date: 2026-12-26 · Builds on [052](052-web-chat-channel-and-transport.md), [053](053-public-shop-key-and-origin-allowlist.md)
## Context
The backend has `GET/POST/PATCH /bots/{id}/web` and `POST /bots/{id}/web/rotate-key`, but sellers had no screen for them.
## Decision
A "Web chat" tab on the bot page, using the existing endpoints only. Off state: one button to turn it on. On state: shareable chat link and embed snippet with copy buttons; allowed sites as removable chips, validated in the browser with the same rule as the server (https origin, or http for localhost); title, greeting and colour with a live preview; a "reset key" action behind a confirm. Saving is explicit (Save button, unsaved-changes hint), because changing allowed sites changes who can embed the chat. The server remains the authority on validation; its message is shown if it disagrees.
## Reason and trade-offs
Order of the page follows the seller's goal: share a link first (no website needed), embed second, tune looks last. Client-side validation only saves a round trip. The mock client implements the same four calls so the UI runs without a backend. Not built: QR code for the link and per-site embed checks, both easy follow-ups.
