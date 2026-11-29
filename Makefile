# The only commands you need. Run from the repository root.
.PHONY: dev test lint fmt build measure clean

NETWORK_CRATES := reqwest|hyper|axum|ureq|tungstenite

dev:
	pnpm -C app tauri dev

test:
	cargo test --workspace
	pnpm -C app test
	pnpm -C sdk/pane-sdk test

lint:
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo deny --manifest-path crates/core/Cargo.toml check bans
	@if cargo tree -p ccboard-core -e normal | grep -E "$(NETWORK_CRATES)"; then \
		echo "ccboard-core depends on a network crate"; exit 1; fi
	pnpm -C app lint
	pnpm -C sdk/pane-sdk lint
	node scripts/check-links.mjs

fmt:
	cargo fmt --all
	pnpm -C app fmt

build:
	pnpm -C app tauri build

# PLAN section 15. Example: make measure MEASURE_ARGS="--find --seconds 600"
MEASURE_ARGS ?= --find --seconds 60
measure:
	cargo build --release -q -p ccboard
	target/release/ccboard measure $(MEASURE_ARGS)

clean:
	cargo clean
	rm -rf app/dist app/node_modules
