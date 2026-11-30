# Plan 15 — B3 brew-history chart per bean

Status: in progress (2026-07-26). Source: `07-improvements-roadmap.md` Round B, item B3 (last open coffee item).

## Goal

On `/coffee/[beanId]`, render a brew-history chart between `DialInSummary` and the Brews table:
two lightweight inline-SVG series over `brewDate` — **rating** (1–5) and **grind setting** (numeric).
No chart library, no new deps, no client JS (server component, pure SVG, `<title>` for tooltips).

## Data (already on the page — no new queries)

`apps/crema/app/coffee/[beanId]/page.tsx` loads `bean.brews` with `brewDate`, `rating Int?` (1–5),
`grindSetting Float?`. Pass `brews` (or a mapped minimal shape) to the new component.

## Changes (apps/crema only)

1. `components/BrewHistoryChart.tsx` (new, server component):
   - Props: `brews: { brewDate: Date|string; rating: number|null; grindSetting: number|null }[]`.
   - Two panels side by side on `sm:`, stacked on mobile (`grid sm:grid-cols-2 gap-4`):
     - "Rating over time" — only brews with `rating`; y-domain 1–5; dots + polyline.
     - "Grind setting trend" — only brews with `grindSetting`; y-domain min/max of values (pad 5%).
   - Shared x scale: brewDate min→max, sorted ascending. Simple date ticks (first/last + middle, `formatDate` from `lib/coffee`).
   - Each point: `<circle>` with `<title>{date} — {value}</title>` tooltip.
   - If a series has < 2 points, render nothing for that panel; if both < 2, component returns null.
   - Styling matches app: accent `#4a2c1a` / `text-espresso` tones, `text-xs` axis labels, rounded border card like DialInSummary (read that component first and mirror its card markup).
2. `app/coffee/[beanId]/page.tsx`: render `<BrewHistoryChart brews={...} />` in a `mt-8` div between `<DialInSummary>` (:124–126) and the Brews section (:128).

## Constraints

- No new dependencies, no `"use client"`, no schema/API changes.
- SVG must be fluid-width (`viewBox` + `w-full h-auto`), legible at mobile width.

## Acceptance

- `cd apps/crema && npm run build` green.
- Bean with rated brews shows rating chart; bean with grindSettings shows trend; bean with <2 of each shows nothing new.
- Deploy: branch `feat/brew-history-chart` → push → PR (approval needed) → merge auto-deploys.
