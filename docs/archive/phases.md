# Phases and steps: the record

> **Archived 2026-12-07.** PLAN.md section 14 as it stood, with the steps done. Kept for its
> history and for what each step's "Done when" asked: do not edit it. The steps still open
> moved to [docs/plans/steps.md](../plans/steps.md); open work is tracked in
> [TODO.md](../../TODO.md). `ref:` paths name files of the former reference, no longer available.


Each step: **Do**, **Files**, **Look at** (reference), **Test**, **Done when**.
Sizes: S = under half a day, M = one or two days, L = three to five days.

### Phase 0 — scaffold

- [x] **0.1 Repository and workspace** (S)
  **Do:** create the repository (owner decides where). Cargo workspace with `crates/core`,
  `crates/serve`, `crates/cli`; `pnpm create tauri-app` in `app/` with React and
  TypeScript; `Makefile` with `dev`, `test`, `lint`, `fmt`, `build`, `measure`,
  `clean`; `deny.toml` banning `reqwest`, `hyper`, `ureq`, `tungstenite`, `axum` in
  `ccboard-core`; copy this file as `PLAN.md`; create `TODO.md`, `CHANGELOG.md`,
  `LICENSE` (MIT), a one-paragraph `README.md`.
  **Done when:** `make lint test` passes on the empty project; `pnpm -C app tauri dev`
  opens a window titled "ccboard".
- [x] **0.2 CI** (S)
  **Do:** `.github/workflows/ci.yml` on push and pull request: matrix `ubuntu-latest`,
  `macos-latest`, `windows-latest`; steps: Rust toolchain, Node 22 + pnpm 9 with cache,
  Linux Tauri system packages (`libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`,
  `librsvg2-dev`), `cargo deny check bans`, `make lint`, `make test`, and this check:
  `cargo tree -p ccboard-core -e normal | grep -E "reqwest|hyper|axum|ureq|tungstenite" && exit 1 || true`.
  `release.yml` on tags `v*` with `tauri-apps/tauri-action` building `.dmg`,
  `.AppImage`, `.deb`, `.msi`; signing steps run only when the secrets exist.
  **Done when:** a push is green on three OSes; a test tag produces four artefacts.
- [x] **0.3 Docs and fixtures** (S)
  **Do:** `docs/LOG_FORMAT.md` and `tests/fixtures/*.jsonl` were already copied by the
  lead when the repository was created; check they are there and do not change them.
  Write `docs/SECURITY.md` from section 11; `docs/MEASURE.md` from
  section 15 without numbers; `docs/PROTOCOL.md` from Appendix B; `docs/PANES.md` from
  section 9.2.
  **Done when:** the files exist and `make lint` runs a markdown link check that passes.

### Phase 1 — the core, usable from the terminal

- [x] **1.1 Event model** (S)
  **Do:** `crates/core/src/model.rs`: Appendix A as Rust enums and structs with serde.
  **Look at:** `ref:src/ccview/model.py`.
  **Test:** serde round trip for every variant; unknown fields ignored.
  **Done when:** tests pass; `cargo doc` shows every field documented in one line.
- [x] **1.2 Adapter, part 1: envelope, assistant lines, prompts** (M)
  **Do:** `adapter/claude/`: envelope fields; `assistant` lines, one block per line
  (`text`, non-empty `thinking`, `tool_use` with the one-line `summary`); `user` lines
  that are prompts, meta text, slash commands, compaction summaries; queued prompts
  from `attachment` lines; `system` subtypes `turn_duration` and `compact_boundary`;
  `cost-state`; title lines; turn numbering; `Skipped`.
  **Look at:** `docs/LOG_FORMAT.md` §2–4, §8; `ref:src/ccview/parser.py`;
  `ref:src/ccview/summary.py`; `ref:tests/test_parser.py`.
  **Test:** port the parser tests that cover these parts.
  **Done when:** ported tests pass; `Skipped` is zero on every fixture for these parts.
- [x] **1.3 Adapter, part 2: tool results** (M)
  **Do:** pair `tool_result` to its call by `tool_use_id`; `is_error` rules (absent =
  false; `returnCodeInterpretation` = benign); error kind by content prefix;
  `toolUseResult` as object, list or string; keep the `DATA_KEYS` subset in
  `ToolResult.data`; a second result for one call becomes `Notice{kind:"interrupted"}`
  when it is an interruption, else `Skipped("second-result")`; duration from
  timestamps; spilled outputs referenced by path, not read; AskUserQuestion answers.
  **Look at:** `docs/LOG_FORMAT.md` §5–6; `ref:src/ccview/parser.py`.
  **Test:** port the remaining parser tests.
  **Done when:** all ported parser tests pass.
- [x] **1.4 Adapter, part 3: to-dos, background tasks, context, usage** (M)
  **Do:** `TodoUpdate` from both mechanisms; `BackgroundStart`/`BackgroundEvent`;
  `ContextInfo`; `Usage`; `Compaction`.
  **Look at:** `docs/LOG_FORMAT.md` §7; `ref:tests/fixtures/tasks.jsonl`,
  `todowrite.jsonl`; `ref:src/ccview/parser.py`.
  **Test:** port the tests; add `tests/real_logs.rs` behind `CCBOARD_REAL_LOGS=1`.
  **Done when:** `CCBOARD_REAL_LOGS=1 cargo test -p ccboard-core --test real_logs`
  reports zero skipped on every local log, printing counts only.
- [x] **1.5 Follower** (M)
  **Do:** `follow/`: `locator.rs`, `tailer.rs` (notify + 1 s fallback; replaced and
  truncated file detection), `status.rs` (file plus inference rules of 7.2), `wake.rs`,
  `follower.rs` emitting batches with `replay`.
  **Look at:** `ref:src/ccview/locator.py`, `tailer.py`, `status.py`,
  `core/follower.py`; `ref:NOTES.md` "Decisions".
  **Test:** temp directory as `CLAUDE_CONFIG_DIR`; a growing log; a replaced file; a
  `/clear` (new file and pointer); a session without a hook; status inference cases.
  **Done when:** tests pass; replay of a 220 MB, 30k-line log (generate it from
  fixtures in the test) completes in under 2 s on the owner's Mac; a follower on a
  quiet log shows 0.0 % CPU over 60 s with `make measure`.
- [x] **1.6 Derived state** (L)
  **Do:** `state/`: every slice of section 7.3 with `apply` and `snapshot`.
  **Look at:** the "port from" column of 7.3. Read each reference pane file fully:
  what it shows is what the slice must hold.
  **Test:** one test file per slice, driven by fixtures; `insta` snapshots of
  `snapshot()`. Copy the counts the reference's tests assert for `mixed.jsonl`.
  **Done when:** every slice has tests; counts match the reference.
- [x] **1.7 Watchers** (M)
  **Do:** `watch/risk.rs`, `secrets.rs`, `claims.rs`; the follower runs them on every
  batch and appends `Finding` events.
  **Look at:** `ref:src/ccview/watch/*.py` and the three test files.
  **Test:** port every test case.
  **Done when:** ported tests pass, including quoted text not being a command.
- [x] **1.8 Store** (L)
  **Do:** `store/`: schema of 7.5 with migrations (a `schema_version` table), the
  recorder, the indexer, FTS, search, sessions, stats, history, approvals, notes,
  bookmarks, layouts, settings, retention, `reindex`.
  **Look at:** the files listed in 7.5.
  **Test:** temp directory; search finds a prompt, a command, a path; stats on a
  fixture; retention removes only what it should; `reindex` rebuilds the same rows.
  **Done when:** tests pass; search over 100 archived fixture sessions answers in
  under 100 ms.
