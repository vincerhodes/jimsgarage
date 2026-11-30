# Pantry — User Auth + Per-User Data + Public Recipe Sharing

## Goal
Replace shared-password gate with real accounts: signup, login, logout.
Pantry items + saved recipes scoped per user. Recipes optionally public (visible to all logged-in users).
Existing prod data (2 recipes, 9 pantry items) assigned to user "Jimmy" <vincerhodes@gmail.com>.

## Stack facts (verified)
- App: `apps/pantry` — Next.js 16.2.0 App Router, React 19, Prisma 5.22 + `@prisma/adapter-libsql` (driverAdapters preview), zod, Tailwind. NO auth lib, NO tests.
- DB: local sqlite `prisma/dev.db` (empty); prod Turso `libsql://pantry-vincerhodes.aws-us-west-2.turso.io` (env `TURSO_DATABASE_URL`/`TURSO_AUTH_TOKEN`).
- Schema: `apps/pantry/prisma/schema.prisma` — models `Recipe`, `PantryItem` only.
- Dual-mode client: `apps/pantry/lib/db.ts`.
- Current gate: `apps/pantry/lib/auth.ts` (cookie `pantry_auth` = sha256(PANTRY_PASSWORD)), `apps/pantry/middleware.ts`, `app/login/`, `app/api/login/`, `app/api/logout/`.
- basePath: `next.config.ts` — `""` on Vercel, `/pantry` locally. Auth code must respect this (existing auth.ts has BASE_PATH pattern).
- Migrations: raw SQL via libsql client (prisma migrate does NOT work with Turso adapter). Prior art: `apps/pantry/scripts/migrate-crema-to-pantry.mjs`.
- Checks: `cd apps/pantry && npm run build` (prisma generate + next build, typechecks) and `npm run lint`. No test runner exists.
- Deploy: Vercel git-linked, merge to main auto-deploys. Branch + PR only, never push main.

## Design (keep it stupidly simple, no new deps)
- Password hashing: node:crypto `scrypt` + timingSafeEqual. No bcrypt dep.
- Sessions: DB table, random 32-byte hex token, httpOnly cookie `pantry_session`, 30-day expiry, sameSite=lax, secure in prod.
- Public sharing: `Recipe.isPublic` boolean. `/saved` shows own recipes + "Shared by others" section. Public recipe detail viewable by any logged-in user; edit/delete owner-only.

## Schema changes (`apps/pantry/prisma/schema.prisma`)
```prisma
model User {
  id           String       @id @default(cuid())
  email        String       @unique
  name         String
  passwordHash String
  createdAt    DateTime     @default(now())
  sessions     Session[]
  recipes      Recipe[]
  pantryItems  PantryItem[]
}

model Session {
  id        String   @id // random 32-byte hex token
  userId    String
  user      User     @relation(fields: [userId], references: [id], onDelete: Cascade)
  expiresAt DateTime
  createdAt DateTime @default(now())
}

// Recipe: add   userId String, user User @relation(...), isPublic Boolean @default(false)
// PantryItem: add userId String, user User @relation(...)
// PantryItem: change `name String @unique` -> plain, add @@unique([userId, name])
```

## Phases

### Phase 1 — Schema + Prisma client
- Edit `apps/pantry/prisma/schema.prisma` per above.
- `cd apps/pantry && npx prisma generate`.
- Apply to LOCAL dev.db with raw SQL script so dev works (script must work against both sqlite file and Turso — use same env-driven client pattern as `scripts/migrate-crema-to-pantry.mjs`).

### Phase 2 — Migration script (`apps/pantry/scripts/migrate-to-users.mjs`)
Raw SQL, idempotent (IF NOT EXISTS / checks):
1. `CREATE TABLE IF NOT EXISTS User (...)`; `Session (...)`.
2. `ALTER TABLE Recipe ADD COLUMN userId TEXT NOT NULL DEFAULT ''`; same for PantryItem; `ALTER TABLE Recipe ADD COLUMN isPublic INTEGER NOT NULL DEFAULT 0`.
3. Drop old unique index on PantryItem.name if exists; create `CREATE UNIQUE INDEX IF NOT EXISTS PantryItem_userId_name ON PantryItem(userId, name)`.
4. Create Jimmy user (email `vincerhodes@gmail.com`, name `Jimmy`, password = scrypt hash of `JIMMY_PASSWORD` env, fail if unset).
5. `UPDATE Recipe SET userId=<jimmy> WHERE userId=''`; same PantryItem.
6. Verify counts printed.
Run against local dev.db first, then prod Turso (env vars from Vercel, pull via `npx vercel env pull` or reuse existing local env).

