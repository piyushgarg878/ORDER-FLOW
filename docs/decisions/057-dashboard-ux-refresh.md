# 057. Dashboard UX refresh: tabs per bot, no placeholder stats, designed states
Status: Accepted · Date: 2026-12-26 · Builds on [0002](0002-frontend-design-system.md), [024](024-frontend-architecture.md)
## Context
Piyush found the dashboard still did not look good. Review of the screens showed the visual language was sound but the UX was weak: the bots home led with four KPI tiles that were all zeros, the bot page was a single flat card flow with no place for a second channel (web chat), and loading, empty and error states were bare text.
## Options
1. Restyle everything (new palette and layout). Replaces a design Piyush approved, with no evidence the palette was the problem.
2. Keep the ink green and saffron tokens; fix information architecture and states.
## Decision
Option 2. Bots home becomes a calm list of cards with one summary line ("1 live · 1 needs setup") and an inline setup prompt per bot; the KPI tiles and the "needs you" side panel are removed, since they showed no real data. The bot page gets tabs: Overview (channels and their state), Telegram, Web chat. Every data screen has a skeleton for loading, an empty state, and an error state with a retry button (`components/ui.tsx`). A skip link and tab roles are added for keyboard and screen reader use.
## Reason and trade-offs
Lower risk and faster than a restyle, and the tab layout scales to more channels (WhatsApp later) without redesign. Tabs are client state (`?tab=` is read once on load), not routes, to keep the app small. If the look still feels wrong after this, a restyle is a separate, token-only change because colours live in CSS variables.
