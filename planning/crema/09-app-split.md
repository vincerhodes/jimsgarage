# 09 — App Split: Extract Pantry/Recipe into apps/pantry

> Status: Planning
> Date: 2026-07-25
> Objective: Move the pantry + recipe-generator domain out of `apps/crema` into a new standalone app `apps/pantry`, leaving `apps/crema` as a pure coffee tracker.

## Context

Crema currently hosts two unrelated domains in one Next.js app + one SQLite DB:

- **Coffee (stays):** `Bean`, `BrewMethod`, `BrewLog` — tracker at `/coffee`.
- **Pantry/recipes (moves):** `Recipe`, `PantryItem` — generator at `/`, saved at `/saved`, pantry at `/pantry`.

Both domains share: auth gate (`middleware.ts`, `lib/auth.ts`, login pages), `lib/db.ts`, `lib/api-base.ts`, `lib/rate-limit.ts`, layout/globals/Nav/Skeleton. Shared code is **copied** into the new app (monorepo apps are standalone, each with own `package-lock.json` — no shared package extraction in this phase).

## Current state (verified 2026-07-25)

- `apps/crema` Next.js 16.2.0, React 19, Prisma 5.22 + libsql adapter, port 3113, basePath `/crema` locally / `""` on Vercel (`apps/crema/lib/auth.ts`).
- Prisma schema: `apps/crema/prisma/schema.prisma` — 5 models (Recipe, Bean, BrewMethod, PantryItem, BrewLog).
- Files to move (verified by directory listing):
  - Routes: `app/api/recipes/**`, `app/api/pantry/**`, `app/api/generate/route.ts`
  - Pages: `app/pantry/**`, `app/saved/**`, `app/page.tsx` (generator home)
  - Components: `Generator.tsx`, `PromptForm.tsx`, `PantryForm.tsx`, `PantryList.tsx`, `IngredientList.tsx`, `RecipeView.tsx`, `SaveButton.tsx`, `DeleteRecipeButton.tsx`, `EditRecipeForm.tsx`, `StepGuide.tsx`
  - Lib: `lib/recipe-schema.ts`, `lib/pantry-match.ts`, `lib/openrouter.ts`
