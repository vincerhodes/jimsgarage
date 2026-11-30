# Phase 8–10 — Round 3: coffee archive/search + UI polish + functionality sweep

> Objective: fix archived-bean visibility, add bean search, give the app a classy visual identity with loading states, and verify everything end-to-end.

## Phase 8 — Coffee: archive view + bean search

**Why first:** real missing functionality, independent of styling.

- `apps/crema/app/coffee/page.tsx`
  - Show **Active / Archived tabs** (query param `?view=archived`, server-side filter on `Bean.archived`). Archived list keeps the same `BeanCard` rendering (plus a subtle "Archived" badge); bean detail pages remain reachable — archive is a filter, not a wall.
  - **Search box** filtering beans by name/roaster/origin: server-side via `?q=` (Prisma `contains`, case-insensitive) so it works without JS; keeps tab state in the URL. Form GETs to `/coffee` — no new API route.
- `apps/crema/components/BeanSearch.tsx` — small client component for the search input (submits on Enter/button; plain GET form).

**Acceptance criteria:**
- Archive a bean → it disappears from Active, appears under `?view=archived`; its detail page still loads; unarchive returns it
- `GET /coffee?q=<substr>` matches name, roaster, origin (case-insensitive); empty query = full list; search + archived view compose
- `npm run build` green

## Phase 9 — Visual identity + loading states

**Why second:** touches nearly every file; easier after functionality is stable.

Design direction (classy coffee-house, Tailwind 3, **no new dependencies**):
- **Fonts:** `next/font/google` (built into Next) — Fraunces (serif display) for headings/wordmark, Inter for body
- **Palette:** warm cream page background (`#faf8f5`), espresso-brown ink text, soft cards (white, `rounded-xl`, hairline border, subtle shadow)
- **Per-page personality** via a section accent color used on headings, active nav, primary buttons:
  - Generator — terracotta (`#c2571f`-ish), kitchen warmth
  - Saved — muted green (recipe box)
  - Pantry — olive
  - Coffee — deep espresso brown
- **Nav:** wordmark "crema" in Fraunces, active-section underline in the section accent
- **Controls:** one shared class set in `globals.css` (`@layer components`: `.btn`, `.input`, `.card`) so forms stop re-implementing styles; keep existing markup structure, swap class names
- **Loading states:**
  - Route-level `loading.tsx` skeletons for `/`, `/saved`, `/saved/[id]`, `/pantry`, `/coffee`, `/coffee/[beanId]` (simple pulse blocks matching each layout)
  - Client-side pending: all form submit buttons disable + show "Saving…"/"Adding…" while the fetch is in flight; PromptForm generation gets a proper spinner + elapsed hint ("this can take ~20s"); delete buttons show pending state
- Small print: empty states get a friendly line + icon-ish glyph (e.g. "No beans yet — add your first bag"); ratings render as filled/empty stars; bean age shown as a chip

**Deliverables:** `app/globals.css`, `app/layout.tsx`, `app/loading.tsx` + per-segment `loading.tsx`, `components/Skeleton.tsx`, class swaps across `components/*.tsx` and pages, `tailwind.config.js` (font families, accent colors)

**Acceptance criteria:**
- Every page renders with the new theme; nav shows active section
- Throttling network (or artificial delay) shows skeletons on navigation and pending states on all submits
- No new dependencies; `npm run build` green

## Phase 10 — Functionality sweep

**Why last:** catch regressions from Phase 9 markup changes.

Against local dev server (local sqlite, `TURSO_*` unset):
- Pantry: add (incl. duplicate → friendly error), delete
- Generator: both modes' validation paths; pantry checkbox payload; tick/shopping-list logic on a saved recipe
- Recipes: save → list → detail
- Coffee: bean CRUD incl. archive toggle both directions, brew log add (grinder datalist, grind setting, rating), dial-in card, legacy grindSize row
- Search + archived view from Phase 8
- `npm run build` green at the end

**Acceptance criteria:** every flow above exercised via curl/HTML inspection; anything broken is fixed and re-verified.

## Constraints

- No new npm dependencies (next/font is built-in)
- No schema changes
- Don't touch other apps; `planning/` stays uncommitted (gitignored)
- Match existing code patterns (server components + route handlers, no state libs)
