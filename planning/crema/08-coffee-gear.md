# crema — Coffee Gear & Bean Depth

> Status: SHIPPED (revised scope) 2026-07-25 — bean depth (PR #11, `10-bean-depth.md`), Grinder entity (PR #12, `11-grinders.md`), Equipment entity + dial-in rekey (PR #13, `12-equipment-dialin.md`). All deployed to prod (Turso + Vercel). Catalog phases (2/5 below) ON HOLD — deferred to crema-api per 2026-07-25 decision.
> Date: 2026-07-25
> Objective: Deepen the coffee tracker — richer bean fields (process, tasting notes), personal grinder + brew-equipment entities selectable in the brew form, and a seeded public-ready gear catalog (brands + models) that personal gear can link to.
> Long-term vision (NOT this round): multi-user mega-database + AI layer on top ("perfect settings for your beans + gear"). This round lays the data foundation only.

## Context

- App: `apps/crema` — Next.js 16 App Router, Prisma 5.22 (sqlite datasource, Turso in prod via libsql adapter), zod v4 API routes, native `<select>`/`<datalist>` UI, no component lib.
- Today: `BrewLog.grinder` is **free text** + datalist (`components/BrewLogForm.tsx:136-149`); `BrewMethod` is a label-only seed table; beans lack process/tasting-notes fields.
- Roadmap overlap (`07-improvements-roadmap.md`): **B1** (dial-in keyed by grinder) and **B2** (dose/yield/time) are folded into this round — B1 as part of Phase 4, B2 into Phase 1's migration.

## Locked Decisions (proposed)

- **Catalog**: two tables — `GearBrand` (name) and `GearModel` (brand ref, name, `kind`: GRINDER | ESPRESSO_MACHINE | BREWER | KETTLE | SCALE | OTHER, plus optional spec fields: `burrType`, `burrSizeMm`). Seeded with common specialty brands/models. Single-user for now; schema is the future public catalog.
- **Personal gear**: `Grinder` and `Equipment` entities. Each has an **optional** `gearModelId` link to the catalog, plus manual `manufacturer`/`model`/`type` fields used when unlinked (covers "my Sculptor 078s isn't in the list"). Display name derived: linked → catalog brand+model, else manual fields.
- **`BrewMethod` stays as-is** (technique label, e.g. "Espresso — Lelit Bianca"). `Equipment` is the machine/brewer; method ≠ equipment. Existing rows untouched.
- **Bean additions**: `process` (washed/natural/honey/anaerobic…, free-ish string), `tastingNotes` (string, comma-separated as printed on bag). Also proposing `roastLevel` and `altitude` — cheap, on-bag data.
- **BrewLog additions** (B2): `doseG`, `yieldG`, `brewTimeSec` — all optional floats/ints. `grinderId` (FK) added; legacy `grinder` string column **kept** (same rule as `grindSize`), backfilled to real Grinder rows where names match.
- **No public access this round**: catalog lives behind the existing password gate. Public multi-user sharing needs auth (explicitly out of scope per roadmap "NOT recommended" — revisit when product-izing).
- Grinder `type` values: FLAT_BURR | CONICAL_BURR | BLADE | MANUAL — stored as string, validated by zod enum, native select.
- ASSUMPTION: prod Turso migrations applied manually via `turso db shell <db> < prisma/migrations/<m>/migration.sql` (Prisma can't `migrate deploy` through the libsql driver adapter). Verify on Phase 1 deploy; document in master plan once proven.
- OPEN: multi-user/public catalog auth design — deferred, tracked here so the vision isn't lost.

## Phases

### Phase 1 — Bean depth + BrewLog brew params
**Why first:** pure column additions; proves the Turso migration procedure on the smallest possible schema change before entities arrive.
**Deliverables:**
- `apps/crema/prisma/schema.prisma` — `Bean` += `process String?`, `tastingNotes String?`, `roastLevel String?`, `altitude String?`; `BrewLog` += `doseG Float?`, `yieldG Float?`, `brewTimeSec Int?`
- `apps/crema/components/BeanForm.tsx` — new fields (add + edit modes)
- `apps/crema/app/api/beans/route.ts`, `app/api/beans/[id]/route.ts` — zod schemas updated
- `apps/crema/components/BeanCard.tsx` — show process + tasting notes on card
- `apps/crema/components/BrewLogForm.tsx`, `components/BrewLogTable.tsx` — dose/yield/time inputs + columns
- `apps/crema/app/api/beans/[id]/brews/route.ts`, `.../brews/[brewId]/route.ts` — zod updated
**Acceptance criteria:**
- `cd apps/crema && npx prisma migrate dev --name bean_brew_params` clean
- Add bean with process + tasting notes → visible on card after `router.refresh()`
- Log brew with dose/yield/time → renders in log table; edit round-trips values
- Old beans/brews render unchanged (all new fields optional)

### Phase 2 — Gear catalog schema + seed + API
**Why second:** Grinder/Equipment entities reference catalog models; catalog must exist first.
**Deliverables:**
- `apps/crema/prisma/schema.prisma` — `GearBrand` (id, name unique, createdAt), `GearModel` (id, brandId→GearBrand, name, kind, burrType?, burrSizeMm?, createdAt, unique(brandId,name,kind))
- `apps/crema/prisma/seed-gear.ts` — idempotent upsert seed (see brand list below); wired into `npm run seed`
- `apps/crema/app/api/gear/route.ts` — GET with `?kind=&q=` filters; POST (add model, creates brand if missing) for future "can't find mine" flow
**Seed data (minimum):**
- Grinders: Baratza (Encore, Encore ESP, Virtuoso+, Sette 270, Forté BG), Timemore (Sculptor 078s, Sculptor 064s, Chestnut C3, C2), Niche (Zero, Duo), Turin/DF64 (DF64 Gen 2, DF83), Comandante (C40), 1Zpresso (K-Ultra, J-Max, JX-Pro), Fellow (Ode Gen 2), Eureka Mignon (Specialita, Silenzio), Mahlkönig (EK43, X54), Breville/Sage (Smart Grinder Pro, Dose Control Pro), Hario (Skerton Pro, Mini Mill), Lagom (P64, P100, mini)
- Espresso machines: Breville/Sage (Barista Express, Barista Pro, Bambino Plus, Dual Boiler), Lelit (Bianca V3, Mara X, Elizabeth), Gaggia (Classic Pro), Rancilio (Silvia), La Marzocco (Linea Mini, Micra), Profitec (Pro 300, Pro 500, Pro 700), ECM (Synchronika), Rocket (Appartamento, R58), Decent (DE1PRO), Flair (58, Pro 2), De'Longhi (Dedica)
- Brewers: Hario (V60, Switch), Kalita (Wave 185), AeroPress (Original, Go), Chemex (6-cup), Origami (Dripper S), Orea (V3), Clever Dripper, Fellow (Stagg X), Bialetti (Moka Express), Espro (French Press)
**Acceptance criteria:**
- Migration clean; seed idempotent (run twice → same row counts)
- `GET /api/gear?kind=GRINDER&q=sculptor` returns Timemore Sculptor 078s
- POST new brand+model round-trips

### Phase 3 — Grinders entity + brew-form integration
**Why third:** first real entity on top of catalog; pattern established here is copied by Phase 4.
**Deliverables:**
- `apps/crema/prisma/schema.prisma` — `Grinder` (id, gearModelId?→GearModel, manufacturer?, model?, type, nickname?, notes?, archived default false, createdAt; `BrewLog.grinderId?`→Grinder)
- `apps/crema/app/api/grinders/route.ts` + `[id]/route.ts` — full CRUD (archive, not delete, when brews reference it)
- `apps/crema/app/gear/page.tsx` (or `/coffee/gear`) — manage grinders list; link from coffee nav
- `apps/crema/components/GrinderForm.tsx` — catalog picker (search select w/ "not listed → manual entry" fallback) + type select
- `apps/crema/components/BrewLogForm.tsx`, `BrewLogTable.tsx` — replace grinder datalist with `<select>` of active grinders ("— none —" allowed); legacy text still displayed for old rows
- Backfill migration script `apps/crema/prisma/backfill-grinders.ts`: distinct legacy `BrewLog.grinder` strings → create manual Grinder rows (type=MANUAL unknown → default CONICAL_BURR? No — nullable type? Decide: `type` optional, backfill leaves null), set `grinderId`, keep string column
**Acceptance criteria:**
- Add grinder via catalog link (Sculptor 078s) AND via manual entry — both appear in brew-form dropdown
- New brew with grinderId stored; table shows grinder display name
- Backfill: old brew rows show linked grinder; legacy string column untouched
- Archive grinder → hidden from dropdown, still shown on old brews

### Phase 4 — Equipment entity + dial-in rekey (B1)
**Why fourth:** mirrors Phase 3; dial-in rekey only makes sense once grinder is a real entity.
**Deliverables:**
- `apps/crema/prisma/schema.prisma` — `Equipment` (same shape as Grinder, `kind`: ESPRESSO_MACHINE | POUR_OVER | IMMERSION | MOKA | OTHER), `BrewLog.equipmentId?`
- `apps/crema/app/api/equipment/...` CRUD; gear page gains equipment section; `EquipmentForm.tsx`
- `BrewLogForm.tsx`/`BrewLogTable.tsx` — equipment select next to method select
- Dial-in summary `apps/crema/app/coffee/[beanId]/page.tsx:40-61` — rekey winner-pick by (methodId, grinderId): per bean+method, best rated brew per grinder shown with grinder name (B1 ✅)
**Acceptance criteria:**
- Equipment CRUD + dropdown works as grinders do
- Dial-in summary shows best (method, grinder) combos separately; two grinders on same bean+method → two rows
- Brews without grinder/equipment unchanged in summary (method-only bucket preserved)

### Phase 5 — Catalog browse/search UI + Turso deploy
**Why last:** polish + ship; depends on all entities existing.
**Deliverables:**
- `apps/crema/app/gear/catalog/page.tsx` — searchable catalog browser (kind tabs, brand grouping); "add to my grinders/equipment" shortcut; "add missing model" form hitting `POST /api/gear`
- Turso migration runbook appended to `00-master-plan.md` (verified commands)
- `npm run build` green; manual deploy `npx vercel deploy --prod` (per global AGENTS.md crema section)
**Acceptance criteria:**
- Catalog searchable by brand/model/kind; add-to-mine creates linked Grinder/Equipment in one click
- Prod: all migrations applied on Turso, site functional at `crema.jimfolio.space`

## Constraints (what NOT to do)

- Do not delete/alter legacy `BrewLog.grinder` or `grindSize` columns or their data
- Do not restructure or rename `BrewMethod` rows
- No public/anonymous access — middleware gate unchanged this round
- No multi-user/auth work (deferred; conflicts with roadmap "NOT recommended" until product decision)
- No new deps — native selects, no combobox library (search select = input filter + select)
- No AI features this round
- All `00-master-plan.md` constraints still apply

## Document Index

| File | Purpose |
|---|---|
| `00-master-plan.md` | Master plan, rounds 1–3 |
| `07-improvements-roadmap.md` | Improvement rounds A–D (B1/B2 absorbed here) |
| `08-coffee-gear.md` | This doc — bean depth, grinders, equipment, gear catalog |
