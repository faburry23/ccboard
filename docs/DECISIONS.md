# Decisions log

> **Live, append-only.** PLAN.md section 18 until 2026-12-07. One line per decision the spec
> did not make: date, step, decision, why. Add at the end; never rewrite an old line (a later
> line overrides it). "Decisions 1.5" in code and docs means the line(s) for step 1.5.


One line per decision the plan did not make: date, step, decision, why.

- 2026-11-26 · plan · Rust + Tauri + React chosen. One board for the window, a browser
  tab and other devices; the core compiles into the shell; 10–15 MB installed. Not to
  be reopened.
- 2026-11-26 · plan · One transport only (WebSocket to a local server), also inside the
  desktop app. The board is the same page everywhere and can be debugged in Chrome.
- 2026-11-26 · plan · The terminal is never embedded. The app attaches to a session by
  reading files.
- 2026-11-28 · plan · User panes are in scope (phase 8), as sandboxed iframes over a
  `postMessage` bridge, with read-only SQL (`ccboard query`, step 1.11) as the data path
  for scripts and panes alike. An MCP server over the same read-only queries is "later".
- 2026-11-28 · 0.1 · `cargo deny` runs with the core as the only root (`--manifest-path
  crates/core/Cargo.toml`): a workspace-wide ban on `axum` would also forbid it in `ccboard-serve`.
- 2026-11-28 · 0.1 · `app/src-tauri` (`ccboard-app`) is a workspace member: one lockfile, one
  `target/`, and `make lint` covers it.
- 2026-11-28 · 0.1 · Board dev tools beyond section 4: `jsdom` (DOM for vitest and Testing
  Library), `typescript-eslint`, `@eslint/js`, `eslint-plugin-react-hooks` (eslint for TS and
  React). The template's `@tauri-apps/api` and opener plugin are removed: no Tauri IPC in the board.
- 2026-11-28 · 0.1 · Bundle id `com.felipeburry.ccboard` (pattern of section 17.1). `make
  measure` prints a placeholder until `ccboard measure` exists.
- 2026-11-28 · 0.3 · The markdown link check is `scripts/check-links.mjs` (Node, no new
  dependency): relative links and `#anchors` only; external links are not fetched, so lint
  stays offline.
- 2026-11-28 · 1.1 · A variant's own `kind` field (`Notice`, `ContextInfo`, `BackgroundStart`,
  `Finding`) is written `<variant>_kind` on the wire (`notice_kind`, ...): the event's `kind` is
  the variant name. Fields the reference has beyond Appendix A are kept; `FindingLevel` adds
  `Info`, which the reference's claims watcher uses. Timestamps stay strings (no date crate).
- 2026-11-28 · 1.2 · A `system`/`turn_duration` line becomes `Notice{kind:"turn_duration",
  text:"<ms>"}` (Appendix A has no event for it). Notice kinds keep the reference's names
  (`command`, `command_output`, `interrupt`, `compact_summary`, ...). An adapter panic is caught
  per line and counted as `adapter-error`. `serde_json` uses `preserve_order` so tool inputs
  keep the log's key order.
- 2026-11-28 · 1.3 · A `toolUseResult` that is a string or a list is kept whole in
  `ToolResult.data["value"]` (`data` is a map). Timestamps are parsed by a small ISO-8601
  function in the adapter (`time.rs`) instead of a date crate. `error_kind` is `ExitCode` for an
  `Exit code N` prefix, `Denied` for the two denial phrases, `BadCall` for `<tool_use_error>`,
  else `Other`.
- 2026-11-28 · 1.4 · The hook's carry-over text is recognised by "Open to-dos carried over by
  ccboard" (what step 1.10's hook will print) and by the previous tool's wording, for imported
  archives. `ContextInfo.text` holds the model id for `Model`; the names are in `items`.
- 2026-11-28 · 1.5 · Pointer files are `<app dir>/sessions/<id>.json` (`transcript_path`, `cwd`,
  `session_id`, `time`); `any` follows the newest pointer, else the newest log. A live file whose
  pid is dead means `not_running`; inference (7.2) applies only when no live file names the
  session. Replaced files are told apart by inode on Unix only. The follower is polled; callers
  wait on `follow::watch::Watch` (notify on the log folder, Claude's sessions folder and the app
  folder; 1 s polling when a folder cannot be watched). `ccboard measure` (section 15) and a
  hidden `ccboard follow` that prints counts arrive here because this step's measurement needs
  them; `measure --find` matches processes by program name, so `sh -c` wrappers and `cargo`
  are not counted. New dependencies from section 4: `notify` 7, `sysinfo` 0.37, `directories`,
  `clap`, `anyhow`.
