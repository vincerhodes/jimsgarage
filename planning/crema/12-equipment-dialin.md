# 12 — Equipment Entity + Dial-in Rekey

> Status: Approved (goal-mode, 2026-07-25)
> Date: 2026-07-25
> Objective: Personal brew-equipment entity (espresso machines, brewers) mirroring Grinder, plus rekeying the dial-in summary by (method, grinder) — roadmap B1. Final piece of the revised `08-coffee-gear.md` scope.

## Context

- Grinder entity shipped (`11-grinders.md`, PR #12): `Grinder` model, `/api/grinders`, `/coffee/gear` page, grinder dropdown in brew form/table, relation named **`grinderRef`** (legacy `grinder` text column keeps its name).
- Prod note: Turso `crema` BrewLog is currently EMPTY (0 rows) — no prod backfill needed for equipment either.
- Dial-in summary today: `components/DialInSummary.tsx` + winner-pick logic in `app/coffee/[beanId]/page.tsx` (~:40-61), keyed by method only — a grind setting is meaningless across grinders (roadmap finding #5).

## Schema (`apps/crema/prisma/schema.prisma`)

```prisma
model Equipment {
  id           String    @id @default(cuid())
  manufacturer String?
  model        String?
  kind         String?   // ESPRESSO_MACHINE | POUR_OVER | IMMERSION | MOKA_POT | OTHER (zod enum)
  notes        String?
  archived     Boolean   @default(false)
  createdAt    DateTime  @default(now())
  brews        BrewLog[]
}
```

- `BrewLog` += `equipmentId String?` + relation named **`equipmentRef`** (consistency with `grinderRef`)
- Migration: `npx prisma migrate dev --name equipment`
- Display helper `equipmentDisplayName()` in `lib/coffee.ts`, mirroring `grinderDisplayName()`

## Files (coffee-domain only)

- `apps/crema/app/api/equipment/route.ts` + `[id]/route.ts` — mirror `/api/grinders` exactly (GET active-first w/ brewCount, POST, PATCH incl. archive, DELETE 409 when brews reference)
- `apps/crema/components/EquipmentForm.tsx` — mirror GrinderForm (manufacturer, model, kind select, notes)
- `apps/crema/app/coffee/gear/page.tsx` — add Equipment section below Grinders (same card/list pattern)
- `apps/crema/components/BrewLogForm.tsx` — equipment `<select>` next to grinder select (active equipment + "— none —")
- `apps/crema/components/BrewLogTable.tsx` — equipment shown (linked name; no legacy fallback — there is no legacy equipment column); inline edit select
- `apps/crema/app/api/beans/[id]/brews/route.ts` + `.../brews/[brewId]/route.ts` — zod += `equipmentId` optional/nullable, existence validation mirroring `unknown_grinder` → `unknown_equipment`
- `apps/crema/app/coffee/[beanId]/page.tsx` — include `equipmentRef` in brew queries

## Dial-in rekey (B1)

- `app/coffee/[beanId]/page.tsx` winner-pick: group brews by **(methodId, grinderId)** instead of methodId alone. Per group: highest rating wins, tie → most recent. Brews with `grinderId = null` form their own per-method bucket (label "no grinder" — legacy rows still surface).
- `components/DialInSummary.tsx` — each row shows: method label, grinder display name (or "no grinder"), winning grind setting, bean age at brew, rating. Show equipment display name in the row when the winning brew has one (informational only, NOT part of the key).
- No schema change for the rekey; summary stays computed at render time.

## Acceptance criteria

- Migration `equipment` clean; `npx prisma generate` run
- Equipment CRUD mirrors grinders: add (Lelit / Bianca V3 / ESPRESSO_MACHINE), edit, archive hides from dropdown but not old brews, DELETE with brews → 409
- Brew form/table: grinder + equipment dropdowns both work; values round-trip via POST/PATCH
- Dial-in: same bean + method with two different grinders → two summary rows, each with its own winner; legacy no-grinder brews still summarized; equipment name shown when present
- `cd apps/crema && npm run build` exits 0
- Branch `feat/coffee-equipment`, PR, merge, Turso apply + Vercel deploy (same procedure as grinders)
