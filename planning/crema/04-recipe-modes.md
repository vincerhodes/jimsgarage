# Phase 6 — Recipe modes + shopping list

> Objective: Generator gets two modes — (1) "Recipe for…" typed dish idea → recipe with shopping list auto-ticked against pantry; (2) existing "ingredients on hand", now optionally fed from the pantry.

## Matching helper

- `apps/crema/lib/pantry-match.ts`
  - `normalize(s: string): string` — lowercase, trim, collapse whitespace, strip trailing plural `s` (naive: `es$`/`s$` removal is fine)
  - `inPantry(ingredientName: string, pantryNames: string[]): boolean` — true if any normalized pantry name is a substring of the normalized ingredient or vice versa
  - Pure functions, no DB access — unit-testable, used on both server and client

## Generation changes

- `apps/crema/components/PromptForm.tsx`
  - Add mode toggle (radio or tabs) at top: **"Ingredients I have"** (default, current form) | **"Recipe for…"**
  - "Recipe for…" mode shows: dish idea text input (required), servings, maxTime, cuisine (all optional, reused). Hides the ingredients textarea and freeText.
  - "Ingredients I have" mode gains a **"Use my pantry"** checkbox (default on): when on, GET `${API_BASE}/api/pantry` on mount, merge pantry names into the ingredients sent to the API (typed ingredients still allowed, appended).
  - Payload gains `mode: "ingredients" | "idea"`; idea mode sends `idea` instead of `ingredients`.
- `apps/crema/app/api/generate/route.ts`
  - Zod: `mode` enum default `"ingredients"`; `idea` required (min 3 chars) when mode is `"idea"`; `ingredients` required when `"ingredients"`.
  - Pass mode through to prompt builder.
- `apps/crema/lib/openrouter.ts`
  - `buildUserPrompt`: for idea mode emit `Create a recipe for: <idea>` plus servings/maxTime/cuisine lines. Ingredients mode unchanged.
  - SYSTEM_PROMPT unchanged (output contract identical — full ingredient list always returned, so the shopping list can be derived).

## Shopping list UI (no schema change — ticks computed live)

- `apps/crema/components/RecipeView.tsx`
  - New optional prop `pantryItems: string[]` (default `[]`).
  - Each ingredient row shows a checkbox: initial state = `inPantry(name, pantryItems)`; user can manually toggle (local state) — e.g. tick things off while shopping.
  - New **"Shopping list (N)"** section above/beside ingredients: the unticked ingredients, with a "Copy" button (clipboard).
- `apps/crema/components/Generator.tsx` — accept `pantryItems` prop, pass to `RecipeView`.
- `apps/crema/app/page.tsx` — server component: fetch pantry names via Prisma, pass into `Generator`.
- `apps/crema/app/saved/[id]/page.tsx` — fetch pantry names, pass to `RecipeView` (ticks on saved recipes reflect the *current* pantry).

## Acceptance criteria

- POST `/api/generate` with `{mode:"idea", idea:"mushroom risotto"}` returns a recipe whose `ingredients` array is non-empty (manual check — needs `OPENROUTER_API_KEY`)
- POST with `{mode:"idea"}` and no `idea` → 400
- With pantry containing "eggs": a generated/saved recipe listing "2 eggs" shows that ingredient pre-ticked and absent from the shopping list; toggling the checkbox moves it into the shopping list
- "Use my pantry" unchecked → pantry names not included in the request payload (verify via DevTools network tab)
- Saved recipe pages show tick state from current pantry
- `npm run build` green in `apps/crema`
