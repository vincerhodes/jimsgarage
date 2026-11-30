# Vercel Migration — Reusable Per-App Pattern

> Distilled from the crema pilot (completed 2026-07-19). Executable by a fresh
> session with no prior context. Reference implementation: `apps/crema/`.
> Read `planning/HANDOFF.md` "GFW/proxy lessons" before any cutover work.

## Preconditions

- `export PATH="$HOME/.turso:$PATH"` — turso CLI is NOT on default PATH.
- `turso auth whoami` → `vincerhodes`.
- Vercel auth: no CLI login. The Vercel MCP OAuth token doubles as a REST API
  Bearer token:
  ```sh
  TOKEN=$(python3 -c 'import json,glob;print(json.load(open(glob.glob("/home/vincerhodes/.kimi-code/credentials/mcp/vercel-*-tokens.json")[0]))["access_token"])')
  ```
  Works against `https://api.vercel.com` (project create, env vars, deploy,
  domains). **Expires ~hourly; refresh flow unknown — re-check on 401.**
- Team: `vincerhodes-projects` (`team_nLguuJfJkPab7qCZwHgvegAP`). Pass
  `?teamId=team_nLguuJfJkPab7qCZwHgvegAP` (or `&teamId=...`) on every API call.
- GFW: `curl` ignores the system proxy. For blocked endpoints always
  `curl -x http://127.0.0.1:7897`. `api.vercel.com` is NOT blocked (no proxy
  needed); `*.vercel.app` and `vercel-dns.com` ARE GFW-poisoned locally — use
  `mcp__vercel__web_fetch_vercel_url` to fetch `*.vercel.app` pages.

## Step 0 — Data (DB apps only, e.g. wesplit, sweet-reach, veriflow)

VPS is deleted; production data, if any, only survives in local sqlite files
in the repo. Check first:

```sh
ls apps/<app>/prisma/*.db
```

- If a `.db` exists: export/verify/import/verify — never skip a step.
  Import into Turso via `turso db shell <db> < dump.sql` (see Step 1).
- If no `.db` exists locally: the app's production data may be lost with the
  VPS. Confirm with the user before proceeding (they may have a backup).

## Step 1 — Turso database

```sh
turso db create <app>
turso db show <app> --url          # libsql://<app>-vincerhodes.aws-us-west-2.turso.io
turso db tokens create <app>       # auth token
```

Apply schema — **prisma migrate CLI does NOT support libSQL**; pipe the
migration SQL directly:

```sh
turso db shell <app> < apps/<app>/prisma/migrations/<latest>_init/migration.sql
turso db shell <app> ".tables"     # verify
```

Seed (if the app has `prisma/seed.ts` — it must use the shared `lib/db.ts`
client so it targets whichever DB is configured):

```sh
cd apps/<app> && TURSO_DATABASE_URL=... TURSO_AUTH_TOKEN=... npx tsx prisma/seed.ts
```

## Step 2 — Code changes (pattern from crema)

1. `apps/<app>/lib/db.ts` — Prisma + libSQL adapter with sqlite-file fallback
   (copy verbatim from `apps/crema/lib/db.ts`). Deps:
   `@prisma/adapter-libsql`, `@libsql/client` (pilot used Prisma 5.22).
2. `apps/<app>/prisma/schema.prisma` — add `previewFeatures = ["driverAdapters"]`
   to the generator block. Provider STAYS `sqlite` — do not change it.
3. `apps/<app>/next.config.ts` — conditional basePath so local dev keeps the
   old nginx path but Vercel serves at root:
   ```ts
   basePath: process.env.VERCEL ? "" : "/<app>",
   ```
4. `apps/<app>/lib/api-base.ts` — `export const API_BASE = process.env.NEXT_PUBLIC_API_BASE ?? "";`
   All client-side fetches must prefix `API_BASE`. Add
   `NEXT_PUBLIC_API_BASE=/<app>` to `apps/<app>/.env.local` (bash heredoc —
   Write/Edit tools refuse .env files).
