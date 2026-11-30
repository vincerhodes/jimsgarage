# 10 — Bean Depth + Brew Params

> Status: Approved (user picked this as next feature, 2026-07-25)
> Date: 2026-07-25
> Objective: Add packaging fields to Bean (process, tasting notes, roast level, altitude) and brew-parameter fields to BrewLog (dose, yield, brew time). Extracted from `08-coffee-gear.md` Phase 1.

## Context

- Speciality bean bags print process (washed/natural/honey/anaerobic) and tasting notes; crema's `Bean` model has neither.
- Roadmap B2 (`07-improvements-roadmap.md:33`) already proposed dose/yield/time on `BrewLog` — folded in here.
- All changes are additive optional columns — zero risk to existing rows.
- Concurrent split (`09-app-split.md`): this feature touches ONLY coffee-domain files. No Nav/middleware/layout changes. No new pages — new fields appear inside existing forms/cards, so no Nav coordination needed.
- Gear catalog deferred: crema-api (`planning/crema-api/`) will own equipment/variety reference data. No catalog work in crema.

## Scope

### Schema (`apps/crema/prisma/schema.prisma`)

- `Bean` += `process String?`, `tastingNotes String?`, `roastLevel String?`, `altitude String?`
- `BrewLog` += `doseG Float?`, `yieldG Float?`, `brewTimeSec Int?`
- Migration: `npx prisma migrate dev --name bean_depth_brew_params` from `apps/crema`
- All optional; no backfill; no changes to other models

### Files to change (coffee-domain only)

- `apps/crema/components/BeanForm.tsx` — add inputs: process (text, placeholder "Washed / Natural / Honey"), tastingNotes (text, placeholder "as printed on bag, e.g. blueberry, jasmine, dark chocolate"), roastLevel (native select: Light / Medium-Light / Medium / Medium-Dark / Dark, empty allowed), altitude (text, e.g. "1800–2100 masl"). Both add + edit modes.
- `apps/crema/app/api/beans/route.ts` — extend zod `createSchema` (:5-12) with the 4 optional fields
- `apps/crema/app/api/beans/[id]/route.ts` — extend PATCH zod schema likewise
- `apps/crema/components/BeanCard.tsx` — render process + tastingNotes (+ roastLevel/altitude if present) in existing card style
- `apps/crema/components/BrewLogForm.tsx` — add dose (g), yield (g), time (s) numeric inputs (step 0.1 for g; int seconds)
- `apps/crema/components/BrewLogTable.tsx` — new columns dose/yield/time; inline edit inputs
- `apps/crema/app/api/beans/[id]/brews/route.ts` — extend POST zod (:5-13) with doseG/yieldG/brewTimeSec (coerced numbers, optional, positive)
- `apps/crema/app/api/beans/[id]/brews/[brewId]/route.ts` — extend PATCH zod likewise
- `apps/crema/app/coffee/[beanId]/page.tsx` — ONLY if bean detail header shows bean fields: add process/tastingNotes there (match existing rendering; skip if card-only)

### Explicitly out of scope

- No Grinder/Equipment/catalog work (deferred to crema-api; see `08-coffee-gear.md`)
- No dial-in rekey (comes with Grinder entity later)
- No new pages, no Nav changes, no shared-file changes
- No ratio computation, no validation coupling (e.g. yield>dose warnings) — raw optional fields only

## Acceptance criteria

- `cd apps/crema && npx prisma migrate dev --name bean_depth_brew_params` clean; `npx prisma generate` run
- Add bean with process + tasting notes → both visible on bean card after refresh
- Edit bean → new fields pre-populate and save
- Log brew with dose 18, yield 36, time 28 → row shows `18g / 36g / 28s`; edit round-trips
- Old beans/brews render unchanged (nulls render as blank/em-dash, no layout breakage)
- `cd apps/crema && npm run build` exits 0
- Branch: `feat/coffee-bean-depth`; no commit without user approval
