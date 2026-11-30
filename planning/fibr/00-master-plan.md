# Fibr → Jimfolio Migration — Master Plan

## Goal
Replicate the Fibr fiber tracker (source: `/home/vincerhodes/dev/Fibr`, Expo/RN app, localStorage-only, no real auth) as a fully functional Next.js app at `apps/fibr` in the jimfolio monorepo, replacing the static export currently served by browzr at `/apps/fibr`. Add pantry-style auth with per-user data ownership.

## Source of truth
- Original app: `/home/vincerhodes/dev/Fibr` (Expo 52, expo-router, zustand persist → localStorage)
- Auth pattern to copy: `/home/vincerhodes/dev/jimfolio-monorepo/apps/pantry` (scrypt + DB Session + httpOnly cookie + middleware)
- Product spec: `/home/vincerhodes/dev/Fibr/Planning/PLAN.md`

## Architecture decisions
- **Next.js App Router app at `apps/fibr`**, matching pantry's stack (Next.js + Prisma + zod + Tailwind if pantry uses it — match pantry's exact styling setup).
- **Data moves from localStorage → DB** (improvement: syncs across devices). Prisma schema: `User`, `Session`, `FiberEntry`, `CustomFood`, plus per-user settings (`displayName`, `goalFiberG`) on `User` or a `Settings` model.
- **Auth**: copy pantry trio — `lib/auth.ts` (scrypt `salt:hash`, 32-byte session token, 30-day expiry), `lib/auth-constants.ts` (cookie name `fibr_session`), `middleware.ts` gate. Routes: `/login`, `/signup`, `/api/auth/{login,signup,logout,change-password}`, `/account`.
- **USDA search**: keep as server-side API route `/api/usda/search` so the API key is server-only (`USDA_API_KEY`, not exposed to client) — improvement over `EXPO_PUBLIC_` leaking the key.
- **Built-in food DB**: port `HIGH_FIBER_FOODS` constants verbatim from `/home/vincerhodes/dev/Fibr/src/utils/constants.ts`.
- **UI**: port the 4 tabs faithfully — emerald palette (`#10b981`/`#059669`/`#ecfdf5`), ProgressRing (SVG), WeekChart (SVG 7-bar), StreakBadge, SuggestionCards, category pills, inline gram-stepper logging, celebration overlay.
- **Deploy**: basePath pattern like pantry (`BASE_PATH = process.env.VERCEL ? "" : "/fibr"`) so it can serve at `fibr.jimfolio.space` and locally under `/fibr`.

## Constraints
- Do NOT modify other apps in the monorepo. Shared changes limited to root package.json workspace inclusion if needed (check how pantry is wired into turbo).
- Keep prisma setup consistent with pantry (sqlite local, Turso in prod via driver adapter if that's what pantry does).
- No speculative features beyond: auth, DB persistence, server-side USDA key. Everything else is a faithful port.

## Phases
1. Scaffold `apps/fibr` (package.json, tsconfig, next config, tailwind — clone pantry's config shape, rename).
2. Prisma schema + auth (User/Session/FiberEntry/CustomFood + pantry auth trio + login/signup/account pages + middleware).
3. API routes: entries CRUD, custom foods CRUD, settings (name/goal), USDA search proxy, JSON export.
4. UI: 4 tabs ported to web (Home/Search/History/Settings + Account).
5. Verify: `npm run build` green, manual smoke of auth + logging flow.
6. Email Jimmy + Sam summary (CC jimmy@browzr.net always).

## Acceptance criteria
- `npx turbo build --filter=fibr` (or equivalent) exits 0.
- Unauthenticated request to `/` redirects to `/login`; signup → login → log entry → entry persists per user; second user sees no shared data.
- USDA search works server-side with `USDA_API_KEY` (graceful disabled state without key, same as original).
- Email sent to Jimmy + Sam.
