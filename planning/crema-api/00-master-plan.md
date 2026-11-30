# crema-api — Master Plan

> Status: Planning
> Date: 2026-07-25
> Objective: Build the canonical open coffee reference API — varieties, origins, processing methods, equipment specs, brew parameters — as a static JSON API generated from a version-controlled open dataset.

## Context

- No existing open API covers coffee reference data. Closest is Loffee Labs Bean Base (commercial, roasted retail bean catalog — marketplace data, different niche). We own the *reference layer*, not live roaster catalogs.
- Model: Open Food Facts / PokéAPI style. Data lives as YAML files in git, contributions via PR, CI validates schema, build step emits static JSON, hosted free.
- Downstream consumer: `apps/crema` (coffee tracker) in this monorepo.

## Constraints

- Data license: CC BY-SA 4.0. Code license: MIT.
- No server, no database runtime — static JSON output only (GitHub Pages or Cloudflare Pages).
- All data must cite its source in the YAML record (`source:` field).
- Do NOT scrape Loffee or any commercial catalog. Do NOT scrape retailer sites for equipment prices — specs only, manually curated or from open datasets.

## Phases

### Phase 1 — Repo scaffold + schema design
**Why first:** Data schema is the contract everything else builds on. Wrong schema = re-keyed data later.
**Deliverables:**
- `crema-api/README.md` — project mission, license, contribution quickstart
- `crema-api/schemas/variety.schema.json`, `origin.schema.json`, `process.schema.json`, `equipment.schema.json` — JSON Schema definitions
- `crema-api/data/varieties/.gitkeep`, `data/origins/.gitkeep`, `data/processes/.gitkeep`, `data/equipment/.gitkeep`
- `crema-api/scripts/validate.mjs` — validates all `data/**/*.yaml` against schemas (use `ajv` + `yaml` npm packages)
- `crema-api/.github/workflows/validate.yml` — CI runs `node scripts/validate.mjs` on PR
- `crema-api/package.json` — `npm run validate` script
**Acceptance criteria:**
- `cd crema-api && npm install && npm run validate` exits 0
- Committing an invalid YAML record fails CI (verify with a deliberately broken test record, then remove it)

### Phase 2 — Seed: varieties, origins, processes
**Why second:** Small, well-sourced datasets; proves the pipeline end-to-end before the big equipment effort.
**Deliverables:**
- `data/varieties/*.yaml` — ≥ 30 coffee varieties (one file per variety: `data/varieties/typica.yaml`, etc.). Primary source: World Coffee Research varieties catalog (https://varieties.worldcoffeeresearch.org/) — verify license/attribution terms before bulk copying; if unclear, hand-write summaries and cite.
- `data/origins/*.yaml` — ≥ 20 producing countries with region sublists. Source: ICO (https://www.icocoffee.org/) statistics.
- `data/processes/*.yaml` — washed, natural, honey, anaerobic, wet-hulled, etc. (~10 records).
**Acceptance criteria:**
- `npm run validate` exits 0 with all records present
- `ls data/varieties/*.yaml | wc -l` ≥ 30
- Every record has non-empty `name`, `description`, `source` fields

### Phase 3 — Seed: equipment
**Why third:** Largest manual effort; highest unique value (no open equipment dataset exists anywhere).
**Deliverables:**
- `data/equipment/grinders/*.yaml` — ≥ 20 grinders (burr type/size, grind range, retention class, price tier)
- `data/equipment/brewers/*.yaml` — ≥ 10 brewers (V60, Kalita, AeroPress, Chemex, French press, moka pot, …)
- `data/equipment/espresso-machines/*.yaml` — ≥ 10 machines (boiler type, PID, pump, price tier)
- Default brew parameter suggestions per brewer (dose range, ratio range, temp range, grind descriptor)
**Acceptance criteria:**
- `npm run validate` exits 0
- Record counts above met; every record has `brand`, `model`, `category`, `specs`, `source`

### Phase 4 — Static API build pipeline + hosting
**Why fourth:** Only worth automating once real data exists.
**Deliverables:**
- `scripts/build.mjs` — reads all YAML, emits `dist/api/v1/`:
  - `dist/api/v1/varieties.json` (index, all records)
  - `dist/api/v1/varieties/<slug>.json` (individual)
  - same pattern for `origins`, `processes`, `equipment/{grinders,brewers,espresso-machines}`
  - `dist/api/v1/index.json` — discovery manifest with record counts + dataset version (git SHA)
- Hosting: GitHub Pages from `dist/` (or Cloudflare Pages) — OPEN: pick at execution time
- CORS: `Access-Control-Allow-Origin: *` on all JSON responses
**Acceptance criteria:**
- `npm run build` produces `dist/api/v1/index.json`
- `curl -s https://<host>/api/v1/varieties.json | jq length` returns ≥ 30
- `curl -sI https://<host>/api/v1/varieties.json | grep -i access-control-allow-origin` matches `*`

### Phase 5 — Docs, contribution guide, v0.1 release
**Deliverables:**
- `README.md` — full endpoint docs with `curl` examples
- `CONTRIBUTING.md` — how to add a record, schema reference, PR review criteria (source citation required)
- Git tag `v0.1.0`
- Announcement-ready summary (for crema README + wherever)
**Acceptance criteria:**
- A stateless contributor can add a grinder record following only CONTRIBUTING.md (dry-run with a fresh clone)

## Document Index

| File | Purpose |
|------|---------|
| 00-master-plan.md | This file — phases, constraints, criteria |
| 01-data-model.md | Field-by-field schema definitions + examples |

## Open Questions

- OPEN: Repo location — own GitHub repo (recommended; community PRs are the point) vs `apps/crema-api` in jimfolio-monorepo initially. Decision needed before Phase 1.
- OPEN: Hosting — GitHub Pages vs Cloudflare Pages. Decide in Phase 4.
- OPEN: World Coffee Research content license — verify before bulk import in Phase 2; hand-written summaries are the fallback.
- ASSUMPTION: YAML (not JSON) for source data — comments + cleaner diffs for data PRs.
- ASSUMPTION: No images in v1 (licensing minefield); text + specs only.
