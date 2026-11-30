# 11 — Grinders Entity

> Status: Approved (goal-mode, 2026-07-25)
> Date: 2026-07-25
> Objective: Personal grinder entity with manufacturer/model/type, selectable via dropdown in the brew form, backfilled from legacy free-text `BrewLog.grinder`. Replaces `08-coffee-gear.md` Phase 3 — **no gear catalog** (deferred to crema-api; personal gear uses manual fields only).

## Context

- `BrewLog.grinder` is free text + datalist (`components/BrewLogForm.tsx`, `components/BrewLogTable.tsx`). Legacy column stays forever (same rule as `grindSize`).
- Dial-in rekey by (method, grinder) is NOT in this doc — comes in `12-equipment-dialin.md` after Equipment exists.
- Catalog link (`gearModelId`) omitted entirely; when crema-api ships, a nullable `catalogModelId String?` can be added later without rework.
- Bean-depth (10) shipped: PR #11 merged, Turso columns applied manually (no `_prisma_migrations` table on Turso — raw SQL via `turso db shell crema < migration.sql`).

## Schema (`apps/crema/prisma/schema.prisma`)

```prisma
model Grinder {
  id           String    @id @default(cuid())
  manufacturer String?
  model        String?
  type         String?   // FLAT_BURR | CONICAL_BURR | BLADE | OTHER (zod enum)
  notes        String?
  archived     Boolean   @default(false)
  createdAt    DateTime  @default(now())
  brews        BrewLog[]
}
```

- `BrewLog` += `grinderId String?` + relation `grinder Grinder? @relation(fields: [grinderId], references: [id])`
- Legacy `grinder String?` column untouched
- Migration: `npx prisma migrate dev --name grinders`
- Display name helper: `manufacturer + " " + model`, trimmed, fallback "Unnamed grinder" — put in `lib/coffee.ts` if one doesn't exist

## Files (coffee-domain only)

- `apps/crema/app/api/grinders/route.ts` — GET (all, active first), POST (zod: manufacturer/model/notes optional trimmed strings, type optional enum)
- `apps/crema/app/api/grinders/[id]/route.ts` — PATCH (same schema + archived), DELETE only when zero brews reference it (else 409 → client archives instead)
- `apps/crema/app/coffee/gear/page.tsx` — grinder management: list (active + archived), add form, edit inline, archive toggle. Follow existing `/coffee` page patterns (server component fetch + client form components)
- `apps/crema/components/GrinderForm.tsx` — add/edit (manufacturer, model, type native `<select className="input">` with empty option, notes)
- `apps/crema/app/coffee/page.tsx` — add a "Gear" link/button to `/coffee/gear` (this file is allowed; Nav.tsx is NOT)
- `apps/crema/components/BrewLogForm.tsx` — replace grinder `<input list>` + `<datalist>` with `<select>` of active grinders (empty = none); keep showing nothing for legacy
- `apps/crema/components/BrewLogTable.tsx` — grinder column shows linked grinder display name, else legacy `grinder` text; inline edit uses the same `<select>`
- `apps/crema/app/api/beans/[id]/brews/route.ts` + `.../brews/[brewId]/route.ts` — zod += `grinderId` optional nullable; validate grinder exists on POST (match existing methodId validation pattern)
- `apps/crema/prisma/backfill-grinders.ts` — distinct non-null legacy `BrewLog.grinder` strings → create `Grinder { model: <string>, type: null }` (skip if a grinder with same model already exists), set `grinderId` on those brews. Idempotent. Run locally + against Turso via `DATABASE_URL`/libsql (match how `lib/db.ts` connects, or plain SQL via turso shell)

## Acceptance criteria

- Migration `grinders` clean; `npx prisma generate` run
- CRUD: add grinder (Timemore / Sculptor 078s / FLAT_BURR) via `/coffee/gear`; edit; archive → hidden from brew dropdown, still shown on old brews
- Brew form + table edit show grinder dropdown; new brew stores `grinderId`; table shows display name
- Old brews with legacy text: backfill links them; table shows the backfilled grinder name; legacy column data untouched
- Grinder with brews cannot be hard-deleted (409), archive works
- `cd apps/crema && npm run build` exits 0
- Branch `feat/coffee-grinders`, PR, merge, Turso apply + Vercel deploy (same procedure as bean-depth)