- [x] **1.9 Exporters** (M)
  **Do:** `export/`: markdown, html, json, review, redact.
  **Look at:** `ref:src/ccview/export/*.py` and their tests.
  **Test:** port; expected outputs for fixtures under `tests/expected/`.
  **Done when:** outputs match the reference's for the same fixtures (whitespace
  differences allowed; document them).
- [x] **1.10 CLI** (M)
  **Do:** `crates/cli`: `status [--short]` (exit codes as the reference), `sessions`,
  `grep`, `stats`, `history`, `approvals`, `export`, `clean`, `reindex`, `ps`,
  `hook [--carry-over]`, `init`, `audit`, `import-ccview` (copies the reference's
  `~/.claude/ccview/archive`, layouts, notes, bookmarks, `keys.json`; asks first).
  **Look at:** `ref:src/ccview/cli.py`, `statuscmd.py`, `ps.py`, `clean.py`,
  `hook.py`.
  **Test:** `assert_cmd` for every command on fixtures; the hook runs in under 50 ms
  and prints nothing.
  **Done when:** `ccboard status --short` prints the real state on the owner's
  machine; `ccboard grep <word>` finds it in the owner's imported archive.
- [x] **1.11 Read-only SQL and the schema document** (M)
  **Do:** `ccboard query "<sql>" [--limit N] [--json] [--params a,b]`: opens the
  database **read-only** (`?mode=ro`), refuses any statement that is not read-only
  (rusqlite `Statement::readonly()`), wraps the query as `SELECT * FROM (<sql>) LIMIT
  N` with N = 50 by default and 1000 at most, stops a query after 5 s (SQLite progress
  handler), prints a table or JSON. The same function is exposed in core as
  `store::query_readonly(sql, params, limit)` for phase 8. Generate `docs/SCHEMA.md`
  from the schema (table, column, type, one-line meaning taken from a `COMMENT`
  map in `db.rs`) with a test that fails when the document is stale.
  **Test:** a `SELECT` works and is limited; an `UPDATE` is refused; a `SELECT` with a
  recursive CTE that never ends is stopped at 5 s; the schema document matches.
  **Done when:** this works on the owner's imported archive:
  ```
  ccboard query "SELECT turn, LENGTH(text) - LENGTH(REPLACE(text,'a','')) AS a_count FROM answers WHERE session_id = ? ORDER BY turn" --params <id>
  ```

### Phase 2 — protocol and server

- [x] **2.1 Frames** (S)
  **Do:** `protocol/frames.rs`: Appendix B as serde types.
  **Test:** round trip; unknown types and fields ignored.
  **Done when:** tests pass; `docs/PROTOCOL.md` matches the code.
- [x] **2.2 Hub** (M)
  **Do:** `protocol/hub.rs`: one follower per followed session, reference-counted by
  subscriptions, closed 30 s after the last leaves; snapshot in chunks under 1 MB; one
  bounded queue per client (a client 1,000 frames behind is disconnected, the hub never
  blocks); deltas; `select` broadcast; `history` on demand with cached turn offsets;
  `status` on change and every 5 s; `system` samples once per second only while a
  client asked.
  **Look at:** `ref:src/ccview/monitor/hub.py`.
  **Test:** two fake clients; the slow one is dropped, the fast one gets every frame; a
  session switch sends `session{switched:true}`; a subscription to a project with no
  session gets `none`, then `session` when one appears.
  **Done when:** tests pass.
- [x] **2.3 Server** (M)
  **Do:** `crates/serve`: axum; `GET /` serves the built board (embedded) with
  `Cache-Control: no-store`; `GET /api/health` without token; `/ws` requires the token
  in `hello`; `Origin` must match the `Host` when present; `--tailscale` runs
  `tailscale serve` in the foreground, reads `Tailscale-User-Login`, supports
  `--allow LOGIN`, and refuses a proxied request (`X-Forwarded-For` present) that has
  no login header. The CLI gets `ccboard serve [--port N] [--tailscale] [--allow LOGIN]`.
  **Look at:** `ref:src/ccview/monitor/server.py`, `ref:src/ccview/tailscale.py` and
  their tests; `ref:PLAN.md` §8.2 "Access, as built".
  **Test:** port the security tests (bad token 4403, bad origin refused, proxied without
  login refused); health works without token.
  **Done when:** `ccboard serve` prints `http://127.0.0.1:<port>/?token=...` and a
  browser shows a placeholder page from the embedded assets; `ccboard audit` lists the port.

### Phase 3 — the board

- [x] **3.1 Transport and store** (M)
  **Do:** `transport/ws.ts` (token from URL to `sessionStorage`, hello, subscribe,
  reconnect with backoff, "last update N s ago"); Zustand store with every slice and
  `store/apply.ts`; a `FakeTransport` that replays a frames fixture for tests
  (generate `tests/fixtures/frames/mixed.json` from `mixed.jsonl` with a small Rust
  test helper in `crates/cli`, `ccboard dump-frames <log>`).
  **Test:** apply every frame type; reconnect after a closed socket.
  **Done when:** a page shows the raw status and event count from a live session.
- [x] **3.2 Layout and shell** (L)
  **Do:** layout tree (9.3), `Split`, `Leaf`, dividers, presets, `last` saving; `Strip`;
  `PaneFrame` with edge colour rules, title, counters, unread dot, tile/full switch by
  threshold, error boundary; zoom and back; focus model (one focused pane, visible
  ring, `Alt+arrows`); the key registry with clash rules (3.4) and the hints helper;
  theme tokens (Appendix C) and system theme detection; density.
  **Look at:** `ref:src/ccview/ui/workspace.py`, `ref:src/ccview/layout.py` (format),
  `ref:src/ccview/keys.py`, `ref:tests/test_keys.py`.
  **Test:** layout load/save round trip including the owner's example above;
  threshold switch; zoom and back restores the tree; selection broadcast to panes;
  every clash-rule case; the error boundary isolates a throwing pane.
  **Done when:** with `FakeTransport`, the shell shows the strip and empty frames in
  the `default` layout; Chrome's task manager shows 0 % CPU once the fixture stops.
- [x] **3.3 Pane framework and the first pane** (M)
  **Do:** `definePane`, `PaneProps`, visibility propagation (leaf hidden, zoomed away,
  `document.visibilityState`), following and paused state, the "new" divider, the
  "paused" marker, filter box, expand, copy, history request, `VirtualList`. Build
  **commands** as the first pane, tile and full (Appendix D).
  **Look at:** `ref:src/ccview/ui/pane.py`, `ref:src/ccview/ui/commands.py`,
  `ref:docs/PANES.md`.
  **Test:** following pauses on scroll and resumes on `End`; the divider appears and
  goes; filter hides non-matching entries; an active test pane's loop stops when
  `visible` turns false; commands tile and full from the fixture.
  **Done when:** tests pass; `docs/PANES.md` has a twenty-line example pane.
- [x] **3.4 Panes, set one** (L)
  **Do:** in this order: **questions**, **messages**, **diffs**, **turns**, **todos**,
  **recap**, **errors**. Each: `manifest.ts`, `Tile.tsx`, `Full.tsx`, a test.
  **Look at:** Appendix D for the tile; the reference pane file for the full view.
  **Done when:** each pane's test renders tile and full from a fixture and checks the
  key facts; `make lint test` green after each pane (one commit per pane is allowed
  inside this step; name them `3.4 Pane: diffs`).