5. Add real `TURSO_DATABASE_URL` + `TURSO_AUTH_TOKEN` to `apps/<app>/.env.local`
   (bash heredoc, same reason).
6. Local round-trip against Turso (bean/brew equivalent for the app), then
   clean test rows. `npm run build` must be green.

## Step 3 — Vercel project + env vars

```sh
curl -s -X POST "https://api.vercel.com/v11/projects?teamId=$TEAM" \
  -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"name":"<app>","framework":"nextjs"}'
```

Env vars (production + preview) — one call per var:

```sh
curl -s -X POST "https://api.vercel.com/v10/projects/<app>/env?upsert=true&teamId=$TEAM" \
  -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
  -d '{"key":"<KEY>","value":"<VALUE>","type":"sensitive","target":["production","preview"]}'
```

Typical set: `TURSO_DATABASE_URL` (encrypted), `TURSO_AUTH_TOKEN` (sensitive),
plus app-specific secrets (`OPENROUTER_API_KEY` sensitive, `OPENROUTER_MODEL`
encrypted). Values come from `apps/<app>/.env.local`. Do NOT set
`NEXT_PUBLIC_API_BASE` on Vercel — basePath is "" there.

## Step 4 — Deploy (REST API file-upload; no git integration)

Pilot used `POST /v13/deployments` with git-tracked files from `apps/<app>`.
Constraints learned:

- **`rootDirectory` must stay `null`** on the project — file-upload deploys
  conflict with a rootDirectory setting. Keep null unless git integration is
  set up later.
- Build the `files` array from `git ls-files apps/<app>` (paths relative to
  the app root), inline `data` (base64 for binaries). Payload shape:
  `{"name":"<app>","target":"production","files":[{"file":"<path>","data":"..."}],"projectSettings":{"framework":"nextjs","rootDirectory":null}}`
- Poll `GET /v13/deployments/<id>` until `readyState: READY`.

If this becomes repetitive across apps, write a small deploy script — but only
after a second app proves the shape.

Deploy-time failure modes hit so far:
- `tsconfig.json` extending `@jimfolio/typescript-config/*` — the shared
  package is NOT shipped in a file-upload deploy. Inline the merged config
  into the app's tsconfig (sweet-reach, 2026-07-19).
- Missing `"postinstall": "prisma generate"` — Vercel builds fail with
  "outdated Prisma Client" when collecting page data. Every Prisma app needs it.
- TLS stuck after CNAME lands (HTTP works, HTTPS "Broken pipe" everywhere):
  force a fresh `forceNew=1` production deploy to kick cert issuance.

## Step 5 — Domain + DNS

1. Add domain to project:
   ```sh
   curl -s -X POST "https://api.vercel.com/v10/projects/<app>/domains?teamId=$TEAM" \
     -H "Authorization: Bearer $TOKEN" -H "Content-Type: application/json" \
     -d '{"name":"<app>.jimfolio.space"}'
   ```
2. DNS via Cloudflare API (added 2026-07-19; replaces manual Namecheap step):
   ```sh
   CF=$(cat ~/.config/cloudflare/token)   # all-zones DNS-edit token
   ZONE=6cbc3b23af4420f19cbfc002b620145c  # jimfolio.space
   curl -s -x http://127.0.0.1:7897 -X POST "https://api.cloudflare.com/client/v4/zones/$ZONE/dns_records" \
     -H "Authorization: Bearer $CF" -H "Content-Type: application/json" \
     -d '{"type":"CNAME","name":"<app>","content":"cname.vercel-dns.com","proxied":false,"ttl":1}'
   ```
   `proxied` MUST be false (Cloudflare proxy in front of Vercel breaks TLS).
3. Vercel issues SSL once DNS resolves. If HTTPS stalls (HTTP works, TLS
   "Broken pipe"): force a `forceNew=1` redeploy to kick cert issuance.
