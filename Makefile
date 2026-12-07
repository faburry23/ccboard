# The only commands you need. Run from the repository root.
.PHONY: dev test test-verbose lint fmt build tester measure bench clean examples

# the network crates the core must never depend on, as in deny.toml (review SYS-22)
NETWORK_CRATES := reqwest|hyper|hyper-util|h2|h3|axum|ureq|tungstenite|tokio-tungstenite|async-tungstenite|websocket|ws|curl|isahc|attohttpc|minreq|surf|actix-web|warp|tide|tiny_http|rouille|quinn|socket2

dev:
	pnpm -C app tauri dev

# The server embeds the built board when it is compiled (crates/serve/build.rs; without
# it, a placeholder page), and app/dist is not in git: a fresh checkout (CI) has none.
# Built once when missing; `make build` and `make dev` build it again each time. Tauri's
# own `frontendDist` is that placeholder: the window loads the board from the server.
app/dist:
	pnpm -C app build

# One line per test binary or file, then what was ignored or failed by name; the full
# output is in target/test.log (scripts/test-summary.mjs). `make test-verbose` prints it all.
test: app/dist
	node scripts/test-summary.mjs

test-verbose: app/dist
	cargo test --workspace --no-fail-fast
	pnpm -C app test
	pnpm -C sdk/pane-sdk test

lint: app/dist
	cargo fmt --all --check
	cargo clippy --workspace --all-targets -- -D warnings
	cargo deny --manifest-path crates/core/Cargo.toml check bans
	@# a failing cargo tree or grep is a failure, not "nothing found" (review SYS-34)
	@tree=$$(cargo tree -p ccboard-core -e normal) || { echo "cargo tree failed"; exit 1; }; \
	if printf '%s\n' "$$tree" | grep -wE "$(NETWORK_CRATES)"; then \
		echo "ccboard-core depends on a network crate"; exit 1; fi
	@grep -rnE "std::net|TcpStream|TcpListener|UdpSocket" crates/core/src; rc=$$?; \
	if [ $$rc -eq 0 ]; then echo "ccboard-core has network code"; exit 1; fi; \
	if [ $$rc -ne 1 ]; then echo "the network-code grep failed"; exit 1; fi
	pnpm -C app lint
	pnpm -C sdk/pane-sdk lint
	node scripts/check-links.mjs

fmt:
	cargo fmt --all
	pnpm -C app fmt

# The .app only: the .dmg is the release's job (4.4, release.yml), and hdiutil fails to
# unmount its image on macOS 27 ("Resource busy") after the .app is already built.
# The `ccboard` command rides inside it for the hook (9.6b): Tauri wants the target triple
# in the sidecar's file name and drops it when bundling (Contents/MacOS/ccboard). The
# sidecar is named in tauri.sidecar.json, merged here only, so `cargo clippy` and `make
# dev` never need the file.
# The board is built first: the command's server embeds app/dist when it is compiled, and
# Tauri's own board build runs only after it (review SYS-23). tauri.sidecar.json also
# empties Tauri's `beforeBuildCommand`, so the board is built once (owner's note 2).
SIDECAR = app/src-tauri/binaries/ccboard-$(shell rustc -vV | sed -n 's/host: //p')
build:
	pnpm -C app build
	cargo build --release -p ccboard
	mkdir -p app/src-tauri/binaries
	cp target/release/ccboard $(SIDECAR)
	pnpm -C app tauri build --bundles app --config src-tauri/tauri.sidecar.json

# The tester kit (9.13): the .app with TESTER.md and the two scripts a tester without
# Rust runs (the app with the debug log on; CPU and memory samples to a CSV), zipped.
# `-y` keeps the symbolic links inside the .app's frameworks.
tester: build
	rm -rf target/release/tester && mkdir -p target/release/tester
	cp -R target/release/bundle/macos/ccboard.app target/release/tester/
	cp scripts/tester/TESTER.md scripts/tester/*.command docs/SECURITY.md target/release/tester/
	chmod +x target/release/tester/*.command
	cd target/release/tester && rm -f ../ccboard-tester.zip && zip -qry ../ccboard-tester.zip .
	@echo "target/release/ccboard-tester.zip"

# PLAN section 15. Example: make measure MEASURE_ARGS="--find --seconds 600"
# The eight-hour run (4.5): make measure MEASURE_ARGS="--find --seconds 28800 --interval 30 --log measure.csv"
MEASURE_ARGS ?= --find --seconds 60
measure:
	cargo build --release -q -p ccboard
	target/release/ccboard measure $(MEASURE_ARGS)

# The opt-in speed tests (PLAN 1.5; review B.6, B.7, B.12), in --release: a 220 MB log
# replayed, a paced replay started, turn 1's history; a search over 100 sessions under
# 100 ms (review STO-17); the hook under 500 ms (PLAN 7.8). The wall-clock budgets live
# here only, `--ignored` in the suites: `make test` never depends on the clock. Run after
# changing the adapter, the
# follower, the state or the watchers; CI runs it when they change. One at a time: two
# 228 MB parses in parallel contend for CPU and disk and miss the budget on a busy machine.
bench:
	cargo test --release -p ccboard-core --test replay_speed -- --ignored --nocapture --test-threads=1
	cargo test --release -p ccboard-core --test store search_over_a_hundred_sessions_is_fast -- --ignored --nocapture
	cargo test --release -p ccboard --test cli the_hook_answers_in_under_500_ms -- --ignored --nocapture

# The example panes need the SDK in their folders (examples/panes/README.md).
examples:
	pnpm -C sdk/pane-sdk build
	for d in examples/panes/*/; do cp sdk/pane-sdk/dist/index.js "$$d/pane-sdk.js"; done

clean:
	cargo clean
	rm -rf app/dist app/node_modules
