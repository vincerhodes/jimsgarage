# Phase 1 — crema Pilot: Turso + Vercel

> Status: **Complete** (2026-07-19). Code prep committed (a4419b2, 495a3ad). Turso db `crema` live + seeded. Vercel project `crema` (`prj_H6Xtl4MRmFMPrDpiSs6ShVLQAUUr`) deployed via REST API file-upload deploy (rootDirectory null — required for non-git deploys), production deployment `dpl_7xCdm1hQkQdMVG8ytDyaTnPuLywr` READY. Domain `crema.jimfolio.space` live (CNAME → cname.vercel-dns.com), SSO protection `all_except_custom_domains`. Smoke tests all passed: external 200 check on the custom domain, recipe generate→save→view with real OpenRouter (gpt-5-mini), bean+brew round-trip; test rows cleaned from Turso.

## Prerequisites (user actions, one-time)

1. Vercel account (Hobby) — sign up at vercel.com with GitHub, install Vercel CLI auth: `npx vercel login`
2. Turso account — sign up at turso.tech, install CLI: `curl -sSfL https://get.tur.so/install.sh | bash` then `turso auth login`
3. DNS access for jimfolio.space (to add the `crema` CNAME in Phase 2)

## Part A — Database: SQLite file → Turso

1. Create the Turso database:
   ```bash
   turso db create crema
   turso db show crema --url        # libsql://crema-<org>.turso.io
   turso db tokens create crema     # auth token
   ```
2. Add deps in `apps/crema`: `@libsql/client` + `@prisma/adapter-libsql` (match Prisma 5.10-compatible versions; bump `prisma`/`@prisma/client` together if the adapter requires newer).
3. `apps/crema/lib/db.ts`: replace plain `new PrismaClient()` with the driver adapter:
   ```ts
   import { PrismaClient } from "@prisma/client";
   import { PrismaLibSQL } from "@prisma/adapter-libsql";
   import { createClient } from "@libsql/client";
   const libsql = createClient({
     url: process.env.TURSO_DATABASE_URL!,
     authToken: process.env.TURSO_AUTH_TOKEN,
   });
   const adapter = new PrismaLibSQL(libsql);
   // singleton pattern as before
   new PrismaClient({ adapter });
   ```
4. `apps/crema/.env.local`: ADD `TURSO_DATABASE_URL` + `TURSO_AUTH_TOKEN` (real values from step 1). Keep `DATABASE_URL` and `.env` — `lib/db.ts` falls back to local sqlite when `TURSO_DATABASE_URL` is unset, so local dev works either way.
5. Schema push to Turso (no prod data exists, so no export/import needed — just recreate):
   ```bash
   turso db shell crema < prisma/migrations/20260719055030_init/migration.sql
   # then seed:
   TURSO_DATABASE_URL=... TURSO_AUTH_TOKEN=... npx tsx prisma/seed.ts
   ```
   NOTE: `prisma migrate` CLI does not work against libSQL; applying the migration SQL via `turso db shell` is the supported path. Verify: `turso db shell crema ".tables"` shows Recipe, Bean, BrewLog, BrewMethod and `SELECT * FROM BrewMethod;` shows 4 rows.
6. Keep `prisma/schema.prisma` datasource as sqlite (Prisma's libSQL adapter works with the sqlite provider — do NOT change the provider).

## Part B — Local verification

- `npm run build` passes in `apps/crema`
- Dev server against Turso: create bean, log brew, verify rows appear in Turso (`turso db shell crema "SELECT COUNT(*) FROM Bean;"`)
- Generate route still returns clean errors with placeholder key; model allowlist unchanged

## Part C — Vercel project

1. `cd apps/crema && npx vercel link` — new project `crema`, root directory `apps/crema`, framework Next.js (auto-detected). IMPORTANT: Vercel must build from the monorepo root context or app dir — set "Root Directory" to `apps/crema` and let it run `npm install` there (apps install independently, own lockfile — matches local).
2. `next.config.ts`: REMOVE `basePath: "/crema"` on Vercel (subdomain serves at root). Implement conditionally:
   ```ts
   basePath: process.env.VERCEL ? "" : "/crema"
   ```
   so the VPS pm2 copy (if still running) keeps working during transition.
3. Fix any hardcoded `/crema` fetch prefixes the same way (helper: `const apiBase = process.env.NEXT_PUBLIC_API_BASE ?? (process.env.VERCEL ? "" : "/crema")` — client components need NEXT_PUBLIC_ var; set `NEXT_PUBLIC_API_BASE=/crema` on VPS env, empty on Vercel).
4. Env vars in Vercel project settings: `OPENROUTER_API_KEY`, `OPENROUTER_MODEL`, `TURSO_DATABASE_URL`, `TURSO_AUTH_TOKEN`.
5. `npx vercel --prod` or push to main with git integration enabled.

## Part D — Domain + cutover

1. Vercel dashboard: add domain `crema.jimfolio.space` to the project.
2. DNS: CNAME `crema` → `cname.vercel-dns.com`.
3. Verify SSL + `curl -I https://crema.jimfolio.space` → 200.
4. Full smoke test on the Vercel URL: generate recipe (real key), save, view /saved; add bean, log brew, archive/unarchive.
5. VPS cleanup: ~~pm2 delete crema, remove nginx block~~ — MOOT, user deleted the VPS entirely (2026-07-19). All apps now need new homes; crema's is Vercel. No prod crema data was lost (only test rows existed; local dev db at apps/crema/prisma/crema.db is intact).

## Acceptance Criteria

- `curl -I https://crema.jimfolio.space` → 200
- Recipe generate→save→view round-trip works on Vercel with a real OpenRouter call
- Coffee bean + brew log round-trip works; rows visible via `turso db shell`
- VPS no longer serves crema (pm2 delete + nginx block removed)
- `npm run build` still passes locally; plan files updated to Complete

## Open Questions

- OPEN: exact Turso free-tier limits at signup time (verify current terms)
- OPEN: whether to keep VPS `/crema` path as a redirect to the subdomain after cutover (decide at Phase D)
