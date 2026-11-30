# crema — Improvements Roadmap

> Status: Proposed — awaiting review
> Date: 2026-07-21
> Objective: Capture the findings of a full codebase review of `apps/crema` and lay out prioritized improvement/feature rounds (A–D) for future execution. No code changes in this round — this doc is the deliverable.

## Context

Rounds 1–3 from `00-master-plan.md` are fully shipped: AI recipe generator (two modes), pantry with shopping-list derivation, saved recipes, coffee bean tracker with brew logs + dial-in summary, and the UI-polish round (archives, search, skeletons, Fraunces/Inter identity). This roadmap is what comes next.

## Findings (ordered by severity)

1. **Open `/api/generate` spends money.** The app is deployed publicly at `jimfolio.space/crema` and `apps/crema/app/api/generate/route.ts` has no auth and no rate limit — anyone can burn OpenRouter credits. Biggest exposure by far.
2. **No delete/edit on most entities.** Saved recipes grow forever; a typo'd brew-log grind setting permanently pollutes the dial-in summary (`apps/crema/app/coffee/[beanId]/page.tsx:40-61`); beans are archive-only. Only pantry items are deletable.
3. **No tests.** No test runner, no `*.test.*` files. `lib/pantry-match.ts` and `lib/coffee.ts` are pure and were flagged "unit-testable" in `04-recipe-modes.md` but never tested.
4. **Naive pantry matching** (`apps/crema/lib/pantry-match.ts:1-15`): substring either direction + strip trailing `s`/`es` → false positives ("egg" ⊂ "eggplant", "rice" ⊂ "licorice") and misses ("olive oil" vs "oil", synonyms).
5. **Dial-in keyed by method only, not grinder.** A grind setting of "22" is meaningless across different grinders, but the best-brew winner is picked by rating regardless of which grinder produced it (`apps/crema/app/coffee/[beanId]/page.tsx:42-54`).
6. **Minor code smells:**
   - Prompt-building duplicated: `components/PromptForm.tsx:78-94` (`buildPromptSummary`) hand-mirrors `lib/openrouter.ts:32-48` — already drifted (client omits the "Surprise me" line).
   - Pantry fetched twice on `/`: server-side in `app/page.tsx:7-11` and again client-side on mount in `components/PromptForm.tsx:43-50`.
   - Hardcoded per-model prices in `lib/models.ts` UI strings — stale-cost risk.
   - Stale status header in `00-master-plan.md` (fixed alongside this doc).

## Round A — Protect & maintain — COMPLETE (2026-07-21, branch `crema/round-a-protect-maintain`)

- **A1.** Done, with a change per owner request: instead of an API-key header, the whole app sits behind a single shared password (`CREMA_PASSWORD` env; gate disabled when unset). `middleware.ts` + `/login` page + httpOnly sha256 cookie (30-day), plus a 10-req/hr per-IP rate limit on `POST /api/generate` (429 `{error:"rate_limited"}`).
- **A2.** Done: recipe delete + edit (title/servings); brew-log delete + edit (all fields) inline in the log table; bean field edits (BeanForm edit mode). Archive toggle unchanged.
- **A3.** Done (master-plan status header).

## Round B — Coffee depth — COMPLETE (B1/B2: PR #13, 2026-07-25; B3: PR #19, 2026-07-26, `planning/crema/15-brew-history-chart.md`)

- **B1.** Key the dial-in summary by (method, grinder) pair; show the grinder name next to the winning grind setting.
- **B2.** Brew detail extras: optional dose / yield / brew-time fields on `BrewLog` (schema migration), shown in the log table and dial-in summary.
- **B3.** Simple brew-history chart per bean (rating over time, grind-setting trend) — lightweight inline SVG, no chart library (respects the no-new-deps locked decision).

## Round C — Recipe depth

- **C1.** "Regenerate with feedback" loop on a generated recipe: send the prior recipe JSON + a user note back to the model for a tweaked version.
- **C2.** Recipe tags/categories + filter on `/saved` (schema migration on `Recipe`).
- **C3.** Persist step-guide position in `localStorage` so a cooking session survives a refresh.
- **C4.** Smarter pantry matching: word-boundary matching + a small synonym map; introduce vitest and add the promised unit tests for `lib/pantry-match.ts` and `lib/coffee.ts`.

## Round D — Hygiene (fold into whichever round runs next)

- **D1.** Extract the shared prompt-builder into `lib/`, used by both the server route and the client summary — kill the drift.
- **D2.** Pass the server-loaded pantry into `PromptForm` as props; drop the duplicate client fetch.
- **D3.** Derive model pricing from a single source, or drop prices from UI strings entirely.

## Explicitly NOT recommended

- Full auth system / multi-user — overkill for a personal app; A1 covers the real risk.
- State library, chart library, or other new deps beyond vitest — violates the locked decisions in `00-master-plan.md`.
- Unit conversion (imperial/metric) — locked metric-only in `00-master-plan.md`.

## Acceptance criteria (this round)

- This file exists at `planning/crema/07-improvements-roadmap.md`.
- `planning/crema/00-master-plan.md` status header updated to point here.
- No code changed.