- Files that stay: `app/coffee/**`, `app/api/beans/**`, `app/api/brew-methods/**`, all `Bean*.tsx`/`BrewLog*.tsx`/`DialInSummary.tsx` components, `lib/coffee.ts`.
- `components/ArchiveToggle.tsx` — CHECK at execution: used by saved-recipes or beans? Move or keep accordingly (grep imports).
- Port assignments in monorepo: 3113 = crema; **3114 assigned to pantry** (next free, verified against all apps/*/package.json).

## Constraints

- No data loss: existing `Recipe` + `PantryItem` rows must be copied to the pantry app's DB before crema's schema drops those models.
- Keep both apps deployable independently; crema keeps its existing Vercel project (`prj_H6Xtl4MRmFMPrDpiSs6ShVLQAUUr`, manual `npx vercel deploy` — no git link).
- No refactor beyond the split. Copy code as-is; only fix import paths, Nav sections, and env names.
- `OPENROUTER_API_KEY` moves to the pantry app (only recipe generation uses it — verify with grep; remove from crema env if unused after split).

## Phases

### Phase 1 — Scaffold apps/pantry
**Deliverables:**
- `apps/pantry/package.json` — name `@jimfolio/pantry`, scripts copied from crema with port `3114` (dev + start), same dependency versions as crema (`next@16.2.0`, `react@19.2.0`, prisma stack, `zod`, `tsx`)
- Copied infra files: `next.config.ts`, `tsconfig.json`, `eslint.config.mjs`, `postcss.config.mjs`, `tailwind.config.js`, `middleware.ts`
- Copied shared code: `lib/auth.ts`, `lib/db.ts`, `lib/api-base.ts`, `lib/rate-limit.ts`, `app/layout.tsx`, `app/globals.css`, `app/loading.tsx`, `app/login/page.tsx`, `components/LoginForm.tsx`, `components/Nav.tsx`, `components/Skeleton.tsx`
- `apps/pantry/prisma/schema.prisma` — ONLY `Recipe` + `PantryItem` models, same datasource/generator blocks
- `apps/pantry/prisma/seed.ts` — copy from crema if it seeds pantry data; strip anything coffee-related
- `lib/auth.ts` edit: `BASE_PATH` local value `/crema` → `/pantry`
**Acceptance criteria:**
- `cd apps/pantry && npm install && npx prisma generate && npm run build` exits 0
- `npm run dev` serves login page at `http://localhost:3114/pantry/login` (or `/login` when gate disabled)

### Phase 2 — Migrate data
**Deliverables:**
- `apps/pantry/.env` with own `DATABASE_URL` (new sqlite file, e.g. `file:./dev.db` under apps/pantry/prisma)
- `scripts/migrate-crema-to-pantry.mjs` (repo `scripts/` or `apps/pantry/scripts/`) — reads crema sqlite, inserts all `Recipe` + `PantryItem` rows into pantry sqlite (preserve IDs, createdAt)
**Acceptance criteria:**
- Row counts match: query both DBs (`sqlite3 <db> 'select count(*) from Recipe'`) — pantry count == old crema count
- Spot-check one recipe row: identical `id`, `title`, `ingredients` JSON

### Phase 3 — Move routes, pages, components
**Deliverables:**
- All "Files to move" listed above copied into `apps/pantry` (same relative paths)
- `apps/pantry/components/Nav.tsx` — SECTIONS = Generator `/`, Saved `/saved`, Pantry `/pantry` (drop Coffee entry; basePath strip regex `/^\/crema/` → `/^\/pantry/`)
- Fix any `@/lib/...` imports that referenced crema-only modules
**Acceptance criteria:**
- `cd apps/pantry && npm run build` exits 0
- Manual smoke: generator renders at `/pantry`, saved list shows migrated recipes, pantry list shows migrated items (gate disabled locally)

### Phase 4 — Strip crema to coffee-only
**Deliverables:**
- Delete from `apps/crema`: all files listed in "Files to move" (routes, pages, components, lib)
- `apps/crema/prisma/schema.prisma` — remove `Recipe` + `PantryItem` models
- `apps/crema/app/page.tsx` — replace generator home with redirect to `/coffee` (`import { redirect } from "next/navigation"`)
- `apps/crema/components/Nav.tsx` — SECTIONS = Coffee only (keep Logout button logic)
- `apps/crema/prisma/seed.ts` — strip pantry/recipe seeds if present
- New prisma migration in crema dropping the two tables (run AFTER Phase 2 verified)
**Acceptance criteria:**
- `cd apps/crema && npm run build` exits 0
- `grep -ri "pantry\|recipe" apps/crema/app apps/crema/lib apps/crema/components` returns no domain references (Nav labels, imports)
- Crema coffee flows still work: `/coffee` loads, bean detail + brew log create work

### Phase 5 — Deploy
**Deliverables:**
- New Vercel project for pantry (API or `npx vercel link` in apps/pantry), env vars: `DATABASE_URL` (prod DB — decide Turso/libsql vs sqlite-file pattern matching crema prod), `PANTRY_PASSWORD` (or shared `CREMA_PASSWORD` — OPEN), `OPENROUTER_API_KEY`
- Cloudflare CNAME `pantry.jimfolio.space` → `cname.vercel-dns.com` (`proxied: false`, zone `jimfolio.space` = `6cbc3b23af4420f19cbfc002b620145c`)
- Production data migration for Recipe/PantryItem rows (same script, prod DB URLs)
- Remove `OPENROUTER_API_KEY` from crema Vercel env if unused
- Redeploy crema
**Acceptance criteria:**
- `curl -x http://127.0.0.1:7897 "https://api.hackertarget.com/httpheaders/?q=pantry.jimfolio.space"` returns 200 (or redirect to /login with gate on)
- Saved recipes visible on prod pantry; crema.jimfolio.space coffee flows unaffected

## Open Questions

- OPEN: Pantry auth — own `PANTRY_PASSWORD` env or reuse `CREMA_PASSWORD`? (`lib/auth.ts` reads which env var? — check at execution; mirror the pattern.)
- OPEN: Prod DB for pantry — match whatever crema prod uses (check crema Vercel env `DATABASE_URL`; likely Turso).
- OPEN: Keep recipes' `prompt`/`model` (OpenRouter provenance) — assumed yes, data copied verbatim.
- ASSUMPTION: Code duplication (auth/db/Nav) acceptable now; a `packages/shared` extraction is a future phase, not this one.
- ASSUMPTION: `ArchiveToggle.tsx` belongs to one domain — resolve by grep before Phase 3.