### Phase 3 — Auth core
- Rewrite `apps/pantry/lib/auth.ts`: `hashPassword`, `verifyPassword` (scrypt), `createSession(userId)`, `getSessionUser()` (reads cookie via next/headers, joins Session+User, checks expiry), `destroySession()`. Keep BASE_PATH-aware helpers.
- `apps/pantry/middleware.ts`: allow `/login`, `/signup`, `/api/auth/*`, `/_next/*`, static; else require valid session cookie → redirect `/login` (API → 401). Check session token presence in middleware (DB check in middleware is fine with libsql? NO — middleware edge runtime; do token-presence check only, full validation in server components/route handlers via `getSessionUser()`).

### Phase 4 — Auth routes + pages
- `app/api/auth/signup/route.ts`: zod {email, name, password≥8}; 409 if email exists; create user + session, set cookie.
- `app/api/auth/login/route.ts` (replace old): verify, create session, set cookie.
- `app/api/auth/logout/route.ts` (replace old): delete session, clear cookie.
- Delete old `app/api/login/route.ts` + old gate code paths.
- `app/login/page.tsx` + `LoginForm`: email+password login, link to signup.
- New `app/signup/page.tsx` + `SignupForm`: name, email, password.
- `app/layout.tsx` Nav: show user name + Log out when logged in (drop PANTRY_PASSWORD conditional).

### Phase 5 — Scope data per user
- `app/page.tsx`, `app/pantry/page.tsx`, `app/saved/page.tsx`, `app/saved/[id]/page.tsx`: get user via `getSessionUser()`, redirect `/login` if none; filter queries by `userId`. `/saved` also queries `isPublic: true, NOT userId=me` for shared section. `saved/[id]`: allow if owner OR isPublic.
- API routes: `api/pantry/*`, `api/recipes/*` — require `getSessionUser()` (401 else), scope all queries/mutations by `userId`; PATCH/DELETE owner-only; PATCH recipes accepts `isPublic`.
- `api/generate/route.ts`: require login (keep per-IP rate limit as-is).
- UI: share/unshare toggle on `saved/[id]` (EditRecipeForm or new ShareButton client component → PATCH isPublic). `/saved` list: "Shared by others" section showing name of owner.

### Phase 6 — Verify + ship
- `npm run lint` green, `npm run build` green.
- Manual smoke via dev server: signup new user, logout, login as jimmy, add pantry item, generate disabled w/o key is fine, save recipe (mock/seed), toggle share, verify other user sees it.
- Run migration script against prod Turso.
- Commit on branch `feat/pantry-auth` (Conventional Commits), push branch. NO PR without explicit approval.

## Constraints / NOT to do
- No new npm dependencies (scrypt from node:crypto only).
- No test framework introduction.
- Do not touch other apps in monorepo.
- Do not push to main. Do not create PR.
- Keep per-IP rate limit logic unchanged.
- Preserve existing recipe/pantry UI behavior beyond auth scoping + share toggle.

## Acceptance criteria (shell-testable)
- `cd apps/pantry && npm run build` exit 0; `npm run lint` exit 0.
- Turso: `SELECT email,name FROM User` → vincerhodes@gmail.com/Jimmy; `SELECT COUNT(*) FROM Recipe WHERE userId=''` → 0; same PantryItem.
- Code: `grep -r "PANTRY_PASSWORD" apps/pantry/app apps/pantry/lib apps/pantry/middleware.ts` → no matches (env var simply becomes unused).
- All API routes under `app/api/pantry` and `app/api/recipes` call `getSessionUser()` and filter by `userId`.
