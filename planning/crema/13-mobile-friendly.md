# 13 — Mobile-Friendly Pass

> Status: Ready to implement (audit complete 2026-07-25, findings verified against code)
> Date: 2026-07-25
> Objective: Eliminate horizontal page scroll on phones and fix sub-44px touch targets across crema. No new deps, Tailwind classes only, match existing style.

## Context

- User reported "site needs to be mobile friendly" after the gear feature shipped (BrewLogTable grew to 9 columns).
- Audit method: full read of all coffee pages/components + globals.css. Findings below are exact — implement directly, no re-audit needed.
- Verified OK (no action): viewport meta (Next auto-injects), all form grids stack at `grid-cols-1` below sm, Nav fits 320px, BeanCard grid fine, no stray fixed widths.

## Fixes (implementation order)

### F1 — BrewLogTable overflow (BROKEN, all phones)
- `apps/crema/components/BrewLogTable.tsx:225` — wrap `<table className="w-full text-sm">` in `<div className="overflow-x-auto">`, table gets `min-w-[720px]`. Close `</div>` after `</table>` (~:488).
- Optional: `hidden md:table-cell` on Notes th:235/td:465 + Equipment th:231/td:446 → drop min-w to `min-w-[560px]`.

### F2 — DialInSummary overflow (BROKEN below ~620px)
- `apps/crema/components/DialInSummary.tsx:20` — wrap in `<div className="mt-3 overflow-x-auto">`, table `w-full min-w-[560px] text-sm` (move `mt-3` to wrapper). Close after `</table>` (~:54).

### F3 — Page padding (do WITH F1/F2 — changes breakpoint math)
- `p-8` → `p-4 sm:p-8` on: `app/coffee/page.tsx:39`, `app/coffee/[beanId]/page.tsx:59`, `app/coffee/gear/page.tsx:37`, `app/login/page.tsx:15`, `app/loading.tsx:6`, `app/coffee/loading.tsx:6`, `app/coffee/[beanId]/loading.tsx:6` (all `mx-auto max-w-4xl p-8`).

### F4 — Cramped header rows
- `app/coffee/[beanId]/page.tsx:62` — add `flex-wrap`; `:63` inner div add `min-w-0`.
- `app/coffee/gear/page.tsx:51` + `:107` — add `flex-wrap`; `:52` + `:108` add `min-w-0`.

### F5 — Touch targets
- `components/BrewLogTable.tsx:471` → `-my-1 px-2 py-1 text-sm text-[#7a6a5d] hover:underline disabled:opacity-50`; `:479` → `-my-1 ml-1 px-2 py-1 text-sm text-red-600 hover:underline disabled:opacity-50`.
- `app/coffee/page.tsx:48,59,69` tab links — `px-1` → `px-2` (keep rest).
- `components/BrewLogForm.tsx:282` + `components/BrewLogTable.tsx:400` star buttons — add `p-1`.
- `app/globals.css:30-32` `.btn-sm` → `@apply px-3 py-2;` (one line, fixes ArchiveToggle/GrinderForm/EquipmentForm/BeanEditButton).

### F6 — Cosmetic (optional)
- `.page-title` (`globals.css:39`) → `text-2xl sm:text-3xl`.

## Acceptance criteria

- No horizontal page scroll at 375px and 320px on: `/coffee`, bean detail (with 9-col brew table + dial-in), `/coffee/gear`, `/login`
- Tables scroll INSIDE their wrappers only (header/nav stay put)
- All fixes above applied; `npm run build` exits 0
- Verify on prod after deploy: real phone or devtools 375px — bean page with brews
- Branch `feat/coffee-mobile`, PR, Turso untouched (no schema change), Vercel deploy per handoff procedure