- [x] **3.5 Panes, set two** (L)
  **Do:** **files**, **cost** (instruments on canvas: context gauge with forecast,
  tokens per turn sparkline), **tests** (trend sparkline), **tasks**, **web**, **git**,
  **timeline**, **context**, **system**, **notes** (editor, autosave through
  `notes_set`, timestamped entries, bookmarks listed), **history**.
  **Done when:** as 3.4.
- [x] **3.6 Settings, sessions, export screens** (M)
  **Do:** section 3.6 screens; the keys editor inside settings.
  **Look at:** `ref:src/ccview/ui/keysmenu.py`, `ref:src/ccview/sessions.py`.
  **Test:** changing a key updates a hint; a refused clash shows its reason; the
  sessions table filters; export produces a download in the browser.
  **Done when:** tests pass; an archived fixture session replays at 10× on the board.
- **3.7 Parity check and first measurement**: open, see [steps.md](../plans/steps.md).

### Phase 4 — the desktop app

- [x] **4.1 Window, server, tray** (M)
  **Do:** section 10 items 1, 2, 3, 5.
  **Test:** a Rust unit test for the token and URL building; manual checks listed in
  the commit body.
  **Done when:** the app opens the board from its own server; closing the window keeps
  the tray; the tray icon changes within 1 s of Claude's state changing.
- [x] **4.2 Shell: notifications, open URL, save** (S)
  **Do:** `TauriShell`; the four notifications with their settings; clicking one brings
  the board to the front on that session (additions.md 2.2).
  **Test:** the payload builder never includes session content (unit test); manual run.
  **Done when:** all four notifications work on the owner's Mac.
- **4.3 Web panes**: open, see [steps.md](../plans/steps.md).

- **4.4 Release build and updater**: open, see [steps.md](../plans/steps.md).

- **4.5 All-day measurement**: open, see [steps.md](../plans/steps.md).

### Phase 5 — active panes

- **5.1 Games**: open, see [steps.md](../plans/steps.md).

- [x] **5.2 Plot pane** (S)
  **Do:** `panes/plot`: pick a series (tokens per turn, cost per turn, duration per
  turn, context size) from the `turns` and `cost` slices; uPlot; live.
  **Done when:** picking a series renders and updates on a new turn.

### Phase 6 — alerts

- [x] **6.1 User rules** (M)
  **Do:** `<app dir>/rules.toml`: extra risk rules (`name`, `level`, `pattern` regex
  on the raw command, or `command` + `flags`), read by the risk watcher at start and on
  change. Invalid files produce one errors-pane entry and a CLI warning, never a crash.
  **Test:** a user rule flags a command the built-in rules do not; a malformed file
  produces one error entry.
- [x] **6.2 Webhook** (S)
  **Do:** in `ccboard-serve` (not core): when `webhook_url` is set, POST
  `{"event":"approval|question|finished|finding","session":"<id>","turn":N,"state":"...","kind":"..."}`
  for the same four events as notifications. State only, never content.
  **Test:** a fake endpoint receives the JSON; a payload test proves no content field.

### Phase 7 — other devices and other systems

- **7.1 Browser on another device**: open, see [steps.md](../plans/steps.md).

- **7.2 Linux**: open, see [steps.md](../plans/steps.md).

- **7.3 Windows**: open, see [steps.md](../plans/steps.md).

### Phase 8 — user panes and the SDK

Users add their own panes without touching the app. A user pane is a folder; the app
loads it in a sandbox; the pane talks to the board through a small, documented API.
Example to build along the way: a pane that counts the letter `a` in Claude's answers.

- [x] **8.1 Pane package and sandbox** (L)
  **Do:** a user pane is a folder with `manifest.json` (same fields as `PaneManifest`
  in 9.2, plus `"entry": "index.html"`, `"version"`, `"permissions": {"query": bool,
  "network": [allowed origins]}`) and static files. `ccboard panes install <folder>`
  copies it to `<app dir>/panes/<id>/`; `ccboard panes list` and `remove <id>`. The
  server serves installed panes under `/panes/<id>/` with a strict
  `Content-Security-Policy` (no network unless the manifest lists origins and the user
  accepted them at install). The board renders a user pane in an `<iframe sandbox=
  "allow-scripts">` (no `allow-same-origin`), one for the tile and one for the full
  view, or one iframe told its `mode`. A bridge over `postMessage` delivers
  `PaneProps` (as data; functions become messages) and these calls from the pane:
  `select(sel)`, `copy(text)`, `requestHistory(turn)`, `query(sql, params)` (only when
  `permissions.query` is true; goes to `store::query_readonly` with the 1.11 limits),
  `settings.get(key)` / `settings.set(key, value)` (scoped to the pane's id, 64 KB
  total). Slices arrive as snapshots then deltas, the same as built-in panes. A user
  pane that throws or stops answering pings shows "failed · reload" in its frame.
  **Test:** a test pane receives its slices; a `fetch` to a non-allowed origin is
  blocked by CSP; `query` is refused without the permission; settings are scoped.
  **Done when:** an installed test pane shows live data in tile and full mode.
- **8.2 The SDK and the dev loop**: open, see [steps.md](../plans/steps.md).

- [x] **8.3 Example panes** (S)
  **Do:** `examples/panes/letter-count` (tile: the total; full: a per-turn bar chart;
  uses `onEvents` for `AssistantText` and, as a second variant, `query` with the SQL of
  1.11), `examples/panes/clock` (an active pane: shows the lifecycle), and the plot pane
  of 5.2 rebuilt as a user pane to prove the API is complete.
  **Done when:** all three install with `ccboard panes install` and work.

### Phase 9 — the owner's features (added 2026-11-30)

After using the built app the owner asked for these. They come after the review's section
B (`review.md`), in this order. Each step is one commit, or one commit per lettered part
named `9.2b Attention: background task finished`. Rule 13 applies to every part: the help
screen shows it before the box is ticked. Nothing here sends anything to Claude Code or
reads anything new (section 11 stays as it is, except where a step says so).

