VPS := jimmy@49.12.71.240

.PHONY: test build build-rust build-jimsgarage build-chinahols deploy-jimsgarage deploy-chinahols deploy-standash deploy-baremetal deploy-rust

test:
	cargo test --workspace -q
	cd apps/jimsgarage && npm run typecheck

build: build-rust build-jimsgarage build-chinahols

build-rust:
	cargo build --release --bin jimsgarage-apps

build-jimsgarage:
	cd apps/jimsgarage && npm run build

build-chinahols:
	node apps/chinahols/scripts/build-static.mjs

deploy-jimsgarage: build-jimsgarage
	rsync -az --delete apps/jimsgarage/dist/ $(VPS):/home/jimmy/apps/sites/jimsgarage/

deploy-chinahols: build-chinahols
	rsync -az --delete apps/chinahols/site/ $(VPS):/home/jimmy/apps/sites/chinahols/

deploy-standash:
	rsync -az --delete apps/standash/ $(VPS):/home/jimmy/apps/sites/standash/

deploy-baremetal:
	rsync -az --delete apps/baremetal/ $(VPS):/home/jimmy/apps/sites/baremetal/

deploy-rust:
	cargo test --workspace -q
	rsync -az --delete Cargo.toml Cargo.lock Dockerfile.rust crates $(VPS):/home/jimmy/apps/jimsgarage-rust/
	ssh $(VPS) "cd /home/jimmy/apps/jimsgarage-rust && docker build -t jimsgarage-apps:latest -f Dockerfile.rust . && cd /home/jimmy/apps && docker compose up -d jimsgarage-apps"
