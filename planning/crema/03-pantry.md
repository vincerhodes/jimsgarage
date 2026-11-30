# Phase 5 — Pantry

> Objective: persistent pantry the user maintains; foundation for shopping-list auto-tick and ingredients-on-hand mode.

## Schema

`apps/crema/prisma/schema.prisma` — add:

```prisma
model PantryItem {
  id        String   @id @default(cuid())
  name      String   @unique
  category  String?
  createdAt DateTime @default(now())
}
```

- `category` optional free text (e.g. "dairy", "spices") — display grouping only, no logic depends on it.
- Migration: `cd apps/crema && npx prisma migrate dev --name pantry`

## API (route handlers, zod-validated, `{ error: "snake_case" }` on failure — match existing pattern)

- `apps/crema/app/api/pantry/route.ts`
  - `GET` → `{ items: PantryItem[] }` sorted by `name` asc
  - `POST` body `{ name: string (min 1, trimmed), category?: string }` → 201 created; 409 `{ error: "duplicate" }` on unique violation
- `apps/crema/app/api/pantry/[id]/route.ts`
  - `DELETE` → 204; 404 `{ error: "not_found" }`

## UI

- `apps/crema/app/pantry/page.tsx` — server component, `export const dynamic = "force-dynamic"`; fetches items via Prisma directly; renders `PantryForm` + `PantryList`. Page shell `mx-auto max-w-4xl p-8` (match existing pages).
- `apps/crema/components/PantryForm.tsx` — `"use client"`; name input (+ optional category input), POSTs `${API_BASE}/api/pantry`, then `router.refresh()`. Styling per existing forms (`rounded border border-neutral-300 px-3 py-2 text-sm` inputs, `bg-neutral-900 text-white` button).
- `apps/crema/components/PantryList.tsx` — `"use client"`; receives initial items as props; grouped by category (uncategorised last); delete button per row → `DELETE /api/pantry/[id]` → `router.refresh()`.
- `apps/crema/app/layout.tsx` — add "Pantry" nav link between Saved and Coffee.

## Acceptance criteria

- `npx prisma migrate dev --name pantry` applies clean
- `curl -s localhost:3113/crema/api/pantry -X POST -H 'content-type: application/json' -d '{"name":"eggs"}'` returns 201; second identical POST returns 409
- `curl -s localhost:3113/crema/api/pantry` lists the item
- DELETE removes it (204)
- `/pantry` page renders, add + delete work in browser, nav link present
- `npm run build` green in `apps/crema`
