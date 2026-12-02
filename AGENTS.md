# AGENTS.md — jimsgarage

## Status & Autonomy
- **Live status:** PRODUCTION / ACTIVE DEVELOPMENT
- **Autonomy:** full — commit/push/deploy without asking when builds and tests are green. If anything looks off → ask Jimmy.
- **Gates before merge/deploy:** `make test` (`cargo test --workspace -q` + `apps/jimsgarage` TypeScript check) and `make build`.

## Architecture (De-Frameworked Rust + Static Vanilla Web)
Zero Next.js, React, Prisma, Tailwind, or Turborepo.

- **Static Sites** (served directly by Caddy `file_server` on `apps-1`, `0 MB` server RAM):
  - `apps/jimsgarage` (`jimsgarage.dev`): Vanilla TypeScript + HTML/CSS + Three.js, bundled via `esbuild` (`make build-jimsgarage`, `make deploy-jimsgarage`). Only 3 npm packages (`three`, `esbuild`, `typescript`).
  - `apps/chinahols` (`chinahols.jimsgarage.dev`): Pure static HTML/CSS/JS built via `node apps/chinahols/scripts/build-static.mjs` (`make deploy-chinahols`).
  - `apps/standash` (`standash.jimsgarage.dev`): Pure static HTML/CSS/JS (`make deploy-standash`).
  - `apps/baremetal` (`baremetal.jimsgarage.dev`): Pure static HTML/CSS/JS guide to Rust + Vanilla Web de-frameworking, downloadable Agent Skill & MCP absorption manifest (`make deploy-baremetal`).
- **Rust Multi-App Server** (`crates/` Cargo workspace, ~1.4 MiB RAM total in 1 Docker container `jimsgarage-apps` on `apps-1`):
  - `crates/shared`: SQLite WAL helper, Node-compatible `scrypt` & HMAC auth, CSRF middleware, rate limiter, HTML escaping, security headers.
  - `crates/crema` (`crema.jimsgarage.dev`, `:3007`): Coffee brew tracker + embedded Vanilla UI (`crema.db`).
  - `crates/pantry` (`pantry.jimsgarage.dev`, `:3006`): AI recipe generator (OpenRouter) & pantry inventory + embedded Vanilla UI (`pantry.db`).
  - `crates/wesplit` (`wesplit.jimsgarage.dev`, `:3005`): Group expense splitter + embedded Vanilla UI (`wesplit.db`).
  - `crates/server`: Unified binary (`jimsgarage-apps`) supporting `--only crema|pantry|wesplit` for local dev.

## Deployment (Hetzner `apps-1` VPS `49.12.71.240`)
Config source of truth lives in `/home/jimmy/dev/hetzner-infra/server/{Caddyfile,docker-compose.yml}`.

- **Static sites:** `make deploy-jimsgarage`, `make deploy-chinahols`, `make deploy-standash`, `make deploy-baremetal`
- **Rust apps (`crema`, `pantry`, `wesplit`):** `make deploy-rust`
