# Homepage Redesign — Master Plan

> Executable without prior context. Repo: `/home/vincerhodes/dev/jimfolio-monorepo`.
> Hub app: `apps/jimfolio` (Next.js 16.2.0, React 19, Tailwind v3.4.18, Framer Motion, lucide-react).
> Goal mode active. Planning-first rule satisfied by this doc.

## Verified live apps (external check 2026-07-26, api.hackertarget.com via proxy)

All 11 return 200 or 307 (307 = password gate / redirect — OK):

| App | URL | Status | Vercel project |
|---|---|---|---|
| jimfolio (hub) | https://jimfolio.space | 200 | prj_X0bMxkRBE6DC2ygww4lV0bd9E61r |
| wealthinequality | https://wealthinequality.jimfolio.space | 200 | prj_EmAgxQW3sQAnIDZ9eLIUV6fp9R3V |
| sweet-reach | https://sweet-reach.jimfolio.space | 200 | prj_eKgPHuE3iMPG4ZU8HQiLFqVn1zqU |
| connexia | https://connexia.jimfolio.space | 200 | prj_zaEArSyM8SH03Gdto80tTqLUALWO |
| chinahols | https://chinahols.jimfolio.space | 200 | prj_cO8wYZNLcxzJXXeAakl5VqCsJR6N |
| wesplit | https://wesplit.jimfolio.space | 307 | prj_0pqlBWjCwRleYZsBMGgHUEfhu2py |
| standash | https://standash.jimfolio.space | 200 | prj_BiHaQVIh0UqYxX1oarPe57qiz6bs |
| jade-chinese | https://jade-chinese.jimfolio.space | 200 | prj_v2rPoziUckjd4wAUKaTN1DqSFRwb |
| powerbi | https://powerbi.jimfolio.space/course/ | 307 | prj_cfVqFpOdGiAu5r5kOpFq90LfaKi4 |
| crema | https://crema.jimfolio.space | 307 (gate) | prj_H6Xtl4MRmFMPrDpiSs6ShVLQAUUr |
| pantry | https://pantry.jimfolio.space | 307 (gate) | prj_H78L6tFCuylAsHJu5XAySuqo8tji |

pantry is MISSING from current homepage. Current homepage = hardcoded per-app sections in `apps/jimfolio/app/page.tsx`, permanently dark, stale "01 / 07" count, layout metadata still "Create Next App".

## Design direction

- **Light mode default, dark mode toggle.** Tailwind `darkMode: 'class'`. Choice persisted in localStorage, inline no-FOUC script in layout `<head>`. Default = light (ignores prefers-color-scheme once user has chosen).
- Light: warm off-white bg (stone-50), stone-900 text, stone-200 borders. Dark: #0a0a0a bg, stone-100 text, white/10 borders. Theme toggle = lucide Sun/Moon button in header.
- **Data-driven registry:** `apps/jimfolio/app/apps.ts` — single array `{ name, slug, url, tagline, blurb }` for all 10 linked apps. page.tsx maps over it. No hand-duplicated sections.
- **Layout:** compact hero (not full-screen), responsive card grid (`grid-cols-1 sm:grid-cols-2 lg:grid-cols-3`), header with wordmark + theme toggle + contact icons, simple footer. Keep Framer Motion, subtle only.
- Fix: layout metadata → "Jimfolio — Jimmy Rhodes"; remove stale "01 / 07" count (or derive from registry length).

## Back-link spec (consistent across apps)

- Label: `← jimfolio.space`, href `https://jimfolio.space`, visible without scrolling where a nav/header exists.
- Add to each app's existing header/nav component; if none, site footer.
- sweet-reach: relabel existing sidebar link `apps/sweet-reach/components/Sidebar.tsx:110`.
- wealthinequality: adjust footer credit `apps/wealthinequality/app/sections/CallToAction.tsx:112` to label.
- standash: canvas button exists `apps/standash/game.js:820-830` — update label text to match.
- Add new: chinahols (Next app, plain CSS), connexia, crema (`app/layout.tsx` nav), jade-chinese, pantry (`app/layout.tsx` nav), powerbi, wesplit.

## Phases

### Phase 1 — Homepage redesign (apps/jimfolio)
1. `tailwind.config.js`: add `darkMode: 'class'`.
2. `app/layout.tsx`: real metadata, no-FOUC inline theme script, `suppressHydrationWarning` on `<html>`.
3. `app/apps.ts`: registry (10 apps, powerbi url includes `/course/`).
4. `app/components/ThemeToggle.tsx` + rewrite `app/page.tsx` (server component shell + client theme provider as needed; grid cards from registry).
5. `app/globals.css`: light/dark CSS vars, keep glass-panel/text-gradient adapted for both schemes.

### Phase 2 — Back-links (10 apps)
Per back-link spec above. Minimal diffs, match each app's styling idiom (Tailwind v3 / v4 / plain CSS / canvas).

### Phase 3 — Verify
```sh
cd apps/jimfolio && npm run build          # green
# build every touched app:
for a in sweet-reach wealthinequality chinahols connexia crema jade-chinese pantry powerbi wesplit; do (cd apps/$a && npm run build) || echo "FAIL $a"; done
# standash is static — no build; eyeball game.js edit
# external link check (proxy required — GFW):
for d in wealthinequality sweet-reach connexia chinahols wesplit standash jade-chinese powerbi crema pantry; do
  curl -s -x http://127.0.0.1:7897 "https://api.hackertarget.com/httpheaders/?q=https://$d.jimfolio.space" | grep -oP 'HTTP/\S+ \K\d+' | head -1
done   # expect only 200/307
```

### Phase 4 — Ship
- Branch `feat/homepage-redesign`, Conventional Commits, push. PR only with explicit user approval.
- Deploys: check git-link per project (`get_project`); git-linked projects auto-deploy on merge. crema + pantry = manual `npx vercel@latest deploy --prod --yes --token <mcp access_token>` (see HANDOFF.md). Jimfolio deploy mechanism to confirm via `get_project prj_X0bMxkRBE6DC2ygww4lV0bd9E61r`.

## Constraints
- Do NOT touch coffee-domain files in apps/crema beyond the nav back-link (parallel session owns coffee work — avoid `app/coffee/**`).
- planning/ is gitignored — never commit it.
- GFW: curl needs `-x http://127.0.0.1:7897`; git/gh may need `http.proxy`.

## Acceptance (shell-testable)
- [ ] `npm run build` green in apps/jimfolio + all touched apps
- [ ] `grep -c "jimfolio.space" apps/jimfolio/app/apps.ts` == 10 (registry entries)
- [ ] Each deployed app source contains `https://jimfolio.space` back-link (grep per app)
- [ ] External check: all linked domains 200/307
- [ ] Homepage html contains `darkMode: 'class'` wiring + toggle; light theme is default
