# 059. Visual style: light neutral with indigo accent (supersedes the colour part of 0002)
Status: Accepted · Date: 2026-12-26 · Supersedes the palette and fonts in [0002](0002-frontend-design-system.md); layout decisions in [057](057-dashboard-ux-refresh.md) stand
## Context
After the UX refresh (PR 32, option "refine current look") Piyush chose "New visual style" on the direction card: the ink green and saffron look was still not what he wanted.
## Options
1. Keep green and saffron.
2. Light neutral surfaces, near-black text, one indigo accent, light sidebar, small radii, Inter only.
3. Dark-first style.
## Decision
Option 2. Done as a token change (CSS variables in `globals.css`, light and dark sets) plus shape tweaks (10 to 14 px radii, flat buttons, hairline borders, no heavy shadows). The former "ink" tokens now mean the tinted panel colour, so the sidebar and login panel work unchanged; hard-coded white overlays became `--ov` tokens so both themes work. Bricolage Grotesque is dropped; one font (Inter, plus Noto Sans Devanagari for Hindi) means one font request.
## Reason and trade-offs
Quiet surfaces keep attention on the forms and status chips that matter, and indigo is distinct from the green and orange status colours, so state colours stay readable. Cost: less brand personality than saffron; it can be tuned by editing two variables (`--ac`, `--pb`). Contrast was checked by eye in light and dark, not with a tool.
