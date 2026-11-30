# Plan 14 — Crema gear pages consume crema-api catalog

Status: in progress (2026-07-26). Approved by user ("proceed with a through c").

## Goal

`apps/crema` gear add/edit forms get an optional "from catalog" picker fed by
crema-api (https://vincerhodes.github.io/crema-api/api/v1/). Picking a catalog
entry autofills manufacturer/model/type-kind and stores the catalog slug on the
row. Free-text entry stays fully supported. Catalog fetch failure degrades
gracefully (forms render without picker).

## API facts (verified 2026-07-26)

- Collections: `/equipment/grinders.json` (22), `/equipment/espresso-machines.json` (10), `/equipment/brewers.json` (11). Top-level JSON arrays.
- Record: `{ slug, brand, model, category, price_tier?, description, specs, source }`.
- Grinder `specs.burr_type`: `conical|flat` → map conical→CONICAL_BURR, flat→FLAT_BURR, else OTHER.
- Espresso machine → kind ESPRESSO_MACHINE.
- Brewer `specs.method`: `pour-over`→POUR_OVER, `immersion`→IMMERSION, slug `moka-pot`→MOKA_POT, else OTHER (`pressure`/`hybrid` → OTHER).
- CORS `*`, static GitHub Pages. No per-slug endpoints (collections only).

## Changes (all in apps/crema)

1. `lib/catalog.ts` (new, server-only):
   - `CREMA_API_BASE = process.env.CREMA_API_BASE_URL ?? "https://vincerhodes.github.io/crema-api/api/v1"`
   - `getCatalogGrinders() / getCatalogEspressoMachines() / getCatalogBrewers()` — `fetch(url, { next: { revalidate: 86400 } })`, typed, `catch → []`.
2. Prisma: `catalogSlug String?` on `Grinder` + `Equipment`; migration
   `prisma/migrations/<ts>_catalog_slug/migration.sql`:
   `ALTER TABLE "Grinder" ADD COLUMN "catalogSlug" TEXT;` + same for Equipment.
   Apply to local dev db + Turso prod (`turso db shell crema < ...`), then `npx prisma generate`.
3. `app/api/grinders/route.ts`, `app/api/grinders/[id]/route.ts`, `app/api/equipment/*`:
   zod schemas gain `catalogSlug: z.string().optional().nullable()`; persist on POST/PATCH.
4. `app/coffee/gear/page.tsx`: fetch the 3 collections server-side, pass to forms.
5. `components/GrinderForm.tsx`: optional `catalog` prop; a `<select>` "Add from
   catalog (optional)" above manufacturer; on change autofill manufacturer/model/
   type + set catalogSlug (hidden input / state). Manual edits after autofill allowed.
   Edit mode: preselect when `grinder.catalogSlug` matches.
6. `components/EquipmentForm.tsx`: same, catalog = espresso machines + brewers
   (label group), kind mapping above.

## Acceptance

- `cd apps/crema && npm run build` green.
- Local dev: gear page shows picker; picking e.g. "1Zpresso JX-Pro" fills
  manufacturer 1Zpresso, model JX-Pro, type CONICAL_BURR; save → row has
  catalogSlug `1zpresso-jx-pro` (`turso db shell crema "select model, catalogSlug from Grinder;"`).
- Catalog unreachable (bad CREMA_API_BASE_URL) → page still renders, no picker.

## Deploy

Branch `feat/gear-catalog` → push → PR (needs explicit user approval to create PR). Merge to main auto-deploys (git-linked since 2026-07-26).
