# Phase 7 — Coffee grind dial-in

> Objective: structured grind recording (grinder + numeric setting) and a per-bean dial-in summary so the best grind for each method is visible at a glance, with bean age at time of brew.

## Schema

`apps/crema/prisma/schema.prisma` — extend `BrewLog`:

```prisma
grinder       String?
grindSetting  Float?
```

- Legacy `grindSize String?` stays in the schema and DB — old rows render from it; new rows use `grinder` + `grindSetting`.
- Migration: `cd apps/crema && npx prisma migrate dev --name grind_dialin`

## API

- `apps/crema/app/api/beans/[id]/brews/route.ts`
  - POST body gains optional `grinder: string (max 100)` and `grindSetting: number (0–100)`; keep accepting `grindSize` for back-compat but the form stops sending it.

## Brew log form

- `apps/crema/components/BrewLogForm.tsx`
  - Replace the free-text grindSize input with:
    - **Grinder** — text input with `<datalist>` of distinct grinder names previously used (server passes them down: `prisma.brewLog.findMany({ where: { grinder: { not: null } }, distinct: ["grinder"], select: { grinder: true } })`)
    - **Grind setting** — number input, step `0.5`, placeholder e.g. `22` (clicks)
  - Keep the existing "Beans will be N days old" live preview — it pairs with grind decisions.

## Brew log table

- `apps/crema/components/BrewLogTable.tsx`
  - Grind column renders `grinder · setting` when present (e.g. "Comandante · 22"), falls back to legacy `grindSize` for old rows.
  - Age column unchanged (already derived per brew).

## Dial-in summary

- `apps/crema/components/DialInSummary.tsx` — server-renderable presentational component.
- `apps/crema/app/coffee/[beanId]/page.tsx`
  - For each brew method used with this bean, pick the **best brew**: highest `rating`, tie-break most recent `brewDate`. Only consider brews that have `grindSetting` set.
  - Render `DialInSummary` above the brew log table: one row per method — method label, grinder, grind setting, **bean age at that brew** (derived via `daysBetween(bean.roastDate, brew.brewDate)`), rating.
  - If no rated brews with grind settings exist, render nothing (no empty card).

## Acceptance criteria

- `npx prisma migrate dev --name grind_dialin` applies clean
- POST a brew with `{grinder:"Comandante", grindSetting:22}` → 201; row shows "Comandante · 22" in the table
- Old brew rows with only `grindSize` still display their free-text value
- Grinder datalist suggests previously used grinders
- Bean page for a bean with ≥2 rated brews on the same method shows the dial-in card with the higher-rated brew's setting + age
- `npm run build` green in `apps/crema`