- 2026-11-28 · 1.6 · Deltas are generic: `{slice, op: upsert|remove|set, key?, value}` (an
  entry by key, or the whole slice for small ones), so the board applies every slice the same
  way. The capped list slices (calls, diffs, findings, errors) keep the newest 5,000
  entries; tests, web, background, files, turns and timing are not capped (one entry per
  test run, fetch, task, file or turn; review STA-18). The calls slice keeps the first 3 and last 5
  output lines (the full output stays in the events). Versions are counts in the files slice;
  their content is rebuilt on demand by `state::versions` (the reference's way). The git slice
  runs only `rev-parse`, `status` (also for ahead/behind, instead of `rev-list`) and `log`, when
  the caller asks (`Git::refresh`). The follower applies the state and puts the deltas in its
  batches. New dependencies: `similar` 2, `regex` (not in section 4: the test-run and risk rules
  are regular expressions ported verbatim), `insta` (tests).
- 2026-11-28 · 1.7 · Watchers return `Finding` events (with turn, seq and time of the event they
  are about) instead of bare findings. `Finding.call_id` also holds a prompt's or an answer's
  uuid, as the reference's `ref` did. The `shlex` crate does not split `;|&<>()` the way the
  reference's `shlex.shlex(punctuation_chars=True)` does, so `watch/shell.rs` is a small port of
  that tokenizer instead (no dependency added). The secret rules live in `export/redact.rs`
  already, as in the reference; Rust's regex has no look-around, so the long-token rule is a
  hand-written scan.
- 2026-11-28 · 1.8 · Search covers commands, changed file paths, prompts, answers and notes (the
  five FTS tables of 7.5); tool output is not indexed (the reference's grep left it out by
  default too). Approvals are a table in the database instead of the reference's jsonl file.
  Statistics group by the UTC day: the standard library has no time zones and the plan lists
  no date crate. The recorder takes a per-session lock file with the standard library's
  `File::try_lock` (no `filelock`-style crate), re-indexes the archive when it takes over, and
  writes rows after every poll that archived lines. `rusqlite` 0.37 with `bundled` (FTS5 is
  compiled in; there is no separate `fts5` feature).
- 2026-11-28 · 1.9 · Export times are UTC (no time-zone crate); the reference's output was
  made with `TZ=UTC` for the comparison. The HTML export renders Markdown with `pulldown-cmark`
  (new dependency: the reference used markdown-it; raw HTML is shown as text) and has no
  syntax colours (the reference used Pygments). The JSON export uses this app's event model.
  The differences are listed in `docs/EXPORT.md`.
- 2026-11-28 · 1.10 · `status` uses the live file, else PLAN 7.2's inference from the last 64 KB,
  and says so (`inferred` in `--json`). The hook copies the previous session's notes to the new
  one in the database on a fresh start or `/clear` (the reference copied a notes file); only
  `--carry-over` prints anything. `init` registers the absolute path of the running binary
  (hooks may not have the user's PATH) and keeps every existing setting and hook. `grep --in`
  takes commands, files, prompts, answers, notes. `import-ccview` reads `<claude dir>/ccview/`
  only after the user says yes (or `--yes`), copies without overwriting, and skips the previous
  tool's run-state layout files (`<time>-<pid>.json`).
- 2026-11-28 · 1.11 · The statement as written must itself be read-only (checked before it is
  wrapped), the connection is opened with SQLite's read-only flag, and the 5 s stop uses
  rusqlite's progress handler (feature `hooks`). `--params` values are bound as text.
  `docs/SCHEMA.md` is rewritten by `CCBOARD_UPDATE_EXPECTED=1 cargo test -p ccboard-core --test
  query`; the test also fails when a column has no comment.
- 2026-11-28 · 2.1 · Appendix B's "replies" got these fields: `notes{sub,text}`,
  `marks{sub,turns}`, `layouts{names}`, `layout{name,tree}`, `settings{values}`,
  `sessions{rows}`, `search{hits}`, `stats{rows}`, `export{session,format,name,content}`.
  `state.delta` is the slice's `{op, key?, value?}` from step 1.6. Both frame enums end in an
  `Unknown` variant so an unknown type is ignored, not an error.
- 2026-11-28 · 2.2 · The hub has no network: `connect()` gives a client id and a bounded queue of
  JSON text, `receive()` takes a frame, `tick()` polls; the server (2.3) moves text between
  sockets and queues. A new follower catches up before the first greeting, so a subscription
  always gets `session`, `snapshot` chunks, a snapshot of every slice, then live frames. Deltas
  of one tick are coalesced to the newest per (slice, key). A turn no longer in memory is read
  again from the log, from the offset where it starts (the follower remembers each turn's
  offset and line count since review B.7; before that, from line 1). `replay` answers "not yet" until step 3.6. The
  hub runs the recorder for each followed session when recording is on, and calls
  `Shell::set_tray` when a status changes. A client silent for 60 s is dropped by the
  hub. New dependency: `notify` is used directly for one shared wake channel (already in
  section 4).
- 2026-11-28 · 2.3 · The embedded board lives in `crates/serve/board/` (a placeholder page until
  phase 3 builds the board there). The token is 32 random bytes from `getrandom` (new
  dependency: the standard library has no random source). The server writes
  `<app dir>/server.json` (port, pid) while it runs so `ccboard audit` can name the port. The
  identity gate covers every route, health included, so a proxied request without a login
  learns nothing. Server tests use `tokio-tungstenite` and `futures-util` as dev-dependencies
  of `ccboard-serve` only.
- 2026-11-28 · 3.1 · The server embeds `app/dist` when the board was built, else the placeholder
  (`crates/serve/build.rs`, rust-embed's `interpolate-folder-path`). The board keeps keyed slices
  as `{byKey, order, rest}` using a table of where each Rust snapshot holds its entries
  (`app/src/store/slices.ts`); the errors slice now sends `set` (its counts change with every
  entry). `ccboard dump-frames` is hidden; a CLI test fails when `tests/fixtures/frames/mixed.json`
  is stale.
- 2026-11-28 · 3.2 · Pane-scope keys clash only within the panes that handle them (rule 1 reads
  "same scope" per pane); a key event is named like `Ctrl+n`, `Alt+ArrowLeft`, `Y`. The board's
  own UI state (layout, focus, zoom, filters, keys, theme) is a second small Zustand store
  (`store/ui.ts`). Fonts are bundled with `@fontsource/inter` and `@fontsource/jetbrains-mono`
  (new dependencies, OFL). Appendix C's colours do not all reach 4.5:1 (see TODO.md); the test
  lists the ones below and fails if that list changes.
- 2026-11-28 · 3.3 · Following lives in the leaf (`useFollowState`: the paused marker and the
  countdown), the divider in the pane (`useNewDivider`). Keys reach the focused pane as an event
  on its leaf (`usePaneKey`); `follow` goes to every leaf. A frame's counters are a small
  component (`Counters`) so they stay live. `VirtualList` draws every row when the list has no
  measured height (tests, hidden leaves). New dependency from section 4: `@tanstack/react-virtual`.
- 2026-11-28 · audit (3.2) · A leaf's edge is "recent" for 5 s after a delta or live events for
  the slices in its pane's manifest (snapshots and replay do not count), "alert" while the pane's
  optional `alert(state)` is true (commands: an approval prompt or a dangerous command running;
  questions: approval, input or an open question). The unread dot means data arrived since the
  pane was last focused or zoomed. A close with 4403 stops reconnecting (the token is stale).
- 2026-11-28 · audit (3.3) · A selection from another pane scrolls a full view to the turn's
  first entry (`useReveal`); the turn the pane selected itself does not move it. `[` and `]`
  send `select` like a click.
- 2026-11-28 · 3.4 · The to-dos sort (Appendix D "sort") gets the pane key `todo_sort`, default
  `o`: the reference's `s` is the board's `sessions` key here (rule 2 of 3.4).
- 2026-11-28 · audit (2.2) · The hub reads git for a session when its follower starts and after
  a batch with a tool result, at most every 2 s, never during replay or while nothing happens
  (the reference polled every 5 s; this keeps an idle board at 0 % CPU). A commit the user makes
  while Claude is idle shows after Claude's next tool result.
- 2026-11-28 · 3.5 · The notes pane saves through the shell's `BoardApi.send` (`notes_set`), the
  same object the shell gives every pane for copy and history; it never sees the transport. The
  shell asks for the notes and bookmarks when a session arrives. Ctrl+n works inside the editor
  (the board's keys skip text fields).
- 2026-11-28 · 3.5 · (Replaced by the owner's decision below.) The files pane first listed only
  the files Claude touched, without a preview.
- 2026-11-28 · 3.5 · New frames `file_history {sub, path, limit?}` → `file_history {sub, path,
  rows}` (store::search::history, the session's own changes left out) for the history pane, which
  asks through the shell's BoardApi like notes. A row does not open the diff yet: that needs the
  archived session (replay, step 3.6).
- 2026-11-28 · 3.6 · `replay {sub?, session, speed}` points the client's subscription (default
  `main`) at `<app dir>/archive/<session>.jsonl` through its own entry, so each client keeps its
  own pace; the tailer gives out the archived lines at their log times divided by `speed` (0 = at
  once); a replay is never recorded again. Subscribing again returns to the live session.
- 2026-11-28 · 3.7 · Parity (docs/PARITY.md): `all` is replaced by layout presets; `g` by a
  click; `c` (clear) is dropped (panes keep bounded histories); `q` is the desktop app's tray menu;
  `play` and its keys come with phase 5. End follows the focused pane, `f` every pane.
- 2026-11-28 · 3.5 · Owner: the files pane may read the project folder. New frames
  `project_files {sub}` → `project_files {sub, root, paths, truncated}` and `file_read {sub, path}`
  → `file {sub, path, content, note}` (core `project.rs`, port of the reference's `files.py`):
  read-only, inside the session's folder only (links followed and checked), 20,000 files and
  512 KB at most, no binaries. Section 11 and docs/SECURITY.md list it. This replaces the
  earlier "touched files only" line.
- 2026-11-28 · 3.2 · Owner: the text colours below 4.5:1 move to the nearest shade of the same
  hue that reaches it on every surface (Appendix C updated); the contrast test now requires all.
- 2026-11-28 · 3.2 · Owner: layouts follow 9.3's rule (`size` is the first child's share); nothing
  is imported from the previous tool's layouts, so they need no conversion.
- 2026-11-28 · 1.10 · Owner: a session may be named by the start of its id (the 8 characters
  `ccboard sessions` shows) wherever a command takes a session, when exactly one log starts so.
- 2026-11-28 · 4.1 · The desktop app has no project folder, so its window opens
  `/?token=<token>&follow=any`: the board subscribes with `any: true` (the newest live session);
  a browser tab from `ccboard serve` still follows the server's folder. The tray's Sessions item
  shows the window and sets `#sessions`, which opens that screen (no IPC). Recording switches at
  once through `Hub::set_recording` and is saved as the `recording` setting, which the app reads
  at start. Tray icons are coloured dots drawn by `scripts/tray-icons.py` (a ring when not
  running). The window-state and autostart plugins' files are listed in section 11 and
  docs/SECURITY.md.
- 2026-11-29 · owner · additions.md settles what the plan named without saying how
  (selection, zoom, notifications, history on demand, following, bookmarks, tiles, tasks'
  output); it binds like this plan. A click never zooms (3.2 "tap a tile" withdrawn). Other
  devices (7.1) are set aside.
- 2026-11-29 · 4.2 · Notifications are decided in the hub (`protocol/notify.rs`) and shown by
  the app's Shell; `ccboard serve` shows none. A notification is never sent for what the log
  held before the app started, nor during a replay. A danger finding about a call with no
  result yet is held: a permission prompt for that call sends the one approval notification
  ("· a dangerous command"); a call that runs without a prompt sends the finding when its
  result arrives. `notify.finding` covers danger and secret findings (additions.md 2.2's list);
  unverified claims send none (owner, additions.md 9.5). The app skips a notification
  while its window is visible, focused and not minimised. A click brings the app to the front
  (macOS); the Dock's reopen shows a window hidden in the tray. The window's address carries
  `app=1`: links (web pane, Markdown in messages) and exports then go through the `shell` frame
  to the system browser and a save dialog, since the webview opens neither. The save dialog is
  not waited for (the hub's thread must not wait on the main thread), so the board shows
  "saving <name>: choose where", not where it was saved. Markdown links in messages now open
  outside the board in a browser tab too (before, a click replaced the board).
- 2026-11-29 · additions 6 · Owner: the reference's pane menu (`ctrl+p`) and close pane
  (`ctrl+w`) come back; the line in additions.md that dropped them was written without asking.
  Built as `shell/PaneMenu.tsx` over the board with the reference's actions and texts; the
  tree operations are in `layout/tree.ts`. The last pane cannot be closed (the board has no
  quit); a notice points to the menu. Saved layouts load through `layout_get` and are applied
  when the frame arrives (`ui.pendingLayout`); presets apply at once. Before this, no control
  on the board reached the presets or the saved layouts, although PARITY.md said they replaced
  `all`; corrected there. Keyboard resize (`ctrl+alt+arrows`) is left for the owner.

---
- 2026-11-29 · additions 9.1 · Owner: list panes (commands, diffs, messages, turns, errors,
  tests, web, recap, timeline, tasks, todos, files, history) show their full view at every
  size and have no tile (`tile: false` in the manifest); in a 4 × 3 layout every leaf was a
  tile and no keys or scrolling worked. State panes keep their tile. `lib/tileTurn.tsx` and the
  list panes' tiles are gone; additions 1.4 now applies to no pane.
- 2026-11-29 · additions 9.2 · The `calls` and `diffs` slices keep the newest 5,000 entries
  (`MAX_ENTRIES`), and the list panes show all of them; history on demand stays in messages
  only, where the event ring is much smaller. Their snapshot and `remove` deltas carry
  `dropped`; commands and diffs then say "N older entries not shown (the export has
  everything)", and a jump to an older turn says so and leaves the pane where it is. A
  session needs more than 5,000 commands or file changes to lose any.
- 2026-11-29 · additions 9.3 · `Ctrl+Alt+arrows` resize the focused pane by 5 % (the
  reference's `action_resize`): the nearest split above it on that axis moves, kept between
  0.1 and 0.9 and, since review B.5, never below the 120 × 80 px a divider drag keeps; Right and Down grow it, Left and Up shrink it.
  Ignored while zoomed. Fixed keys, like `Alt+arrows`.
- 2026-11-29 · additions 9.5 · Owner: unverified claims do not notify and there is no
  `notify.claim` setting: claims are frequent and not urgent; a banner each time would drown
  the useful ones. They stay in the errors pane and colour its edge.
- 2026-11-30 · 4.3 · The web pane's view id is `page` ("Web page"): `web` is already the
  WebFetch/WebSearch pane. In the desktop app the page is a child webview (Tauri feature
  `unstable`, `Window::add_child`) driven through the `shell` frame's `page` action (show with
  the leaf's rectangle, hide under a menu or screen, close when hidden or gone, back, reload,
  close_all on every new connection), so the board still uses no Tauri IPC; its label is
  `page-<id>`, no capability names it and its pages are remote, so it gets no IPC. In a browser
  tab the page is an iframe (`allow-scripts allow-same-origin`, which is safe only because the
  board's own origin is refused as an address; with `allow-popups` for a page's links that
  open a new tab, `allow-forms` for its search boxes and forms, `allow-presentation` for
  its video in full screen; and no top navigation, so it cannot replace the board; review
  DOC-18). The address is kept in the leaf's `args`
  (PaneProps gained `args` and `setArgs`), so it is saved with the layout. Back in a browser
  tab steps through the addresses typed (a framed page's history is out of reach).
- 2026-11-30 · 5.1 · The games are two panes, `runner` and `snake` (`panes/games/`), with
  their rules in pure `engine.ts` files and drawing on a canvas. The runner keeps the
  reference's 15 steps a second (positions in cells, the same constants); the loop runs on
  `requestAnimationFrame` through `useActiveLoop` and steps the rules at that fixed rate. While
  a game has the focus every key stays in it except Escape, Tab and anything with Ctrl, Alt or
  Cmd (focus moves, the pane menu). Best scores: settings `games.runner.best`,
  `games.snake.best` (the database is open with recording off too, review B.2).
- 2026-11-30 · 5.2 · The plot pane's series: output tokens per turn (`cost.per_turn`), cost and
  duration per turn (`turns`), and context size, which the slices keep only as the current
  value, so the pane samples it per turn while the board is open and says so. The pick is kept
  in the leaf's args. Checked in Chrome on the mixed fixture: the chart draws with axes and the
  hover legend; the runner game held 60 fps (worst frame 18 ms) in the same board.
- 2026-11-30 · 6.1 · Owner: the `toml` crate (1.x, no network) reads `<app dir>/rules.toml`.
  `[[rule]]` tables: `name`, `level` (danger by default, or caution), `reason` (optional), and
  either `pattern` (a regex on the raw command) or `command` + `flags` (the program, every flag
  among its arguments); unknown fields are refused. Followers share one copy, re-read when the
  file's time or size changes (a stat per batch with a command). At the same level a built-in
  rule wins. A file that cannot be used gives no user rules and one message: the errors slice's
  `rules` field (shown like the drift entry) and a warning on stderr from `ccboard serve`. The
  archive's indexer keeps the built-in rules only.
- 2026-11-30 · 6.2 · Owner: ureq 3 with rustls (no default features), in `ccboard-serve` only.
  The hub reads the `webhook_url` setting (http or https; set in the settings screen) and hands
  each notification event to the Shell's new `alert` method, before the `notify.*` settings
  (those turn off the system notifications only). The server wraps the host's Shell in
  `WebhookShell`, which posts from one background thread (5 s each, 64 queued at most, a full
  queue drops) so the hub never waits on the network. `state` is the state the event means
  (needs_approval, needs_input, your_turn), and for a finding Claude's current state; `kind` is
  `danger` or `secret` for a finding, else null.
- 2026-11-30 · 8.1 · User panes: `core/panes.rs` installs a folder as a copy under
  `<app dir>/panes/<id>/` (20 MB at most, no hidden files or links) and keeps what the user
  accepted in `ccboard-install.json` beside it (only what the manifest asked for). The server
  serves `/panes/<id>/<path>` with `default-src 'none'; script-src 'self' 'unsafe-inline';
  style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src
  <accepted or 'none'>; form-action 'none'; base-uri 'none'; frame-ancestors 'self'`. One
  iframe per pane for both sizes (told its `mode`), `sandbox="allow-scripts"`. The bridge
  (docs/USER_PANES.md) sends a slice's whole current value whenever it changes rather than
  snapshot-then-deltas: simpler for a pane author, and slices are small apart from the
  capped lists. `query` goes to a new `query` frame the hub answers only for a pane whose
  install accepted the database (checked on the board too). A pane's settings are one value
  under `pane:<id>`, 64 KB at most (checked on the board and the server). Checked in Chrome:
  a test pane installed with `ccboard panes install` showed live counts in full and tile mode
  (the iframe kept across the switch), and its `fetch` to example.com was blocked.
- 2026-11-30 · 8.2 · `sdk/pane-sdk` is its own pnpm package (its own lockfile; `make test` and
  `make lint` run it), plain TypeScript with no runtime dependencies, built by `tsc` into one
  ES module a pane copies into its folder (a pane may load only its own files). `render(pane,
  {tile, full}, root)` is plain DOM; React users render from those functions. `ccboard pane
  dev <folder>` (alias of `ccboard panes dev`) starts the server, serves that folder as the
  pane (what it asks for allowed), opens the board with `?pane=<id>` (that pane alone; the
  saved layout is neither read nor overwritten), and polls the folder every 0.4 s: a change
  sends `pane_reload` to every board. Pane files carry `Access-Control-Allow-Origin: *`: a
  sandboxed page has an opaque origin, so its module scripts are cross-origin requests and
  load only with it (the files are the pane's own code). The tutorial's three files are the
  SDK's test files; a test checks the document holds them word for word and runs them.
  Checked in Chrome: `ccboard pane dev` on the tutorial showed the bars per turn, and
  changing the letter in main.js reloaded the pane with the new counts.
- 2026-11-30 · 8.3 · `examples/panes/`: letter-count (the tutorial's files; a test keeps them
  equal), letter-count-sql (the same count with `query` on the `answers` table), clock (an
  active pane that logs its lifecycle and runs its timer only while visible) and plot (id
  `plot-user`: `plot` is the built-in's), drawn as SVG since a pane loads only its own files.
  The SDK is not committed into them: `make examples` builds it and copies it in
  (`pane-sdk.js`, ignored by git). `render` now returns its stop function with `.redraw()`
  for data a pane gets itself (a `query` answer, a timer). The SDK's tests run all four
  against a fake board. Checked in Chrome: all four installed with `ccboard panes install`
  showed live data; the clock zoomed showed mode, visibility and focus changing.

- 2026-11-30 · review · The lead's review (`review.md`) comes before the next plan step while
  its section B has unticked items; `CLAUDE.md` says so. A test never depends on the clock or
  on a file's mtime (a retention test read a copied fixture's mtime and failed a day later).
- 2026-11-30 · phase 9 · Owner: phase 9, "the owner's features", added after using the built
  app: menu bar and help screen, attention (idle reminder, task finished, tray glance, quiet
  hours, loop detector), looking back (search that opens a replay at the turn, the prompt
  library as a search kind, approvals pane, the day heatmap, one-turn export), seeing the work
  (agents pane, open in editor, side-by-side diffs, copy board as text), health (drift shapes,
  config file). Budget alerts, the compaction warning and cost outliers are deferred: the
  owner is on a plan, cost is not a constraint. Rule 13 (help is part of the step) added.
- 2026-11-30 · phase 9 · `chrono` (default features: the machine's own offset through the OS,
  no time-zone database) is added to the core for two things the standard library cannot do:
  the user's local day (the heatmap; the stats stay as the CLI prints them, UTC, until someone
  asks) and the quiet-hours wall clock. Never `chrono-tz`: ccboard runs where the user sits
  and only ever needs that one zone. Every function that uses it takes the offset or the time
  as a parameter, so tests pass an explicit one and never read the machine's zone.
- 2026-11-30 · 9.1 · The menu bar acts through `location.hash` like the tray (no Tauri IPC in
  the board, section 4.1); the hash grammar is `#screen/x`, `#key/id`, `#layout/preset`,
  `#theme/x`, `#density/x`, and since 2026-12-01 `#menu/save_layout` and `#menu/load_layout`,
  which open the pane menu at that step: the saved layouts live in the database and the menu
  is built once, so the menu bar's "Saved layouts…" and "Save layout as…" go through the
  board's own list (owner, 2026-12-01). Alt+arrows at an edge of the board go on in reading
  order, around the board, so one arrow visits every pane; saving a layout under a taken
  name asks twice. Help is Markdown bundled at build time from `docs/help/`, so
  it works offline and the link checker covers it.
- 2026-11-30 · review B.1 · The debug log: `paths::debug_log` installs a `tracing` subscriber
  writing to `<app dir>/debug.log` (appended, no colours, debug level) when `CCBOARD_DEBUG=1`,
  first thing in `ccboard` and the desktop app. `ccboard hook` never opens it (it must stay
  silent and under 50 ms, and runs on every Claude Code event). A pane's error stays in the
  browser's console: sending error text from the board to the server would be a new path for
  session content. Log lines carry ids, paths, counts and error messages, never a frame's
  content, a command or a webhook URL past its host.
- 2026-11-30 · review B.3 · The errors slice is a keyed list capped at 5,000 like calls and
  findings (replaces the 3.1 line "the errors slice now sends `set`"): an entry is keyed by
  its number in the session (entries can share a log line), a new one is one `upsert`, and
  the slice no longer carries `counts` (they could not follow upserts; the board counts the
  entries it holds). `drift` and `rules` still change by `set`.
- 2026-11-30 · review B.4 · Retention runs in the hub: two minutes after its first tick, then
  every hour, while recording is on, `clean_archive` with the `archive_days` and
  `archive_max_mb` settings (PLAN 12's defaults when unset; 0 or less: no limit for that one).
  `Hub::clean_now` does the same at once; no frame yet. With recording off the archive is
  left alone.
- 2026-11-30 · owner · Progress notes (non-final `AssistantText`) belong in the messages pane
  only: the commands pane shows commands, nothing else (Appendix D's commands row amended;
  the reference showed them in both). Additions 1.3's link stays: selecting a command still
  reveals the note before it in messages. Review B.18.
- 2026-11-30 · 9.4 · `shell open_url` accepts an allow-list of editor schemes (`vscode`,
  `vscode-insiders`, `cursor`, `zed`, `jetbrains`) next to `http` and `https`, for "open in
  editor"; nothing else, ever.
- 2026-11-30 · review B.8 · The carry-over hook does not read only the last 1 MB, as the review
  suggested: the task tools (`TaskCreate`, `TaskUpdate`) build the list from every create and
  update, so a tail would lose items. `todo::last_in_log` finds, with two regex scans, the to-do
  tools' calls, the results for those call ids, whole lists (`newTodos`), carried-over text and
  the last line with a time, and feeds only those to an adapter, in log order. Same answer as
  a full reading (tested on every fixture); 6 ms for 20 MB.
- 2026-11-30 · review B.10 · The `shell` frame's `notify` action is gone (Appendix B and
  PROTOCOL.md amended): the board never sent it, and it let any client show any text as a
  notification, against the rule that notifications carry the state and the pane name only.
  Notifications are the hub's alone (`protocol/notify.rs`); `open_url`, `save` and `page` stay.
- 2026-11-30 · review B.15c · The web page pane keeps its webview across the tile/full switch:
  its id lives in the leaf's `args.page`, the tile hides the webview instead of closing it,
  and a close waits one tick so a view of the same leaf mounting in between keeps it. It is
  still closed when the leaf is hidden or gone (PLAN 3.5). `show` is sent at most once per
  animation frame and only when the rectangle moved. The app logs each page op (name, wait
  and time on the main thread) to the debug log, never the address.
- 2026-11-30 · review B.15d · The web page pane opens a YouTube `/embed/<id>` address as its
  watch page (`/watch?v=<id>`, `start` kept as `t`): since 2025 YouTube refuses an embedded
  player opened without a Referer naming the embedding site (error 153), and the pane opens
  pages on their own. 4.3's done-when is now "a YouTube page plays".
- 2026-11-30 · 9.1 · The hash grammar has one more form than the plan lists:
  `#screen/help/<section>` opens help at a heading's anchor, for the Help menu's "Keys"
  item (`#screen/help/keys`). The menu's hashes are listed once, in
  `app/src/shell/menu-actions.json`, read by the Rust test (every item is in it) and the
  TypeScript test (the grammar accepts all of it). Menu items carry no accelerators: the
  board's keys are the user's to change, so the menu shows none.
- 2026-11-30 · 9.3b · Hand approvals were never recorded: `store::settings::record_approval`
  existed (with its table and `ccboard approvals`) but nothing called it. The hub now
  records one when a permission prompt asked about a Bash call and that call's result came
  without a denial, while recording is on and never for a replay. The command is the
  call's own (the index already holds it); the project is the log's `cwd`.
- 2026-11-30 · 9.4a · The agents pane counts subagent calls by when they ran, not by
  `agent_id`: events carry `sidechain` but no agent id, so a sidechain call is counted under
  the agent call whose run (call to result) contains it. Nothing is shown per agent until
  such lines exist (`docs/LOG_FORMAT.md`: not seen in real logs).
- 2026-12-01 · 4.1 · `make build` bundles the .app only (`--bundles app`): the .dmg step's
  `hdiutil detach` fails with "Resource busy" on macOS 27 after the .app is already built,
  and the .dmg belongs to the release build (4.4, release.yml).
- 2026-12-01 · owner · While zoomed, `Alt+arrows` step through the panes in reading order,
  numbered 1 to n and around (right and down forward, left and up back): zoomed there is no
  geometry on screen, and a geometric step skipped panes in the owner's layout. The zoomed
  pane's title row holds the numbered list and zooms the one picked. Un-zoomed, the arrows
  stay geometric, going on in reading order only at an edge. The pane menu's list scrolls inside its box (it spilled over on a
  small screen). Text size: the board handles Cmd+, Cmd- and Cmd+0 itself in the app and
  keeps it as the `ui_scale` setting (CSS `zoom` on the root); the webview's own zoom hotkeys
  are a script that needs Tauri IPC, which the board does not use, so they did nothing. The
  plain ↑ and ↓ (fixed) select the previous and next entry in the focused pane; `j`/`k` were
  the first choice and lasted a day.
- 2026-12-01 · owner · List panes: the turn rule is no longer `position: sticky` inside a
  virtual row (it held for one row and the output ran over it); instead the pane shows a
  turn head above the list for the first row on screen when that row is not the first of its
  turn (commands, diffs, messages). ↑ / ↓ (`next_entry`, `prev_entry`, entries scope; the
  line above: `j` / `k` lasted a day) select the next or previous entry in the focused
  pane like a click. A selection of a turn
  the pane has nothing of lands on the last entry before it; the diffs notice stays. `f` and
  `End` scroll every list to the newest even when the pane already followed. The errors pane
  drops its turn bars: each line says its turn, in log order (sorted by `seq`).
- 2026-12-01 · owner · Errors and tasks can be cleared: `c` (`ack`, pane scope) marks what is
  on screen as seen and hides it; `d` shows the seen ones again; the titles count only what is
  new. Seen ids live in the settings as `ack:<pane>:<session>` (kept across restarts, left
  out of the settings file). The errors pane groups by kind, worst first, log order inside.
  A step with ↑/↓ scrolls just enough to keep the entry in view; a jump from another pane
  still puts it at the top.
- 2026-12-02 · 9.9a · The marking lives in `lib/find.tsx` (a component needs JSX; its test
  is `find.test.tsx`). The leaf hands its filter text to the rows through a context
  (`Needle`), so no pane passes it down by hand. Messages mark inside the Markdown with a
  small rehype plugin of our own (`rehypeMark`; no new dependency). One text marks at most
  1,000 matches (`MARK_CAP`): one letter typed on an expanded 10,000-line output would
  otherwise build tens of thousands of elements per keystroke. A collapsed entry swaps in
  its first matching line and shows "· N matches" only when nothing it shows has a match;
  in diffs that is per file (the file's shown lines), the count on the block's first file.
- 2026-12-02 · 9.9b · `Ctrl+g` for `find_next` because `n` is taken (notes) and F3 needs
  fn on a Mac keyboard; `keyName` now keeps Shift in a letter's chord with Ctrl or Cmd
  ("Ctrl+Shift+g"), as `find_prev` needs (a capital alone and a symbol's Shift are as
  before). The stepping is per pane (a filter is per pane). The match stepped to is the
  n-th mark of its entry's element once drawn, found after render, not a `current` number
  passed through every row's fields: a row marks several fields and its collapsed form
  draws fewer, so only the drawn marks agree with what is seen; an entry that draws fewer
  than n is opened, and when it still has fewer (a field the row never shows) the last
  one is current. Before the first step the box says "12 matches". User panes count
  (`found` in the bridge and the SDK), they do not step. The count-only panes are tasks,
  to-dos, files, recap and web.
- 2026-12-02 · 9.6a · A hook is "ours" when its command ends in ` hook` or ` hook
  --carry-over` **and** the program's file name is `ccboard` (or `ccboard.exe`), so Remove
  never takes out someone else's `… hook` command; `command_for(program)` builds the
  quoted command for `init` and the app alike. `Hook.command` holds the program's path.
- 2026-12-02 · 9.6b · The sidecar is named in `app/src-tauri/tauri.sidecar.json`, merged
  by `make build` (`tauri build --config`) instead of in `tauri.conf.json`: `tauri-build`
  checks that every `externalBin` file exists on every compile, so with it in the main
  config `cargo clippy --workspace`, `cargo test` and `make dev` would fail until a release
  `ccboard` had been built and copied. The app's own executable is `ccboard-app`, so the
  bundled `Contents/MacOS/ccboard` does not collide with it.
- 2026-12-02 · 9.7b · `before` is an optional field, present on the last snapshot chunk
  only (0 when nothing was left out), so older clients and the other chunks are unchanged;
  the recorded frame fixtures gain `"before": 0`. Only the messages pane reads it: the
  commands, diffs and other list panes list from slices, which are sent whole and are not
  cut by the first page, so their "older entries" line stays the slices' own `dropped`;
  the help sentence is under messages only.
- 2026-12-02 · 9.8 · `size` is the leaf's size with its title row (fit takes off
  `TITLE_ROW`, 24 px); block heights are estimates in px per pane (a line, a table row, a
  sparkline's height), not measured from the DOM, so the choice is the same in tests and
  never loops. `fit` stops at the first block that does not fit (a prefix of the priority
  list). A tile always shows "…" (the full view has more); the "…" reaches the frame
  through a context (`ShowsMore`), so `Counters` stays without props. The context pane
  picks its blocks by priority but draws them in its usual order; "skills available"
  comes last. Questions: what waits, the permission detail, past answers.
- 2026-12-02 · 3.2 · Several sessions: the hub reads `<claude dir>/sessions/*.json` once a
  second (as the locator does) and sends a board-wide `live` frame when the list changes, and
  after `welcome` when it is not empty, so the recorded frames and a board with one session
  are unchanged. A row shows a state, a time and a folder name, never what Claude runs. A
  click re-subscribes `main` to that session id (an explicit, sticky subscription); a
  reconnect goes back to the page's live subscription.
- 2026-12-02 · review · A `history` answer in several chunks (a turn with over 1 MB of
  events) lost its later chunks: the board resolved on the first one. `events` frames of
  a history answer carry `more: true` on every chunk but the last (absent otherwise, so
  live events and old boards are unchanged) and the board gathers them. The strip's
  pinned session (3.2) goes back to live when it ends or is the only one left.
- 2026-12-02 · review · Reading the whole codebase for the tester build. `any` (the newest
  session anywhere) followed the newest hook pointer whatever its age; a pointer outlives
  its session (the hook removed, a log deleted), so a log written after both the pointer
  and its transcript wins now. A search pattern with regex characters that is not a valid
  regex ("C++") is searched as the words typed instead of finding nothing. The tailer
  says `more: false` when its log is gone (the follower read on while `more` was set). An
  exported answer's Markdown link keeps only http, https, mailto, relative and anchor
  destinations (`javascript:` became `#`). The history and approvals tables show the
  local day, as the sessions screen does.
- 2026-12-02 · 9.13 · The debug log's switch is a flag file in the app folder, not a
  settings row: the log starts before the database opens, and the `ccboard` command
  shares the folder. The tester's scripts are `.command` files (a double-click opens
  Terminal) in `scripts/tester/`, zipped with the .app by `make tester`; no installer and
  no signing yet (4.4), so TESTER.md says how to open an unsigned app once.
- 2026-12-02 · review ADP-1 · The release profile unwinds on panic (the default; it
  aborted since 0.1), so 1.2's per-line `catch_unwind` holds in the shipped app too: an
  adapter bug costs one line, counted as `adapter-error`. A test keeps `abort` out.
- 2026-12-02 · review FOL-1 · `any` is sticky like a project: the first look takes the
  newest pointer unless a log was born after it and written after its session (else,
  with no pointer, the newest log); after that only a pointer written or a log born
  after the pick takes over. Reworks 6fcd455, whose stale-pointer case still holds.
  The locator takes a test-only `with_birth`: a file's birth cannot be set everywhere.
- 2026-12-02 · review FOL-4 · Pointers whose log is gone and that are a day old are swept by
  the locator, at most hourly, not by the hub's retention clean (that one runs only while
  recording). A pointer to a log not yet written (a new session, `/clear`) stays.
- 2026-12-03 · review STA-3 · The risk watcher's tokenizer departs from ccview's shlex
  (risk.py:197): a newline outside quotes ends a command (none after `|`, `&&`), `#` is a
  comment only at a word's start and only to its line's end, and a backslash-newline joins
  lines. In ccview the first comment hid every later line and a URL's `#v2` cut a pipe.
  The newline is handled in the tokenizer, not by splitting the text first, so a quoted
  multi-line string stays one word.
- 2026-12-03 · review STA-4 · Beyond ccview (risk.py:211-215): `sudo`/`doas`, `env`,
  `nice`, `timeout <n>`, `xargs`, `command`, `exec`, `nohup` and `time` are prefixes whose
  options with a value are skipped with it (`sudo -u root rm` is `rm`); a shell's `-c`
  command and `eval`'s words are classified again, two levels deep at most; `$HOME` and
  `${HOME}` count as `~` for `rm` and writes outside the project.
- 2026-12-03 · review STO-13 · The day view and a day's sessions list use one UTC offset,
  the machine's now, for every day of the year: a session at 23:30 local in the other
  half of a daylight-saving year can land on the day before or after. Kept so a clicked
  day and its list (`sessions` with `day`, PRO-8) always agree; an offset per timestamp
  would have to change both together. The day view takes the sessions that started in
  its window (not the ones updated in it).
- 2026-12-03 · review SYS-21 · `ccboard-serve` turns on tokio's `signal` feature (tokio is
  already in section 4; the feature adds `signal-hook-registry`), so `ccboard serve` stops
  cleanly on Ctrl+C or SIGTERM: `tailscale serve` is stopped and server.json removed. The
  core is unchanged and still has no network or signal code.
- 2026-12-03 · 9.7 · The two programs (`ccboard`, `ccboard-app`) run on mimalloc, with
  its defaults, and the first-subscription budget is 250 MB above idle, not 150. Measured
  on the 228 MB log after the three fixes of the day (the `calls` slice cuts its lines,
  the catch-up streams the log, the greeting serializes as it goes): the live heap peaks
  at 112 MB, and with the system allocator RSS still grows by 337 MB, because macOS's
  malloc keeps what 30,000 parsed lines used and fragments it; mimalloc, back to back on
  the same machine, grows by 187 MB and is not slower (first page 1.83 s against 1.91,
  replay 1.79 against 1.91). 250 leaves room for the 30 MB the runs vary by; 150 would
  need a smaller ring or the first page cut further, which lose data. A `#[global_allocator]`
  is a program's choice, so the core, a library, has none; the bench test declares the
  same one so it measures what the programs see. An earlier comparison of mimalloc
  against a figure from the morning (a different machine state) wrongly read it as 70 %
  slower; only back-to-back runs count.
- 2026-12-03 · deps · `rusqlite` 0.43 (was 0.37, section 4 says 0.3x): the bundled SQLite
  before `libsqlite3-sys` 0.39 has RUSTSEC-2026-0459. Feature `fallible_uint` keeps `u64`
  binding as 0.37 had it (an error above `i64::MAX`); `query_readonly` takes `&mut
  Connection` because the progress handler now needs it.
- 2026-12-03 · 7.3 · The core keeps, compares and sends paths with `/` on every system:
  `paths::slash` turns `\` into `/` and drops `\\?\` on Windows only (elsewhere `\` can be
  in a name), applied where paths come in: `normalize` (files, diffs, git), the project's
  file list and the session's `cwd`. The board strips `cwd + "/"`, and a log's `C:\...`
  never matched git's `C:/...` before. The tailer tells a replaced log on Windows by its
  file index through `winapi-util` (Windows only; already in the tree via notify, walkdir,
  same-file); creation time cannot, NTFS hands it to a file made under a just-freed name.
  `make test` runs with `--no-fail-fast` so one CI run lists every Windows failure.
  `paths::canonical` is `canonicalize` without Windows' `\\?\`: the locator resolved the
  project to `\\?\C:\...`, which never matches the log folder Claude Code names from
  `C:\...` (the tests hid it by using `\\?\` folders too).
- 2026-12-04 · 9.9a · Review BRD-5: `occurrences` no longer counts overlapping matches
  ("aaaa" holds "aa" twice, not three times). The marks never overlapped, so the counter
  said more than it showed and a step could land twice on the same mark.
- 2026-12-04 · 9.9b · Review BRD-16: since 9.9b a key's name includes Shift with Ctrl
  ("Ctrl+Shift+y"); before, Ctrl+Shift+Y was named "Ctrl+y". A key captured that way in
  the keys editor no longer fires and has to be captured again. It is not converted on
  load: a saved "Ctrl+y" may as well be Ctrl+y itself.
- 2026-12-04 · 12 · Review BRD-25, DOC-11: `max_entries` (2,000 per pane) is withdrawn:
  nothing read it. A list pane shows what its slice keeps (5,000 entries, additions 9.2)
  and the board's first page is 2,000 events (9.7b); `maxEntries` left the pane manifest.
  Section 12 lists the settings the code has: the fonts, `ui_scale`, the games' scores,
  `ack:*` and `pane:*`.
- 2026-12-04 · 9 · The board's fonts (e46566d) are two settings, `font_sans` and
  `font_mono`: CSS font-family lists set as `--font-sans` and `--font-mono`, empty for the
  bundled Inter and JetBrains Mono. A bare name (a font installed on the Mac) is quoted
  and the bundled font follows it, so a name that is not installed falls back; they travel
  in the settings file.
- 2026-12-04 · 3.6 · At startup the board draws no pane until the saved layout ("last")
  has come or the server said there is none; with no answer, the default after 2 s
  (`LAYOUT_WAIT_MS`). Before, the default layout's panes subscribed and drew for nothing,
  then gave way to the saved one (the owner, 2026-12-03). The wait is the app's
  (main.tsx sets `layoutWait`); a dev pane does not wait.
- 2026-12-04 · 4 · Review DOC-12: `highlight.js` (section 4, code colours for commands
  and file previews) was never added. Commands, outputs and previews are plain text, and
  diff lines are coloured by kind (added, removed, context), not by syntax. A later step
  may add it; until then nothing loads it.
- 2026-12-04 · additions 5 · Review DOC-15: the `marks` frames carry a bookmark's log
  line as `line` (`[{turn, line, label}]`, `MarkWire` in frames.rs, PROTOCOL.md), not
  `seq` as additions.md 5 writes it: the same number (Appendix A's `seq` is the log line),
  named as the store keeps it. Plain turn numbers are still accepted.
- 2026-12-04 · 9.2b · Review DOC-17: 9.2b's test runs `mixed.jsonl` (two tasks that
  completed) and `web.jsonl` (one that failed) through the notifier
  (`a_background_task_that_ends_notifies_once`), not `tasks.jsonl` as the step says: those
  two hold a finished and a failed task. The step's text is left as written, this line
  says what the test uses.
- 2026-12-04 · 0.2 · Work happens on a `dev` branch; `main` changes only through a pull
  request from it (the owner: a three-system run on every push was too many). `ci.yml`
  and `bench.yml` run on pull requests to `main`, not on push (a push to `main` is a
  merged pull request, already checked); a commit that only changes documents (outside
  docs/help/) or `.claude/` starts no run. 0.2's "a push is green on three OSes" is met by
  the pull requests' runs (#18, #19).
- 2026-12-04 · 0.2 · Done: CI green on the three systems on the pull requests from `dev`;
  the test tags `v0.1.0-test1` and `-test2` (draft releases, deleted after) built the four
  packages with `tauri-action` v1: the `.dmg` for Apple silicon only (`macos-latest` is
  arm64; an Intel build would add an `x86_64` runner to the matrix), `.AppImage` and
  `.deb` on ubuntu-22.04, `.msi` on Windows. The first tag's macOS build failed because the
  workflow set the Apple signing variables to "" when the secrets are absent, and Tauri
  signs whenever `APPLE_CERTIFICATE` is set: the signing step is now gated on the secrets.
- 2026-12-05 · additions 5 · Review PAN-27: `marks_set` carries `session`, the session the
  bookmarks were made in, as `notes_set` does since PAN-1; unless `sub` follows it, the
  reply is `error` `wrong_session` and nothing is saved (the list replaces every bookmark,
  so a stale one would wipe the session's own). The board empties its bookmarks on a
  session switch and `b` waits for the new session's `marks` answer ("bookmarks are still
  loading"), for the same reason. No compatibility default: the board and the server ship
  together.
- 2026-12-05 · 6 · Review STO-18: the `secret-assignment` rule (a port of the reference's
  `redact.py`) also matches after a single `+` or `-` and spaces at a line's start, so an
  assignment on a rendered diff's added or removed line is redacted by the whole-text pass
  too. The secrets watcher shares the rule: it now also names a secret on such a line in a
  command's output (`git diff`). A difference from the reference, which kept the plain
  line-start anchor.
- 2026-12-05 · 4.4 · Smaller packages (owner): the board ships its fonts as woff2 only
  (a Vite plugin drops Fontsource's `.woff` fallbacks, which no engine the board runs in
  reads), and Tauri's `frontendDist` is the server's one-page placeholder
  (`crates/serve/board`): the window loads the board from the local server, so the copy
  Tauri embedded was never shown. Measured on release builds: `ccboard` 9.94 → 9.64 MB,
  `ccboard-app` 15.69 → 14.68 MB. Not done: `rust-embed`'s compression (17 more crates,
  `zstd-sys` among them, and it needs a relative folder where build.rs picks one). Also
  measured, for one binary instead of two: the app binary starts in 10.5 ms, `ccboard`
  in 8.6 ms and the hook's own work is 0.6 ms, so the hook from the app binary would take
  about 11 ms of its 50 ms budget.
- 2026-12-05 · follow FLW-1 · The hook is registered for `SessionEnd` too, which writes
  `sessions/<id>.ended` (the time), never inside the pointer. Notification and Stop write
  a pointer marked `"late": true` only when the session has none, and never rewrite one:
  a pointer's mtime is read as its session's start. `registered()` names the events that
  have none of ours, so an install from before is offered Update hook….
- 2026-12-05 · follow FLW-3 · Replaces review FOL-1's "after that" when Claude Code writes
  live files (`<claude dir>/sessions/` was seen with at least one): `any`'s first look
  takes the running session most recently active (a live pid and no ended mark newer than
  its start; its log's last write or its status change, whichever is later; its log from
  its pointer when it has one, else its folder's `<id>.jsonl`), and after that `any`
  stays on its pick: moving to another session is the window's choice (FLW-4, FLW-5).
  With none running, FOL-1's first look, an ended session only when nothing else is
  there. Without live files ever seen, FOL-1's rule after the pick holds unchanged, a
  `late` pointer counting from its log's birth. 4.1's "the newest live session" now means
  the running one.
- 2026-12-05 · 4.4 · `make build` builds the board once (owner's note 2): tauri.sidecar.json,
  which only `make build` and release.yml merge in, empties Tauri's `beforeBuildCommand`;
  both build the board themselves first. A new `.cargo/config.toml` sets
  `MACOSX_DEPLOYMENT_TARGET` to tauri.conf.json's `minimumSystemVersion` (10.13, now
  written there) for every cargo run: Tauri passes it, `cargo build -p ccboard` did not,
  and the C build scripts of ring, libsqlite3-sys, libmimalloc-sys and objc2 rerun when it
  changes, so each of the two cargo runs rebuilt what the other had built. Measured on the
  owner's Mac, no source change: 7 min before, 4 min 50 s after, the rest being the two
  fat-LTO links.
- 2026-12-07 · docs · Owner: the documents reorganised. PLAN.md split into docs/SPEC.md
  (sections 1-17 and the appendices, numbers unchanged), this file (section 18), and the steps
  (done: docs/archive/phases.md; open: docs/plans/steps.md); additions.md became SPEC Appendix
  E, its numbers kept, still winning where they disagree. Status lives in TODO.md only (make
  lint checks it); finished reviews moved to docs/archive/. The reference project was removed,
  so SPEC's `ref:` paths are provenance only. SPEC rules 2 and 4 and section 5 changed with it.
- 2026-12-07 · build · Owner: `make test` prints one line per test binary or file and the
  ignored and failed tests by name (`scripts/test-summary.mjs`, Node, no new dependency); the
  full output goes to `target/test.log`, `make test-verbose` is the old output. vitest's
  results come from its JSON reporter, since it prints per-file lines only to a terminal.
- 2026-12-07 · follow FLW-4a · The window's lock is kept as the setting `follow.lock`, not in
  `localStorage` as follow.md and next.md said: the app's server takes a free port at each
  start, so the page's origin and its storage are new every time and the lock would never
  come back. A setting lives in the database; `ccboard config` carries it, and on another
  machine it names no running session, so it is forgotten there. "Follow newest" is a
  board key (`F`) so the menu item can reach it through `#key/`, the grammar it has.
- 2026-12-07 · follow FLW-5b · The board compares each `live` list with the one before it
  (apply.ts `liveChange`); the first list of a connection is only what runs, so a reconnect
  never looks like sessions starting (a `/clear` made while disconnected is not followed).
  A continuation during a replay moves only the lock: back to live finds it.
- 2026-12-07 · follow FLW-5c · A new session during a replay, or with no session on the
  board, does nothing whatever `follow.on_new_session` says (as with a lock): a replay is
  not cut short, and an empty board is the hub's `any` to fill. Several new sessions in one
  list: the newest is the one asked about.
- 2026-12-08 · owner · The Web page pane (step 4.3) is turned off, not removed:
  `PAGE_PANE = false` in `app/src/panes/page/index.tsx`. YouTube no longer plays in an
  embedded webview and a whole site in a small pane is not usable. Off, the menu does not
  offer it (manifest `off`), a saved leaf shows a notice and asks for no webview; the
  pane's tests still run on it. Tauri's `unstable` feature and the shell's page code stay.
- 2026-12-08 · owner's note 8 · `secret-assignment` (export redaction and the secrets
  watcher) matches the name case-sensitively, as an environment variable: upper case,
  digits, `_` (`API_TOKEN=`, `export DB_PASSWORD=`, `SECRET_KEY:`). The reference's
  `redact.py` matched in any case, so a declaration in code (`tokens: bool,`) read as a
  secret whose value was its type. A mixed-case name (`export Api_Key=…`) is no longer
  this rule's; lower-case `key: value` stays with `secret-field` and the random-token rule.
- 2026-12-08 · owner · A lock means "do not move me by yourself", not "do not tell me":
  a locked window asks about a new session (with `ask`, and instead of moving with
  `switch`); `stay` keeps only the row. Replaces FLW-5c's "with a lock, nothing", under
  which one click on a row silenced every later new session. The lock shows as 🔒 (the
  strip and its row; a click lets go), and the rows run oldest first, like tabs.
- 2026-12-08 · owner's note 29 · The `.ended` mark names the processes above the hook
  (up to 4, from `sysinfo`), not only the time: a mark is the session id's, and a session
  resumed in a second process, that copy closed, hid the first process still running. A
  live process counts as ended only when the mark names it; the hook reads nothing of
  Claude Code's to know which (its ancestors include the Claude Code process, with or
  without a shell between). A mark with only a time keeps FLW-2's rule.
- 2026-12-09 · owner · Following is decided on the board, not by the hub's `any`: `F`, back
  to live and the restart pick the session themselves (the running one started last; the
  one shown before the replay; the one shown last, saved as `follow.last`). FLW-3 made
  `any` pick once and stay, and FLW-4 still asked it for "the newest", so `F` went back
  to that first pick, even ended (the owner's debug log). The lock is a toggle the user
  sets (🔓/🔒), never moves the window, and a pick no longer locks: replaces FLW-4 items 1
  and 5. `any` is left for the very first pick at start.
- 2026-12-09 · owner's note 20 · The debug log's header names the build's git commit, read
  by build scripts in the two programs that write the log (`crates/cli`, `app/src-tauri`),
  not in the core: a commit would otherwise recompile the core and everything above it.
  "Ended without quitting" is one mark per process under `<app dir>/debug-runs/`, so the
  app and `ccboard serve` running together never take each other's.
- 2026-12-09 · owner · No Apple code signing (it needs the paid developer account; macOS
  asks once, "Open Anyway", as the README says) and no updater for v1: an app that checks
  GitHub by itself would break SECURITY.md's "it sends nothing you did not set up" (the
  webhook is the one thing sent, and only when set). Chosen for v1 instead: a Help item,
  "Check for updates…", that opens the releases page in the system browser, so ccboard
  itself makes no request (not built yet). An opt-in, signed updater (off by default,
  like the webhook) is backlog note 32.
- 2026-12-09 · owner's note 33 · At every start the board follows its session by id (the
  last shown while it runs, else the hub's pick), even when the hub picked that session
  already: the owner's board stayed empty at starts on the hub's pick and showed at once
  when followed by id. One more load at start; the cause is not confirmed, and a
  `board: shows` debug line records what the board held.
- 2026-12-09 · owner · The lock (FLW-4, then the 🔓/🔒 toggle of d019c32) becomes a pinned
  tab: by "lock a window onto a session" (note 12) the owner meant "the tab I keep
  watching", and the plan read "freeze the window"; with both settings on `ask` the window
  never moves by itself anyway, so the toggle only duplicated them. One tab is pinned
  (`follow.pin`; `follow.lock` is ignored); after `follow.return_seconds` (60) elsewhere
  with no click, key or scroll on the board the window goes back to it, not during a
  replay or with a screen open; a pick never unpins; `F` and × on it do. A pin whose
  session no longer runs is forgotten at a restart (its ENDED tab does not outlive the
  app; chosen here, the owner's decision being silent on it).
- 2026-12-09 · owner · The pin's countdown keeps the seconds left in the UI store, one tick
  a second only while it counts, so the strip shows the very count the return fires on;
  the pop-up, a screen or the pane menu open freezes it. Measured: about 0.03 ms of work
  a tick and no memory growth over an hour of ticks (jsdom, the whole board rendered).
  `follow.return` turns the return off without unpinning; it is turned back on in Settings.
- 2026-12-09 · owner's note 20 · The debug log is one file per run of the app or `serve`
  under `<app dir>/debug-logs/`, and the short commands share `commands.log` (cut to 1 MB),
  so a `ccboard status` never pushes a run out. Retention by age and size, not by count
  (the owner and the advisor: a count says nothing of how much is kept): runs older than 7
  days, then the oldest beyond 50 MB, at each start, never the current run; both in
  Settings, stated in the help and SECURITY. `ccboard debug send` copies what is there and
  zips it with macOS's own `ditto` (no zip library; a folder elsewhere). The archive's
  "another follower records this session" is said once per session (note 30).
- 2026-12-09 · owner's note 20 · The debug log's heartbeat (once a minute, only while the
  log is on): the hub's clients, followed sessions, its own memory, and per followed
  session its log's size, how far it is read and the events held; no CPU (`make measure`
  sees it better from outside). About 290 KB a day, well within the 7-day / 50 MB policy.
- 2026-12-09 · owner's note 25 · "Follow" is the sessions' word only (which session the
  board shows). The panes' "back to the latest" is Catch up: key id `catch_up` (a saved
  `follow` key change is moved at read time), View → Catch up (every pane), the pane state
  prop `atLatest` (board and SDK 0.2.0, no alias: no pane outside the owner's exists).
  Renamed before v1; the settings `follow.*` and `follow=any` keep their names.
- 2026-12-09 · owner's note 31 · The webhook test is a frame pair (`webhook_test` both
  ways): the hub hands it to the shell on a thread of its own (the hub never waits), the
  server posts the alerts' shape with `event`/`state` "test", 5 s at most, and answers the
  status (a refusal is an answer) or the error with the scheme and host only.
- 2026-12-09 · owner's note 21 · Restart now is Tauri's `request_restart`: the normal quit
  (server stopped, run marked clean, single-instance lock released), then `open -n` of the
  bundle; turning the log off only notifies (nothing to start).
