# Vercel Migration — Master Plan

> Status: Planning
> Date: 2026-07-19
> Objective: Migrate the jimfolio monorepo apps from the VPS (pm2 + nginx) to Vercel, starting with crema as the pilot, using Turso (hosted libSQL) to replace on-disk SQLite.

## Strategy

- **Pilot-first:** migrate `apps/crema` end-to-end, document the pattern, then repeat per app. crema is the ideal pilot: newest app, zero production data, smallest schema.
- **VPS stays live** until an app is cut over. No big-bang migration.
- Apps with no database (static/leaf apps) are trivial follow-ups once the pattern exists.

## Key Decisions (locked unless objected)

- **Hosting:** Vercel Hobby (free, non-commercial). One Vercel project per app, root directory `apps/<app>`.
- **Domains:** subdomains (`crema.jimfolio.space`) via CNAME to Vercel. Rationale: Vercel path-based multi-app routing under one domain requires fragile rewrite chains; subdomains are the native pattern. DNS for jimfolio.space stays where it is; add CNAME records per app.
  - Alternative (rejected for now): keep `jimfolio.space/crema` by reverse-proxying the path from VPS nginx to Vercel — preserves URLs but keeps the VPS in the request path forever.
- **Database:** Turso free tier (libSQL, SQLite-compatible). Prisma connects via `@prisma/adapter-libsql` driver adapter. `file:./x.db` → `libsql://<db>.turso.io` + auth token.
- **Secrets:** Vercel project env vars (`OPENROUTER_API_KEY`, `TURSO_DATABASE_URL`, `TURSO_AUTH_TOKEN`), set via `vercel env` CLI or dashboard. Never committed.
- **CI:** Vercel's git integration builds per push to main (no more deploy.sh for migrated apps).

## Phases

### Phase 1 — crema pilot: Turso + code changes
**Status: Complete (2026-07-19).**
**Why first:** code must be DB-agnostic before any Vercel deploy works; local verification is fastest.
**Deliverables:** see `01-crema-pilot.md`
**Acceptance criteria:** see `01-crema-pilot.md`

### Phase 2 — crema pilot: Vercel deploy + cutover
**Status: Complete (2026-07-19).** All deliverables + acceptance criteria met (see `01-crema-pilot.md` status line). Deviation: deployed via Vercel REST API file-upload deploy using the MCP OAuth token (no CLI login, no git integration); `rootDirectory` must stay null for this deploy method.
**Deliverables:**
- Vercel project `crema` (root dir `apps/crema`, framework Next.js)
- Env vars set in Vercel
- `crema.jimfolio.space` CNAME → Vercel, SSL issued
- Smoke test: generate (real OpenRouter call), save recipe, add bean, log brew
**Acceptance criteria:**
- `curl -I https://crema.jimfolio.space` → 200
- Full user flows work on the Vercel deployment
- VPS copy of crema stopped (`pm2 delete crema`) and nginx `/crema` block removed AFTER Vercel is verified (or redirected)

### Phase 3 — Pattern doc + migration backlog
**Status: Complete (2026-07-19).** `03-pattern.md` written with per-app checklist + tiered backlog; Tier 1 order and veriflow-data question pending user confirmation.
**Deliverables:**
- `planning/vercel-migration/03-pattern.md` — the repeatable checklist per app (Turso DB, Prisma adapter, env vars, Vercel project, DNS, cutover, VPS cleanup)
- Backlog ranking of remaining apps: DB apps first (wesplit, veriflow, sweet-reach — need data export/import), static apps anytime
**Acceptance criteria:** pattern doc executable by a fresh session with no prior context

### Phase 4+ — Per-app migrations (separate goals, one per app)
Each gets its own plan file + goal. Not started until pilot is proven.

## Constraints

- UPDATE 2026-07-19: **the VPS has been deleted.** All "VPS stays live / cleanup" steps below are moot — crema's only production home will be Vercel. Other apps currently have no host; their migrations become higher priority once the pilot pattern is proven.
- Do not migrate production data without an export/verify/import/verify cycle
- Hobby tier = non-commercial; flag if any app starts earning
- ~~VPS `deploy.sh` remains the mechanism for un-migrated apps~~ (no VPS — deploy.sh is obsolete; local-build rework cancelled)

## Document Index

| File | Purpose |
|---|---|
| `00-master-plan.md` | Strategy, decisions, phases |
| `01-crema-pilot.md` | Turso + Prisma adapter + Vercel for crema |
| `03-pattern.md` | Reusable per-app migration checklist + backlog ranking |
