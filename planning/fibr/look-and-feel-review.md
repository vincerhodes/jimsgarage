# Fibr look-and-feel review — 2026-07-30

Method: local dev (port 3116, prod Turso, throwaway user `review-throwaway@example.com`,
wiped after), headless-Chrome CDP screenshots at 390x844 (mobile) and 1440x900 (desktop)
of `/login` `/signup` `/` `/search` `/history` `/settings` `/account`, plus the featured
card on https://jimfolio.space. Reference points: RN original `~/dev/Fibr`, sister apps
`apps/pantry` + `apps/crema`, homepage redesign (PR #14).

## Verdict

Faithful port of the RN app (ring, streak card, week chart, suggestions, grouped search
list all present and visually right); desktop is clean at every page; homepage featured
card looks great. All real problems are mobile header + logged-out nav.

## Polish bugs (fixed in this branch)

1. **Mobile header breaks at <=400px** (every page, worst when logged in).
   `nav` is a no-wrap flex row of logo + 5 tabs + back-link + username + logout:
   "Account" is clipped, username/logout/back-link are pushed off-screen, and the 🌾
   emoji wraps onto a second line with the active-tab underline detached below.
   Pantry/crema share the same Nav pattern but have fewer/shorter items so they squeak by.
   Fix: `apps/fibr/app/layout.tsx` — nav becomes horizontally scrollable on small
   screens (`gap-3 sm:gap-6`, `whitespace-nowrap`, logo `shrink-0`);
   `apps/fibr/components/Nav.tsx` — every item `shrink-0`, back-link + username hidden
   below `sm` (they're redundant on mobile: Account page covers logout context,
   back-link is desktop chrome).

2. **Login/signup render the full app nav when logged out.**
   All 5 links are dead ends (middleware bounces them back to /login). Pantry has the
   same wart (family fix can follow separately).
   Fix: `apps/fibr/components/Nav.tsx` — section links render only when `userName` is
   set (middleware already guarantees only login/signup render logged-out).

3. **USDA toggle shows "(no key)" when `USDA_API_KEY` is unset.**
   Dev artifact leaking into UI copy (local-only; prod has the key).
   Fix: `apps/fibr/components/SearchClient.tsx` — toggle hidden entirely when
   `!hasUsdaKey` (it can't do anything without the key anyway).

## Nice-to-haves (NOT done)

- Horizontal-scroll strips (search category pills, home suggestion cards) show a gray
  scrollbar track in Chrome. A `scrollbar-hide` utility would polish; left out to keep
  the diff minimal.
- Dark mode: homepage established a light/dark language, but fibr/pantry/crema are all
  light-only — that's a family-wide decision, out of scope here.
- Pantry + crema share the same mobile-nav fragility (fewer items, so latent). If fibr's
  fix is liked, port it across.

## Explicitly checked, not bugs

- Pale mint Log in / Sign up buttons in screenshots = `disabled:opacity-50` with empty
  fields; enabled state is solid emerald (#10b981).
- Desktop (1440px) header, all pages: clean.
- Home suggestions ("Next sprouts to try"), streak card, week chart, export/clear
  controls: all render correctly on both viewports.
- Featured card on jimfolio.space: good.