- [x] **9.1 Menu bar and help screen** (M)
  **Do (menu):** `app/src-tauri/src/menu.rs`: a `tauri::menu::Menu` set on the app with
  the submenus of section 3.6 ("The menu bar"). Edit and Window are `PredefinedMenuItem`s.
  Each other item has an id and acts the way the tray's Sessions item does: no Tauri IPC
  (section 4.1); the handler calls `tray::show(app, Some(action))`, which sets the window's
  `location.hash`. The board's hash handler (`Shell.tsx` `onHash`) grows from three screen
  names to one action grammar: `#screen/<help|settings|sessions|export>`, `#key/<id>` (the
  board key by its id: `zoom`, `pane_menu`, `follow`, `export`…), `#layout/<preset>`,
  `#theme/<system|dark|light>`, `#density/<comfortable|compact>`; unknown values are ignored;
  the hash is cleared after. `#sessions` keeps working (the tray sends it). Layouts in the
  menu are the presets; the saved layouts stay in the pane menu (the menu is built once at
  start and the names live in the database). "Open data folder" and "Open debug log" use
  `tauri-plugin-opener`'s `open_path` on `<app dir>` and `<app dir>/debug.log` (when the
  file is missing: a notification "no debug log yet · start ccboard with CCBOARD_DEBUG=1").
  "About" is the predefined About item with the version. On Windows and Linux Tauri draws
  the same menu inside the window; nothing is macOS-only.
  **Do (help):** a `help` screen (`ui.screen` gains `"help"`; key `help`, default `?`,
  board scope; the Help menu; Escape closes). Content: Markdown files in `docs/help/`,
  bundled at build time with Vite (`import.meta.glob("../../docs/help/*.md", { query:
  "?raw", eager: true })`), ordered by their numeric prefix, rendered with the
  `react-markdown` the messages pane uses (no raw HTML), links inside help scroll to the
  section, external links go through `lib/links.ts`. Left: a table of contents (the `#`
  and `##` headings); top: a filter box that hides sections without the text. `{key:<id>}`
  in the text becomes `<kbd>` with `hint(id, keys)`; `{keys-table}` becomes the table of
  every key from `DEFAULT_KEYS` with its current binding and scope (so the keys page is
  never written by hand). Write these pages, for strangers (rule 11), from sections 3, 9
  and Appendix D of this plan and from the existing docs: `10-start.md` (first run, the
  strip, panes, tile and full view, zoom, selection, following, the pane menu, layouts),
  `20-panes.md` (one `##` per pane, in the registry's order: what it shows, its keys),
  `30-keys.md` (`{keys-table}` and how to change a key), `40-screens.md` (settings,
  sessions and replay, export, search), `50-notifications.md` (the four kinds, the
  settings, the webhook, "never the content"), `60-user-panes.md` (the tutorial's short
  form and a pointer to `docs/USER_PANES.md`'s API reference), `70-command-line.md` (every
  `ccboard` command in one line each), `80-privacy.md` (`docs/SECURITY.md`'s "what it
  reads, writes, never does", shortened), `90-troubleshooting.md` (no session found, the
  drift entry, the debug log, "refused: open the address the server printed", the port in
  `ccboard audit`). `docs/PANES.md` keeps the developer's view; help is the user's.
  **Files:** `app/src-tauri/src/menu.rs`, `tray.rs` (`show` with an action), `lib.rs`;
  `app/src/shell/Help.tsx`, `Help.test.tsx`, `Screens.tsx` (the screen), `Shell.tsx` (the
  hash grammar), `lib/keys.ts` (the `help` key); `docs/help/*.md`; `scripts/check-links.mjs`
  already walks `docs/`.
  **Look at:** `ref:README.md` for the tone of the "Keys" and "Single views" tables (do
  not copy its names; rule 11).
  **Test:** `Help.test.tsx`: the screen opens on `?` and from `#screen/help`; every pane id
  in the registry is a `##` heading in `20-panes.md`; every key id in `DEFAULT_KEYS`
  appears in the rendered keys table; a `{key:zoom}` renders the current binding and
  changes when the key is changed; the filter hides a section. A Rust unit test in
  `menu.rs` lists every menu item id and asserts each maps to a hash the board grammar
  accepts (a shared list of actions, checked by both sides: put the grammar's names in one
  Rust test and one TypeScript test over the same literal list). `make lint` runs the link
  checker over `docs/help/`.
  **Done when:** every menu item does something visible on the owner's Mac; `?` and Help →
  ccboard Help open the screen; every pane and every key is documented; "Open debug log"
  opens the file written by review.md B.1.

- [x] **9.2 Attention** (M; one commit per part)
  **9.2a Idle reminder.** Setting `notify.idle_minutes` (0 = off). In
  `protocol/notify.rs`, `Notifier::idle(state, since, now, minutes)`: when the state has
  been `your_turn`, `needs_approval` or `needs_input` for at least `minutes` and nothing
  was sent for this `since` yet, one notice `Kind::Idle` ("Claude is waiting for you",
  body "<state word> for N min"), once per `since`. The hub calls it from `send_status`'s
  5 s heartbeat. The app's Shell already skips notices while the window is in front, so a
  user looking at the board never sees it. Webhook `event: "idle"`. Test in `notify.rs`:
  nothing before the limit, once after, not again for the same `since`, again for a new
  one; `working` never.
  **9.2b Background task finished.** `Kind::Task`, setting `notify.task` (on): on a
  `BackgroundEvent` whose status is finished or failed, once per task id; title "Background
  task finished" or "Background task failed", body "tasks pane". Webhook `event: "task"`.
  Test: `tasks.jsonl` through the notifier gives one notice per finished task and none for
  progress events; the body has no command text.
  **9.2c Tray quick glance.** The `Shell` trait's `set_tray_state(state)` becomes
  `set_tray(&TrayInfo)` with `state`, `since`, `project` (the folder's name), `turn`,
  `waiting: Option<Waiting>` where `Waiting` is `Approval` or `Question { options: usize }`.
  No command, no question text (same rule as notifications). The tray menu gets two
  disabled lines at the top, kept as `MenuItem`s and changed with `set_text`: "WORKING ·
  1m20s · claude_visual · turn 14" and "Question open · 3 options" or "Approval needed"
  (empty line when nothing waits); the tooltip says the same. The hub calls it on every
  status frame (so the elapsed time moves every 5 s at most; that is enough for a glance).
  `NoopShell` and the test shells follow. Test: the hub test shell records the `TrayInfo`s;
  a question in `questions.jsonl` gives `Waiting::Question { options: 3 }`; the strings
  built by `tray.rs` from a `TrayInfo` are unit-tested and contain no field other than
  those listed.
  **9.2d Do-not-disturb.** Settings `notify.quiet_from` and `notify.quiet_to` (local
  `HH:MM`, empty = off; a window may cross midnight). The hub holds notices whose kind is
  not `Finding` during the window (findings are about safety and always go through) in a
  per-session list, and at the window's end sends one notice "While you were away: 2 turns
  finished, 1 question" (counts per kind, no content). Local time comes from `chrono`
  (section 4; Decisions log, 2026-11-30). A `--now` seam: the quiet check takes the local time as a
  parameter so tests pass an explicit one. Test: a notice at 23:30 with quiet 23:00–07:00
  is held, a finding is not, the summary at 07:00 counts them; a window inside one day;
  no window when the settings are empty.
  **9.2e Loop detector.** A new watcher `watch/loops.rs` (pure, like the others) and a
  new `FindingKind::Loop` (Appendix A; level `Caution`; errors-slice kind `loop`; the
  errors and commands panes colour it with `--find-caution`). Rules, per turn: the same
  Bash command (whitespace squeezed) failed three times in a row → "the same command
  failed 3 times"; the same file edited five times with no command run between the edits →
  "<file name> edited 5 times without running anything"; the same test command run four
  times in one turn without one passing run → "the tests ran 4 times and never passed". One
  finding per rule per turn (not per repetition). It never notifies (like claims). Fixture
  `tests/fixtures/loops.jsonl` (made up, following `docs/LOG_FORMAT.md`) with one case of
  each and one near miss (two failures, then success). Tests port the shape of
  `ref:tests/test_claims.py`. **Files:** `crates/core/src/watch/loops.rs`, `watch/mod.rs`,
  `model.rs`, `state/errors.rs`, the board's colour map for findings.
  **Done when (9.2):** the owner sees the idle reminder once with the window hidden, the
  tray's first line while Claude works, and a loop finding on a session where Claude
  retried a failing command; help's `50-notifications.md` and `20-panes.md` (errors) say so.

- [x] **9.3 Looking back** (L; one commit per part)
  **9.3a Search screen.** Key `search` (`S`), the File menu, screen `"search"`. The
  `search` frame gains `kind?: string` (`prompts`, `commands`, `files`, `answers`,
  `notes`; absent = all) and accepts an empty `query` with a kind, which lists the newest
  entries of that kind (`store::search::search` gains the same; FTS is not used for an empty
  query, a plain `ORDER BY time DESC LIMIT n` is). The screen: a text box (focused on
  open), a kind selector, the results table (date, project folder name, short session id,
  turn, kind, the line) with the query's words highlighted, 50 at a time and "more". Enter
  or a click on a hit: `replay {session, speed: 0}` then, when the `session` frame of that
  replay has arrived (watch `s.replaying` and `s.session.id`), `select {turn}` so every
  pane lands on the turn (additions.md 1.3); the replay bar's "back to live" returns. `y`
  on a hit copies its line. **The prompt library** is this screen with kind `prompts` and
  no query; the Help page says so. Test: `Screens.test.tsx`: a `search` reply renders rows;
  Enter on a row sends `replay` then `select` with that turn once the session frame
  arrives; the empty-query listing sends `kind` without `query`. Core: an empty query with
  a kind returns the newest rows.
  **9.3b Approvals pane.** A list pane `approvals` (no tile): the commands approved by
  hand in the last 30 days, most often first, with the allow rule to paste for each
  (`store::settings::suggest`, which `ccboard approvals` already uses); `y` copies the
  rule, `Y` copies the whole `"permissions": {"allow": [...]}` block. New frames `approvals
  {sub, days?}` → `approvals {sub, rows: [{rule, example, count, last}]}` (Appendix B,
  PROTOCOL.md); asked when the pane mounts, when the session changes and when the
  `questions` slice changes (a prompt was answered), at most once every 5 s. The pane says
  "Only sessions ccboard was watching are counted" at the bottom. Test: the pane renders
  rows from a frame and `y` copies the rule; a hub test answers the frame from the fixture
  archive.
  **9.3c The day view.** New frame `days {since?: number}` (days back, default 366) →
  `days {rows: [{day: "YYYY-MM-DD", sessions, turns, cost_usd, working_s, waiting_s,
  tests_passed, tests_failed}]}`, grouped by the **local** day: `store::search::days(conn,
  since, now, offset)` where `offset` is a `chrono::FixedOffset` the hub takes from
  `chrono::Local` (section 4; tests pass UTC or a fixed offset; nothing in a test reads the
  machine's zone). `working_s` and `waiting_s` come from the turn timings already indexed (the stats
  query has them). The sessions screen gets the heatmap above its table: 53 columns of 7
  squares (Monday at the top, the current week last), drawn as plain `div`s, no library;
  colour: five steps of `--accent` by opacity on `--panel-2`, the same in both themes;
  empty days `--panel-2`; a series picker (working time, cost, turns, test pass rate);
  hover: a title "Tue 12 Nov · 3 sessions · 2h10m working · $4.21"; a click filters the
  table below to that day (the `sessions` frame gains `day?: "YYYY-MM-DD"`, local day with
  the same offset) and the square gets a ring; a second click clears. Test: a `days` frame
  with three rows renders 7 × 53 squares, the right three coloured, the hover text; a click
  sends `sessions` with the day. Core: `days()` with a fixture archive and two offsets
  gives different days for a session at 23:30 UTC.
  **9.3d Export one turn.** The `export` frame and `GET /api/export` gain `turn?: number`;
  `export::Options` gains `turn: Option<u32>`; every format keeps only that turn (the
  prompt, the commands, the diffs, the answer; the review format keeps the files that turn
  changed); the file name is `<short id>-turn-<n>.<ext>`. The export screen shows "only turn
  N" (a checkbox, on by default when a turn is selected). Tests: `tests/export.rs` on
  `mixed.jsonl` with `turn: 2` has turn 2's prompt and none of turn 1's; `Screens.test.tsx`
  sends `turn` when ticked.
  **Done when (9.3):** on the owner's archive, a search hit opens the replay on its turn;
  the approvals pane lists a rule the owner recognises; the heatmap shows the owner's
  days in local time (a late-evening session lands on the right day); a one-turn export
  opens in a Markdown viewer. Help pages 40 (search, day view, export) and 20 (approvals).

- [x] **9.4 Seeing the work** (M; one commit per part)
  **9.4a Agents pane.** A list pane `agents` (no tile) over the `calls` slice: every
  `Agent` and `Task` call (the subagent's description is the call's summary already), with
  its state (running, done, failed), duration, and under it, collapsed, the first and last
  lines of its result; a click selects `{turn, seq, call}`. `docs/LOG_FORMAT.md` says
  subagent lines (`isSidechain: true`, `agent_id`) have not been seen in real logs, so the
  pane shows what the parent log has and nothing per-agent (no cost, no calls); when
  sidechain events do arrive (`sidechain: true`), the pane groups them under the agent
  call by `agent_id` and says how many. Counters: running · done. Test: a made-up fixture
  `agents.jsonl` with two Agent calls, one unfinished; the pane shows both and the
  counters.
  **9.4b Open in editor.** Setting `editor_url` (empty = off) with a picker in the
  settings screen: VS Code `vscode://file/{path}:{line}`, Cursor `cursor://file/{path}:
  {line}`, Zed `zed://file/{path}:{line}`, JetBrains `jetbrains://idea/navigate/
  reference?project={project}&path={path}:{line}`, or a custom template. Key
  `open_editor` (`Ctrl+o`, entries scope) in the files pane (the file; line 1), the diffs
  pane (the change's file at its first changed line) and the commands pane when the
  selected entry is a file edit. The URL goes through `openUrl` (`lib/links.ts`): in the
  desktop app the `shell open_url` action must accept these schemes, so `requests.rs`
  allows `http`, `https`, `vscode`, `vscode-insiders`, `cursor`, `zed` and `jetbrains`
  (an allow-list; nothing else, ever; a test tries `file:` and `javascript:`). In a browser
  tab `window.open(url)` and the browser asks once. Help says what each editor needs
  installed (the VS Code `code` command handler is there by default; JetBrains needs
  Toolbox). Test: the URL builder with each template and a path with spaces (percent-
  encoded); the hub refuses other schemes.
  **9.4c Side-by-side diffs.** Key `diff_side` (`v`, pane scope, `panes: ["diffs"]`;
  allowed next to the files pane's `v` because pane keys clash per pane, Decisions log
  3.2). A pure `sideBySide(hunks)` in `panes/diffs/side.ts` turns a unified hunk into rows
  `{left?: {no, text}, right?: {no, text}, kind}` pairing deletions with insertions in
  order; the view draws two columns with line numbers, colours from Appendix C; the
  choice is kept in the leaf's `args` (saved with the layout) and shown in the title row's
  counters ("side by side"). Test: `side.test.ts` on three hunks (pure insert, pure delete,
  a change block with unequal sides); the pane test toggles with the key.
  **9.4d Copy board as text.** Key `copy_board` (`Ctrl+y`, board scope) and View menu item.
  `lib/summary.ts` builds, from the slices only: the state line (state, elapsed, project,
  turn), the open question's title and option count or the approval prompt's tool name,
  the last five commands with status and duration, the files changed (count, then up to
  ten paths), tests (last run's counts), cost (total and context share), findings (count by
  kind). Plain text, 40 lines at most, for pasting in a chat. The notice says "copied board
  (N lines)". Test: from the `mixed.json` frames fixture, the text has the expected lines
  and none from an empty slice.
  **Done when (9.4):** the agents pane shows an Agent call from the owner's session;
  `Ctrl+o` opens VS Code at the line on the owner's Mac; side-by-side renders a real diff;
  the copied text pastes well into a chat. Help pages 20 (agents, diffs) and 10 (copy).

- [x] **9.5 Health** (S; one commit per part)
  **9.5a Drift report.** `adapter::Skipped` keeps, per kind, up to three example
  **shapes**: the line's keys and JSON types, never values (`{"type": string, "message":
  object{"role": string, "content": array[object{"type": string}]}}`, two levels deep,
  arrays by their first element), built by `Skipped::note(kind, &Value)`. The `skipped`
  frame gains `shapes: {kind: [shape]}`; the errors pane's drift entry expands to show
  them with a "copy for docs/LOG_FORMAT.md" button that produces the Markdown block the
  risk table in section 16 asks for; the real-logs test prints the shapes too (keys and
  types only; the test asserts no value longer than a type name appears). Tests:
  `drift.jsonl` gives shapes without any of its values; the frame round-trips.
  **9.5b Settings and layouts as a file.** `ccboard config export <file>` writes `{"ccboard":
  1, "settings": {...}, "layouts": {name: tree}}` (every setting except `pane:*` and the
  games' best scores, every saved layout, with `last`); `ccboard config import <file>`
  merges (settings replaced key by key, layouts by name) after showing what will change
  and asking (`--yes` skips). The settings screen gets "Export…" (through the save path the
  export screen uses: a download in a tab, the dialog in the app; the board builds the JSON
  from `settings` and `layout_get` for each name) and "Import…" (an `<input type="file">`;
  the chosen file is read in the page and sent as `settings_put` and `layout_put` frames;
  a notice says what changed). Only the user's picked file is read, so section 11 does not
  change. Tests: `cli.rs` round-trips export → import into a fresh app dir; `Screens.test.tsx`
  imports a file and sends the frames.
  **Done when (9.5):** on a log with an unknown line the drift entry shows a shape the
  owner can paste into `docs/LOG_FORMAT.md`; a config export from the Mac imports on a
  fresh `CCBOARD_DIR`. Help pages 90 (drift) and 40 (settings).

- [x] **9.6 The hook from the app** (M; one commit per lettered part; added 2026-12-01)
  Someone who downloads the `.app` has no `ccboard` command and so no hook. The app works
  without one (it finds the newest log by itself and reads Claude Code's live status), so
  this is **useful, never necessary**: the app offers the hook in one menu item and never
  nags. What the hook adds: a new session shows at once instead of within a second, and
  the previous session's open to-dos are carried into a new one (`/clear` starts a new
  log, verified in `docs/LOG_FORMAT.md` 8; a SessionStart hook's output is the only way
  Claude Code takes text into a fresh session, and the only thing ccboard ever hands to
  Claude). Hooks are a documented Claude Code feature made for this; the registration is
  written to the user's own `~/.claude/settings.json`, shown first and asked, exactly as
  `ccboard init` does today. Nothing here reads anything new (section 11 unchanged: the
  app already reads that file through `init`'s logic; now it reads it to know whether the
  hook is installed).
  **9.6a The hook logic moves to the core.** `crates/cli/src/hook.rs` `settings_snippet`
  and `crates/cli/src/init.rs` `merge` become `ccboard_core::hook_setup` (a new module,
  pure functions on `serde_json::Value`, no file I/O): `snippet(command, carry_over)`,
  `merge(settings, &snippet) -> (Value, changed)`, `registered(settings) -> Option<Hook
  { command: String, carry_over: bool }>` (the entry whose command ends in ` hook` or
  ` hook --carry-over`, the path unquoted), `remove(settings) -> (Value, changed)` (every
  entry of ours, the user's other hooks untouched, empty lists and the `hooks` object
  deleted when nothing is left). `init.rs` and `hook.rs` call the core; their behaviour
  and `cli.rs`'s init tests do not change. **Test:** `crates/core/tests/hook_setup.rs`:
  merge adds the three events and keeps the user's own hooks and other settings; a second
  merge changes nothing; `registered` reads back the path (quoted when it has a space)
  and the carry-over flag; `remove` leaves the user's hooks and deletes ours, and is a
  no-op when none is there; a settings file that is not an object becomes one.
  **9.6b The command rides inside the `.app`.** `app/src-tauri/tauri.conf.json`
  `bundle.externalBin: ["binaries/ccboard"]`; the Makefile's `build` first runs
  `cargo build --release -p ccboard` and copies `target/release/ccboard` to
  `app/src-tauri/binaries/ccboard-$(rustc -vV | sed -n 's/host: //p')` (Tauri wants the
  target triple in the file name and drops it when bundling; `binaries/` is git-ignored).
  Check after `make build` that `Contents/MacOS/ccboard` exists and runs (`ccboard
  --version`); if Tauri keeps the triple in the name, adapt the path the app uses (9.6c)
  rather than the build. **Test:** a Rust unit test in `app/src-tauri/src/menu.rs` that
  `hook_command()` is `<the app's own executable folder>/ccboard hook`, quoted when the
  path has a space; `make lint` unchanged.
  **9.6c The menu item.** In the Help menu, under "Open debug log": one item whose label
  follows the state the app read at start and after each change: "Install hook…" when
  none of ours is registered, "Update hook…" when ours is registered under another path
  (an older build, a moved app), "Remove hook…" when ours is registered under this app's
  path. Install and Update: `tauri-plugin-dialog`'s `ask` (the app has the plugin): title
  "Install ccboard's hook?", message "Claude Code will run <path> hook when a session
  starts, when it notifies and when it stops. It tells ccboard which session is live.
  Nothing is sent to Claude." Yes → a second `ask`: "Also carry open to-dos into a new
  session? That text is the one thing ccboard hands to Claude." Then read
  `~/.claude/settings.json` (or `$CLAUDE_CONFIG_DIR`, as `paths::claude_dir()` says),
  `merge`, write it atomically (`store::archive::write_atomic`, as `init` does), and show
  a notification "ccboard's hook is installed" (or "…updated"). Remove: one `ask`
  ("Remove ccboard's hook from Claude Code's settings?"), then `remove` and write. The
  dialogs run on the main thread like the tray's handlers; the file work in a thread, as
  `save_file` does. On the app's start, read the file once: if ours is registered and its
  command's path does not exist (the app moved), one notification "ccboard's hook points
  to a moved app · Help → Update hook…", once per start, never again. No other prompt,
  ever: a user who never opens the menu never hears of the hook. **Files:** `menu.rs`,
  `shell.rs` or a new `hook_menu.rs`, `lib.rs` (the start-up check). **Test:** the label
  for each state is a pure function, unit-tested with the three cases; the start-up check
  is a pure function `moved(registered: &Hook) -> bool`, tested with a temp file that
  exists and a path that does not; `menu.rs`'s existing test lists the new item among the
  app-side ones (no hash). **Help (rule 13):** `10-start.md` gains "The hook (optional)":
  what it adds, that the app works without it, Help → Install hook…, and `ccboard init`
  for the command-line install; `80-privacy.md`'s "It writes" names the settings file
  "when you say yes to Install hook… or run `ccboard init`"; `docs/SECURITY.md`'s
  settings.json row says the same. `70-command-line.md` unchanged.
  **Done when (9.6):** on the owner's Mac, from the built app in `/Applications`: Help →
  Install hook… asks twice, `~/.claude/settings.json` then names
  `/Applications/ccboard.app/Contents/MacOS/ccboard hook` for the three events, a new
  `claude` session appears on the board at once, and after `/clear` the open to-dos
  arrive in the new session; Help → Remove hook… takes the three entries out and leaves
  the owner's other hooks; a copy of the app that never touches the menu shows no prompt
  and works as before.

- [x] **9.7 A lighter first page** (S; one commit per lettered part; added 2026-12-01)
  Opening a board on a big session costs the server a spike: measured 2026-11-30
  (docs/MEASURE.md, review B.14) at 701 MB peak RSS for a made-up 228 MB session, because
  the first subscription ships the follower's whole event ring (`HISTORY_MAX`, 20,000
  events, each with its full output) as `snapshot` chunks, and the board then holds all
  of it as objects. On an 8 GB Mac next to Claude Code, Chrome and a video that spike is
  what makes macOS swap, and everything stalls. The count caps nothing when outputs are
  long; a byte budget does. Nothing is lost: the derived state (slices) is computed from
  the whole log and sent whole, and an older turn comes back through `history`, which
  since review B.7 reads it from the log's offset in under a millisecond.
  **9.7a The ring is bounded by bytes too.** `follow/follower.rs`: next to `HISTORY_MAX`,
  `HISTORY_MAX_BYTES: usize = 24 << 20` (24 MB of events, measured as
  `serde_json::to_string(e).len()` once when the event is remembered and kept in a parallel
  `VecDeque<usize>`, so nothing is serialised twice). `remember` drops from the front
  while either limit is passed; `dropped` counts (the slices' "N older entries not shown"
  already read it). `reread_turn` and `turn_start` are untouched: they read the log, not
  the ring. **Test:** `tests/follower.rs`: 3,000 events of 20 KB outputs keep at most
  24 MB (count them through `history()`), the newest ones; `events_of_turn` for a dropped
  turn is `None` and `reread_turn` still returns it; the small fixtures keep every event.
  **9.7b The first page is the newest 2,000 events.** `hub.rs` `greeting`: `HistorySpec`
  `all` sends the newest `FIRST_PAGE` events (`pub const FIRST_PAGE: usize = 2_000`), not
  the whole ring; `Count(n)` stays as it is; `tail` too. The `snapshot` frame says what was
  left out: a new field `before: u64` on the **last** chunk (events older than the page
  that the server still holds or can read: the ring's older events plus `dropped`), 0 when
  nothing was. `docs/PROTOCOL.md` and Appendix B say so. Board: `apply.ts` keeps `before`
  in the store as `olderEvents`; the "older entries not shown" line that the messages and
  commands panes already show when the ring dropped events shows for `olderEvents > 0`
  too, with the same wording (the plan's `[` and `]` bring any turn back; history on
  demand does the rest). **Test:** `tests/hub.rs`: a log of `FIRST_PAGE + 300` events:
  the snapshot chunks hold exactly `FIRST_PAGE` events, the newest, and the last chunk's
  `before` is 300; `history` for turn 1 still answers; a log of 50 events has `before: 0`.
  `apply.test.ts`: `before` lands in `olderEvents`; `messages.test.tsx`: the line shows.
  **9.7c The budget row and the number.** Section 15's table gains "First subscription to
  a 200 MB session (server): under 150 MB peak RSS, first `snapshot` under 2 s" (250 MB
  since 2026-12-03, Decisions log); the
  replay-speed test (`tests/replay_speed.rs`, run by `make bench`) gains
  `a_first_subscription_to_a_220_mb_log_stays_small`: a hub on the generated log, one
  subscriber draining the queue, the process's RSS sampled before and at the end
  (`sysinfo`, already a dependency; the test asserts the growth, not an absolute, under
  the budget). Write the measured numbers into docs/MEASURE.md as the review's B.14 row did.
  **Help (rule 13):** `20-panes.md` (messages, commands): one sentence that a long session
  opens on its newest part and `[` `]` or a click in turns bring older ones. **Done when
  (9.7):** `make bench` passes with the new test; on the owner's Mac, opening the board on
  the longest session in the archive (Sessions → replay at 0) shows no stall, and
  Activity Monitor's peak for `ccboard-app` while it opens stays under 250 MB above idle.

- [x] **9.8 Panes that fit their size** (M; one commit per lettered part; added 2026-12-01)
  A state pane has two sizes today, the tile and the full view, with one threshold between
  them, and the full view draws the same thing at 400 px and at 1600 px: zoomed, the
  system pane's gauges and sparklines stay 360 px wide and 28 px high, and the cost tile is
  too tall for a small pane. The owner, 2026-12-01: show what fits, by priority, and let
  what is shown grow with the pane. Nothing new is read or sent; this is the board only.
  **9.8a The pane knows its size.** `PaneProps` gains `size: { w: number; h: number }`
  (the leaf's measured size, which `Board.tsx` already has; tests get it from `sizes`).
  `panes/types.ts` documents it; `docs/PANES.md` and `USER_PANES.md` name it (a user pane
  gets it in its `props` message too: add it to the SDK's `PaneProps` and the init/props
  frames, `sdk/pane-sdk`, with its tests). A helper `lib/fit.ts`: `fit(size, blocks)`
  takes blocks `{ key, h: number | ((w) => number), min?: number }` in priority order and
  returns the keys that fit in `size.h` from the top, always at least the first; a block's
  `h` is its height in px at width `w`. **Test:** `fit.test.ts`: three blocks, a height for
  one, two and all; the first always.
  **9.8b Gauges and sparklines fill the pane.** `shell.css`: `.gauge` and `.sparkline`
  lose `max-width: 360px`; a sparkline's height comes from the pane: the system pane sets
  `style={{ height }}` with `height = clamp(size.h / 8, 28, 160)`; per-core gauges go
  into a grid of as many columns as fit 120 px each. The plot pane already fills; check
  the games and the page pane are untouched. **Test:** `system.test.tsx` at `FULL` and at
  `{ w: 1600, h: 1000 }`: the sparkline's inline height differs and grows.
  **9.8c Priorities per state pane.** Each state pane's `Full` (and `Tile`) uses `fit`
  with its blocks in this order, so a small pane shows the top of the list and a big one
  everything:
  - **cost:** total; context bar; per-model table; per-turn tokens sparkline; API vs wall
    time; lines added and removed. The tile is the same function at a small size: under
    the tile threshold it shows the total and, when 60 px more are there, the context bar.
  - **system:** CPU and memory gauges; Claude's row; swap and load; per core; the three
    sparklines (CPU, memory, Claude).
  - **git:** branch and counts; the uncommitted files; the commits of this session.
  - **context:** model and mode; MCP servers; skills used; memory files; agents and
    environment.
  - **questions:** the open question and its options; the permission prompt's detail; past
    answers.
  - **notes:** the editor fills whatever is there (no blocks); the bookmark list below it
    only when 120 px remain.
  A block that does not fit is left out, never squeezed; when any block is left out the
  title row's counters end with "…" (a `<span className="more">…</span>` with the title
  "a bigger pane shows more"). **Test:** `cost.test.tsx` and `system.test.tsx` at four
  sizes ({ w: 200, h: 90 }, `TILE`, `FULL`, { w: 1600, h: 1000 }): the blocks present at
  each (by `data-block` attributes), the "…" when one is missing, none at the largest.
  **Help (rule 13):** `10-start.md` "Panes, tiles and full views": a pane shows what fits
  and more as it grows; "…" in the title row means a bigger pane shows more. **Done when
  (9.8):** on the owner's Mac the cost pane at its smallest shows the total alone and
  zoomed shows everything; the system pane zoomed fills the board with its sparklines; no
  pane spills or scrolls its own frame at any size on the iPad screen.

- [x] **9.9 Find in a pane** (S; one commit per lettered part; added 2026-12-02)
  `/` hides the entries without the text, and that is all it does: a command whose output
  is 300 lines stays because the word is somewhere in it, with no mark where, and the only
  way from one hit to the next is to scroll and read. The owner, 2026-12-02: mark the
  matches and step through them, as an editor's find does (VS Code: a counter, ↑ ↓,
  Enter for the next, Shift+Enter for the previous). Nothing new is read or sent; this is
  the board only. Build it before 9.6.
  **9.9a The matches are marked.** `lib/find.ts`: `occurrences(text, needle): number[]`
  (the start offsets of the matches, each after the end of the one before, as the marks
  are drawn, case-insensitive, no regex: a lowercase `indexOf` loop; an empty needle gives
  none) and a component `<Marked text needle current? />`
  that renders the text with each match in `<mark className="match">` and the
  `current`-th one (0-based, optional) also with `className="match current"`. Every pane
  that filters today (commands, diffs, messages, errors, turns, tasks, todos, files,
  recap, web, and tests since review PAN-15) wraps the fields it draws of what its filter tests in `<Marked>`: the
  command line and its output, the diff's short path and lines, the prompt and the
  answer, the error's title and detail, the turn's preview, the task's name, command and
  output, the to-do's line, the tree's names, the recap's preview and files, the page's
  title and address. Only rendered rows are marked
  (`VirtualList` renders the rows on screen), so the cost is bounded whatever the session
  holds. A collapsed entry (a long output, a long prompt) whose preview lines hold no
  match shows, in place of its last preview line, the first line with a match, prefixed
  "…", and its header ends with the entry's match count ("· 3 matches"); `Enter` expands
  as before. `shell.css`: `.match` is a yellow-tinted background with the text colour
  kept, `.match.current` an orange one with a 1 px outline, both readable in dark and
  light (the theme variables `--match`, `--match-current`; `lib/theme.ts` lists them
  with the others). **Test:** `find.test.ts` (`occurrences`: none for an empty needle,
  "aaaa" / "aa" gives offsets 0 and 2, as many as the marks drawn, case-insensitive);
  `commands.test.tsx` (a filter marks the word in a command and in its output; a
  collapsed output whose preview has no match shows the matching line and "· N matches").
  **9.9b Next and previous.** The leaf's filter box (`layout/Board.tsx`) gains, to its
  right, a counter "3 of 12" (or "no matches", or nothing while the pane reports no
  count) and two buttons ↑ ↓ (titles "previous match (Shift+Enter)", "next match
  (Enter)"). `Enter` in the box steps to the next match, `Shift+Enter` to the previous,
  `Escape` clears the filter and closes the box as today; the box stays open while the
  filter is active, as today. Two pane keys, `find_next` (`Ctrl+g`) and `find_prev`
  (`Ctrl+Shift+g`), do the same with the focus in the pane (`lib/keys.ts`, scope `pane`,
  panes commands, diffs, messages, errors, turns; the keys table in the help lists them
  by itself). The box's buttons and keys go through `paneAction(action, path)`, so the
  pane receives `find_next` / `find_prev` on its leaf like every pane key. `PaneProps`
  gains `setFound(found: { index: number; total: number } | null): void` (`panes/types.ts`;
  documented in `docs/PANES.md`; a user pane may call it too through the SDK, with the
  `found` message added to `sdk/pane-sdk` and `USER_PANES.md`); the leaf keeps the value
  in state and shows it in the box; a pane that never calls it shows no counter. A hook
  `useFind(shown, textOf, needle, props)` in `lib/find.ts`: it counts the occurrences
  over `shown` (the same list the filter left, and in each entry the text it draws with
  `<Marked>` once open, the pane's `drawnText`, so the counter agrees with what is
  visible; the filter may test more, a hidden output line, and that is not counted:
  review PAN-5, PAN-6), keeps the current one as `{ key, n }` (the item's key and the
  occurrence number inside it, so a live list that grows keeps the place; a key that
  disappears moves to the first match), listens to `find_next` / `find_prev` through
  `usePaneKey`, calls `props.setFound` whenever the count or the position changes and
  `null` on unmount or when the filter is cleared, and returns `{ reveal, currentOf(key) }`:
  `reveal` is the index of the current item for `VirtualList` (`revealAlign="auto"`, like
  an arrow step), and `currentOf(key)` the occurrence number a row passes to `<Marked>`
  as `current` (one running count through the row's fields, in the order the pane's
  `searchText` joins them). A step to a match inside a collapsed part of an entry
  expands that entry (the pane's `open` map) before the reveal; after the row renders,
  the `.match.current` element is scrolled into view inside the list
  (`scrollIntoView({ block: "nearest" })`), so a hit deep in a tall output is on screen.
  The found entry becomes the pane's current entry: `g`, `Enter` and `y` act on it, as
  after an arrow step (`lib/jump` `currentOf` order: landed, clicked, newest, unchanged),
  and nothing is selected in the other panes until `g`. The panes with a `VirtualList`
  of entries get the stepping: commands, diffs, messages, errors, turns. The others (tasks,
  todos, files, recap, web) call `setFound({ index: 0, total })` for the count only, and
  their `Enter` / `Shift+Enter` do nothing (the buttons are hidden when `total` is the
  whole report). **Test:** `find.test.ts` (`useFind` with a stand-in list: next wraps to
  the first, prev from the first wraps to the last, an item removed moves to the first
  match, a needle change resets to the first, the count reported each time);
  `commands.test.tsx` (`/` then Enter twice: the box says "2 of N", the list's reveal is
  the second match's row, the row's second occurrence is `.current`; a match inside a
  collapsed output opens it; Shift+Enter goes back; Escape clears the marks and the
  counter); `App.test.tsx` (`Ctrl+g` in a focused commands pane with a filter steps, the
  same key without a filter does nothing).
  **Help (rule 13):** `10-start.md`, a new section "Find in a pane" after "Following":
  `{key:filter}` hides what does not match and marks every match; Enter and Shift+Enter
  in the box (or `{key:find_next}` / `{key:find_prev}`) step through them, a collapsed
  entry opens on its match, Escape clears. `20-panes.md`: one line under the list panes.
  `docs/PARITY.md` `/` row: "marks the matches; Enter / Shift+Enter, `find_next` /
  `find_prev` step; the reference only hides". **Decisions-log line:** `Ctrl+g` for
  `find_next`, because `n` is taken (notes) and F3 needs `fn` on a Mac keyboard; the
  stepping is per pane, not across the board, because a filter is per pane. **Done when
  (9.9):** on the owner's Mac, zoomed messages with `/` and a word Claude used often:
  every occurrence is marked, the box says "1 of N", Enter moves the list to each in turn
  and wraps, a hit inside a collapsed answer expands it and is on screen, Shift+Enter goes
  back, `Ctrl+g` does the same from the pane, Escape leaves no mark and no counter; the
  same in commands with a word deep in a long output; typing in the box on a session with
  thousands of entries shows no visible lag.

- **9.10 Budget alerts**: open, see [steps.md](../plans/steps.md).

- **9.11 Compaction warning**: open, see [steps.md](../plans/steps.md).

- **9.12 Turn-cost outliers**: open, see [steps.md](../plans/steps.md).

- **9.13 Tester kit**: open, see [steps.md](../plans/steps.md).
