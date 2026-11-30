VPS := jimmy@49.12.71.240

.PHONY: test build build-rust build-jimfolio build-chinahols deploy-jimfolio deploy-chinahols deploy-standash deploy-rust

test:
	cargo test --workspace -q
	cd apps/jimfolio && npm run typecheck

build: build-rust build-jimfolio build-chinahols

build-rust:
	cargo build --release --bin jimfolio-apps

build-jimfolio:
	cd apps/jimfolio && npm run build

build-chinahols:
	node apps/chinahols/scripts/build-static.mjs

deploy-jimfolio: build-jimfolio
	rsync -az --delete apps/jimfolio/dist/ $(VPS):/home/jimmy/apps/sites/jimfolio/

deploy-chinahols: build-chinahols
	rsync -az --delete apps/chinahols/site/ $(VPS):/home/jimmy/apps/sites/chinahols/

deploy-standash:
	rsync -az --delete apps/standash/ $(VPS):/home/jimmy/apps/sites/standash/

deploy-rust:
	cargo test --workspace -q
	rsync -az --delete Cargo.toml Cargo.lock Dockerfile.rust crates $(VPS):/home/jimmy/apps/jimfolio-rust/
	ssh $(VPS) "cd /home/jimmy/apps/jimfolio-rust && docker build -t jimfolio-apps:latest -f Dockerfile.rust . && cd /home/jimmy/apps && docker compose up -d jimfolio-apps"
