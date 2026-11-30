# Feature 1 — Recipe Generator

> Status: Complete

## Data Model (in `apps/crema/prisma/schema.prisma`)

```prisma
model Recipe {
  id          String   @id @default(cuid())
  title       String
  servings    Int?
  ingredients String   // JSON: [{ name, quantity, unit, notes? }]  — metric only
  steps       String   // JSON: [{ stepNumber, instruction }]        — self-contained
  prompt      String   // original user request (merged structured + free text)
  model       String   // OpenRouter model used
  createdAt   DateTime @default(now())
}
```

Rationale: a recipe is a document; validated JSON columns beat normalized tables here.

## OpenRouter Contract (`lib/recipe-schema.ts` + `lib/openrouter.ts`)

- `lib/recipe-schema.ts`: zod schema — single source of truth for both the prompt description and response validation.
- `lib/models.ts`: model allowlist — `[{ id, label, costNote }]` (verified against live OpenRouter catalog 2026-07-19):
  - `deepseek/deepseek-v4-flash` (~$0.10/$0.20 per 1M tok — cheapest)
  - `google/gemini-3.1-flash-lite` (~$0.25/$1.50 — cheap, fast)
  - `openai/gpt-5-mini` (~$0.25/$2.00 — DEFAULT, reliable structured output)
  - `qwen/qwen3.7-plus` (~$0.32/$1.28 — strong all-rounder)
  - `openai/gpt-5.4-mini` (~$0.75/$4.50 — newest OpenAI mini)
  - `anthropic/claude-haiku-4.5` (~$1.00/$5.00 — best instruction following)
  Edit this file to add/remove models.
- `lib/openrouter.ts`: POST `https://openrouter.ai/api/v1/chat/completions` with:
  - `Authorization: Bearer ${process.env.OPENROUTER_API_KEY}`
  - `model`: from request body, validated server-side against the `lib/models.ts` allowlist (reject unknown models with 400); default when omitted = `process.env.OPENROUTER_MODEL` ?? `openai/gpt-5-mini`
  - `response_format: { type: "json_object" }`
- System prompt MUST enforce:
  1. Output is a single JSON object matching the schema, nothing else
  2. Metric measurements only (g, ml, °C) — no cups, oz, °F
  3. Every step is self-contained: restate exact ingredient quantities used in that step (e.g. "Add 200 g flour and 5 g salt to the bowl"), never "add the flour"
- API route parses the model response with the zod schema; on parse failure return `502` with `{ error: "invalid_model_output" }` so the UI can offer a retry. Never render unvalidated AI output.

## API Routes

| Route | Method | Purpose |
|---|---|---|
| `app/api/generate/route.ts` | POST | Body: `{ ingredients, cuisine, maxTime, servings, freeText, model? }` → OpenRouter → validated recipe JSON (not saved) |
| `app/api/recipes/route.ts` | POST | Save a validated recipe → `Recipe` row |
| `app/api/recipes/route.ts` | GET | List saved recipes (id, title, createdAt) |

## UI

```
app/
├── page.tsx                 # generator (server component shell)
├── saved/page.tsx           # saved recipes list
├── saved/[id]/page.tsx      # saved recipe detail (same two-column view)
components/
├── PromptForm.tsx           # client: structured fields + free text + model dropdown
│                            #   (options from lib/models.ts) + Generate button
├── RecipeView.tsx           # client: two-column container, holds { recipe, currentStepIndex }
├── IngredientList.tsx       # left column
├── StepGuide.tsx            # right column: one step visible, Next/Back, "Step n of m" progress
└── SaveButton.tsx           # POSTs recipe to /api/recipes, shows saved state
```

- Two-column layout: ingredients left, step guide right (stacks vertically on mobile).
- Step guide reveals one step at a time via Next/Back buttons; state is a `currentStepIndex` number — no global store.
- Save button disabled after successful save.

## Acceptance Criteria

- `curl -X POST localhost:3113/crema/api/generate -H 'content-type: application/json' -d '{"ingredients":"chicken, rice","servings":2}'` returns 200 with JSON passing the zod schema (requires valid `OPENROUTER_API_KEY`)
- Generated output contains no imperial units (spot-check)
- Every step text includes at least one quantity OR explicitly uses no ingredients
- Saving a recipe then visiting `/crema/saved` lists it; detail page renders the stepper
- `npm run build` passes