4. SSO protection: set `ssoProtection = all_except_custom_domains` on the
   project so `*.vercel.app` URLs stay behind Vercel Authentication but the
   custom domain is public. (Pilot set this via project update; keep it.)

## Step 6 — Smoke tests (GFW-aware)

The Nexitally tunnel kills TLS to `*.<custom-domain>` specifically (relay-side
DNS poisons the vercel-dns.com CNAME chain) — local curl to the custom domain
is impossible. Procedure that worked for crema:

1. Find the project alias: `https://<app>-<hash>-vincerhodes-projects.vercel.app`
   (or stable `<app>.vercel.app` alias).
2. Temporarily disable SSO protection, run smoke tests against the alias via
   `curl -x http://127.0.0.1:7897` (vercel.app works through the tunnel),
   then restore `ssoProtection = all_except_custom_domains`.
3. External custom-domain check (works through proxy):
   ```sh
   curl -s -x http://127.0.0.1:7897 "https://api.hackertarget.com/httpheaders/?q=https://<app>.jimfolio.space" | head -1
   # expect: HTTP/1.1 200 OK   (http:// gives a benign 308 → https)
   ```
4. Full user-flow round-trip on the alias (write path + read path), then
   delete test rows from Turso.
5. **Server-action smoke tests via curl** (learned from wesplit, 2026-07-19):
   - Login forms using `useActionState`: extract hidden inputs from the HTML
     (`$ACTION_REF_x`, `$ACTION_1:0` with `&quot;`→`"`, `$ACTION_1:1`,
     `$ACTION_KEY`) and POST them as multipart fields verbatim, plus the raw
     form fields. No `Next-Action` header needed. Success = 303 + Set-Cookie.
   - Direct action calls (e.g. `addExpense`): get the action ID from the
     deployed JS chunks — fetch the page's `/_next/static/chunks/*.js` and
     grep for `createServerReference)("…","actionName")`. POST multipart with
     header `Next-Action: <id>`, form fields as `1_<name>`, and the model
     field `0=["$K1"]` **LAST** — if `0` comes first the server decodes an
     empty FormData and the action fails validation silently (cost hours).
   - 500 + "Failed to find Server Action" in runtime logs = wrong/stale ID,
     not an app bug. Runtime logs: `mcp__vercel__get_runtime_logs`.

## Step 7 — Wrap-up per app

- Update `planning/HANDOFF.md` (live URL, project id, deploy id, deviations).
- No VPS cleanup needed (VPS deleted 2026-07-19). `deploy/deploy.sh` is
  obsolete — do not resurrect.

---

# Migration Backlog

VPS deleted 2026-07-19 — **every app below is offline** until re-homed.
Order: DB apps first (data at risk / highest restore value), then static.

## Tier 1 — DB apps (Prisma)

| # | App | Local db file | Notes |
|---|-----|---------------|-------|
| 1 | `wesplit` | `apps/wesplit/prisma/wesplit.db` ✓ | CONFIRMED FIRST (user, 2026-07-19). Data export/import via Step 0/1. Was linked from chinahols (commit b92488f). |
| 2 | `sweet-reach` | `apps/sweet-reach/prisma/dev.db` ✓ | CONFIRMED (user, 2026-07-19): db holds only fake seed data — **schema-only migration, no import needed**. |

~~veriflow~~ — **binned by user 2026-07-19** (no local .db, data lost with VPS; app not worth re-homing). Moved to Tier 3 archive.

## Tier 2 — Node apps, no database (trivial once pattern proven)

`chinahols`, `connexia`, `jade-chinese`, `jimfolio`, `powerbi`, `standash`,
`wealthinequality`, `toboggan-run` (user WIP — do not touch; user migrates
it themselves or explicitly hands it over).

Skip Steps 0–1 (no Turso). May still need Steps 3–6 minus DB env vars.

## Tier 3 — DELETED (user decision 2026-07-19)

`fantasy-league`, `JADEChinese`, `powerbi-old`, `veriflow` — all deleted from
the tree, not archived. Recoverable from git history if ever needed.
