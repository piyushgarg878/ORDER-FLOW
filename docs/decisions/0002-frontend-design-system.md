# 0002: Frontend design system, language and theme handling

Status: accepted (2026-12-22)

## Context
Piyush approved the redesigned dashboard: deep ink green panels, saffron accent, warm paper background, English and Hindi, light and dark. The first version (plain teal) was rejected. The frontend is Next.js (App Router) with Tailwind and a mock API mode that must keep working.

## Options
1. Tailwind utilities only, with a custom theme. Verbose; tokens spread across components.
2. CSS variables for tokens (light and dark sets) plus a few shared classes (`.btn`, `.card`, `.chip`, `.input`), and Tailwind for layout.
3. A component library (shadcn, MUI). Heavy for 4 screens and fights the custom look.

## Decision
Option 2. Tokens live in `frontend/src/app/globals.css` as CSS variables; `data-theme="dark"` on `<html>` swaps them. A tiny inline script sets the theme before first paint (no flash), defaulting to the OS preference.

Language: a small dictionary (`src/lib/i18n.ts`, en and hi) with a React context (`Prefs`), no i18n library. Choice is stored in localStorage (`of.lang`, `of.theme`). Fonts: Bricolage Grotesque (headings), Inter (body), Noto Sans Devanagari, via Google Fonts link.

Dashboard figures come only from data the API has (bots by status). Order counts, sales and the activity feed from the mockups are not built until an orders API exists, so the UI never shows invented numbers.

## Consequences
- Adding a language means adding one dictionary; `Record<Key, string>` makes a missing key a type error.
- Font loading depends on Google Fonts at runtime; fallbacks are system fonts. Self-hosting is a later option if that matters (cost: build-time download, no runtime dependency).
- Login has no sign-up tab or invite code yet, because the backend has no such endpoint.
