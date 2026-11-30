# crema — Master Plan

> Status: Rounds 1–3 complete (Phases 1–10 shipped). Next: `08-coffee-gear.md` (Planning — awaiting review). See also `07-improvements-roadmap.md` (Round B items B1/B2 absorbed into `08-coffee-gear.md`).
> Date: 2026-07-19
> Objective: Add a new app `apps/crema` to the jimfolio monorepo with two features — an AI Recipe Generator (OpenRouter) and a Coffee Tracker (beans + brew logs) — backed by Prisma + SQLite on the VPS.
>
> Round 2 objective: two recipe generation modes (dish idea → recipe + shopping list auto-ticked against a persistent pantry; ingredients-on-hand) and coffee grind dial-in (structured grind fields + per-bean/method best-grind summary).

## Locked Decisions

- New standalone app `apps/crema` (Next.js 16, React 19, Tailwind 3), matching the existing monorepo pattern (wesplit, standash, etc.)
- Served at `jimfolio.space/crema` via nginx `location /crema` block, own port, pm2 entry in `ecosystem.config.js`
- ASSUMPTION: port **3113** (highest in use is 3112 toboggan-run) — confirm before deploy
- Prisma + SQLite, db file at `apps/crema/prisma/crema.db`
- Recipe input UX: structured fields (ingredients on hand, cuisine, max time, servings) + optional free-text box
- Model selection: dropdown in the prompt form, options from `apps/crema/lib/models.ts` allowlist (gemini-2.5-flash-lite, deepseek-v4, gpt-5-mini [default], gemini-2.5-flash, claude-haiku-4.5); validated server-side; `OPENROUTER_MODEL` env overrides the default
- Recipes saved explicitly via Save button (no auto-save)
- Coffee: split `origin` + `variety` fields; brew method = predefined dropdown backed by a `BrewMethod` table; rating = 1–5 stars; bean age derived, never stored

## Phases

### Phase 1 — App scaffold + database
**Why first:** everything else depends on the app skeleton, Prisma client, and deploy plumbing existing.
**Deliverables:**
- `apps/crema/package.json`, `next.config.ts` (with `basePath: "/crema"`), `tsconfig.json`, `tailwind.config.js`, `postcss.config.mjs`, `app/layout.tsx`, `app/page.tsx`
- `apps/crema/prisma/schema.prisma` — all models: `Recipe`, `Bean`, `BrewLog`, `BrewMethod`
- `apps/crema/prisma/seed.ts` — seed `BrewMethod` rows (e.g. "Espresso — Lelit Bianca", "V60 pour-over")
- `apps/crema/.env.local` — `OPENROUTER_API_KEY`, `OPENROUTER_MODEL`, `DATABASE_URL="file:./crema.db"` (key placeholder; user fills in)
**Acceptance criteria:**
- `cd apps/crema && npx prisma migrate dev --name init` runs clean
- `npm run dev` in `apps/crema` serves a page on its port
- Seed script populates `BrewMethod` (verify with `npx prisma studio` or sqlite3 query)

### Phase 2 — Feature 1: Recipe Generator
**Why second:** self-contained; only needs Phase 1.
**Deliverables:** see `01-recipe-generator.md`
**Acceptance criteria:** see `01-recipe-generator.md`

### Phase 3 — Feature 2: Coffee Tracker
**Why third:** independent of Feature 1, shares Phase 1 schema.
**Deliverables:** see `02-coffee-tracker.md`
**Acceptance criteria:** see `02-coffee-tracker.md`

### Phase 4 — VPS deploy plumbing
**Why last:** app must build green locally first.
**Deliverables:**
- `deploy/nginx.conf` — new `location /crema` block proxying to `127.0.0.1:3113`
- `ecosystem.config.js` — new `crema` pm2 app entry
- `apps/crema/package.json` — `start` script on port 3113
- Root `package.json` — optional `dev:crema` / `start:crema` scripts
**Acceptance criteria:**
- `npm run build` succeeds in `apps/crema`
- After VPS sync: `curl -I https://jimfolio.space/crema` returns 200
- `pm2 status` shows `crema` online

## Constraints (what NOT to do)

- Do not modify any other app in `apps/`
- Do not add a global state library (zustand/redux) — local React state + server components only
- Do not store bean age in the DB — always derive it
- Do not auto-save generated recipes
- No imperial units anywhere in recipe output or validation
- Do not commit `.env.local` or `prisma/crema.db`

## Round 2 — Locked Decisions

- Persistent `PantryItem` model + `/pantry` page; powers recipe mode 1 (shopping list auto-tick) and can feed mode 2 (ingredients on hand)
- Shopping-list "have it" status is **computed at render time** against the current pantry — NOT stored on the recipe. No change to the saved-recipe JSON schema; old saved recipes keep working and ticks stay current as the pantry changes
- Pantry matching is server/client string normalization (lowercase, trim, singular-ish substring either direction) — no LLM involvement in matching
- BrewLog gains structured grind fields: `grinder` (text, datalist of previously used grinders) + `grindSetting` (float, e.g. clicks). Legacy free-text `grindSize` column kept for old rows, dropped from the form
- Dial-in summary: per bean + brew method, show the highest-rated brew's grind setting and bean age at brew (tie → most recent)

## Round 2 — Phases

### Phase 5 — Pantry
**Why first:** both recipe modes and the shopping-list auto-tick depend on it.
**Deliverables:** see `03-pantry.md`
**Acceptance criteria:** see `03-pantry.md`

### Phase 6 — Recipe modes + shopping list
**Why second:** needs the pantry from Phase 5.
**Deliverables:** see `04-recipe-modes.md`
**Acceptance criteria:** see `04-recipe-modes.md`

### Phase 7 — Coffee grind dial-in
**Why third:** independent of Phases 5–6; touches only coffee files.
**Deliverables:** see `05-grind-dialin.md`
**Acceptance criteria:** see `05-grind-dialin.md`

## Round 2 — Constraints (what NOT to do)

- Do not change the saved-recipe JSON schema (`Recipe.ingredients`/`steps` stay as-is)
- Do not delete or migrate legacy `BrewLog.grindSize` data
- Do not involve the LLM in pantry matching
- All Round 1 constraints still apply

## Document Index

| File | Purpose |
|---|---|
| `00-master-plan.md` | Phases, decisions, constraints |
| `01-recipe-generator.md` | Feature 1: schema, API, UI, prompt contract |
| `02-coffee-tracker.md` | Feature 2: schema, API, UI |
| `03-pantry.md` | Phase 5: PantryItem model, API, /pantry page |
| `04-recipe-modes.md` | Phase 6: idea vs ingredients modes, shopping list auto-tick |
| `05-grind-dialin.md` | Phase 7: structured grind fields + dial-in summary |
| `06-ui-polish.md` | Round 3, Phases 8–10: bean archive view + search, visual identity + loaders, functionality sweep |
| `07-improvements-roadmap.md` | Improvement rounds A–D (B1/B2 absorbed into `08-coffee-gear.md`) |
| `08-coffee-gear.md` | Bean depth (process/tasting notes), Grinder + Equipment entities, seeded gear catalog |
