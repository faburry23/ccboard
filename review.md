# Review of 2026-11-30 (the lead)

Scope: everything committed up to `738d322` (phases 0–8 as built), read against `PLAN.md`
and `additions.md`. The owner's manual checks (4.1, 4.2, 4.3, 5.1, 8.2) are not repeated
here. This file is for the engineer: section A says what the review changed in the code so
you can read the diff with its reason; section B is the work left; section C is the order
for today (stop after B.4 and say so), in priority order, each
with where, why, how, test and done-when, like `additions.md` 9. Work section B top down,
one commit each (`Review B.n: …` as the subject), `make lint && make test` green, and tick
the box here in the same commit. Nothing here reopens a decision in `PLAN.md` 18.

Overall: the shape is right. The core has no network code (checked with `cargo tree`), the
read-only promise holds (git commands, project folder, task output, `init` only), the
notifications and the webhook carry state only (tests prove it), user panes are sandboxed
as the plan says, and the decisions log explains every departure. The problems below are
mostly bounded-growth and "works until the session is big" problems, plus one test that
depended on the calendar.

---

## A. Changed by the review (read these diffs)

Commit `Review: …` of 2026-11-30. Each line: the file, what was wrong, what changed.

- **`make test` was red.** `crates/core/tests/store.rs` `retention_removes_only_what_it_should`
  failed every run since 2026-11-29 14:32: `Store::add` copies a fixture with `fs::copy`,
  which on macOS keeps the fixture's mtime (2026-11-28), and retention reads the mtime as
  the archive's age when there is no `meta.json`. 24 hours after the fixtures were written
  the "recent" session was old enough to be removed over the size limit. Fix: `add` sets the
  copy's mtime to now (`set_mtime`). Rule for every test from here on: **a test never depends
  on a fixture file's mtime or on the wall clock**; give times explicitly.
- **The tray followed replays.** `crates/core/src/protocol/hub.rs` `send_status` called
  `Shell::set_tray_state` for every entry whose status changed, replays included (a replay's
  status is inferred from the old log, so the icon turned blue while an archive played).
  Now only live entries (`entry.pace.is_none()`) move the tray; replay subscribers still get
  their `status` frames. Test: `a_replay_never_moves_the_tray` in `tests/hub.rs`; the test
  shell `Notes` now records tray states too (its fourth field).
- **`query` was refused for the pane under development.** `requests.rs` `pane_query` checked
  installed panes only, so `ccboard pane dev` on `letter-count-sql` (or any pane with
  `permissions.query`) got "this pane may not query the database" although the decision for
  8.2 says the dev pane gets what it asks for. Now the dev pane's manifest counts. Test:
  `a_pane_in_development_is_listed_and_reloaded` asks a query (the hub now records, so the
  database exists).
- **A memory leak in the board.** `app/src/store/apply.ts` kept every `query` answer ever in
  `queryReplies` (one key per request); a pane that asks on every turn, or every second, grows
  the store all day (PLAN 15: eight-hour run). `userPanes/index.tsx` now deletes an answer
  once it has been posted to the pane. Test: the query test checks `queryReplies` is `{}`
  after delivery.
- **A stale state word.** A `none` frame left `status` as it was, so the strip could say
  "YOUR TURN" next to "No Claude Code session found". `apply.ts` resets `status` on `none`;
  test in `apply.test.ts`.
- **User panes had no edge or unread dot.** `registerUserPanes` registered every user pane
  with `slices: []`, so `useEdge` never saw a change for it. The manifest's slices are passed
  through now (a pane that lists `system` also turns system samples on, which is right).
- **`docs/SECURITY.md`**: two rows of the "What it reads" table were orphaned into their
  own broken tables (and one had three columns). Merged into the table.

---

## B. Open work, in order

### B.17 A fast dangerous command without a prompt never notifies (the owner, 2026-11-30; high; do this first)

Moved to the top of section B by the owner on 2026-11-30: it is a safety warning that
silently does not fire. Do it before B.5; the numbers of the others stay as they are.

- [ ] **Where.** `crates/core/src/protocol/notify.rs` `Notifier::events` and
  `follow/follower.rs` `poll`. The follower appends the watchers' findings **after** the
  events they were made from, in the same batch. The notifier holds a danger finding until
  its call's result arrives (to merge it with an approval prompt into one notification). A
  fast command whose call and result arrive in one poll comes as `[ToolCall, ToolResult,
  Finding]`: the result passes before the finding is held, the finding then waits for a
  result that already came, and nothing is ever sent.

**Seen.** With Claude Code in auto mode, `rm -rf /Users/<owner>/ccboard-check-does-not-exist`
ran without a prompt; the errors pane showed "☠ danger" and the commands pane the red
mark, but no "ccboard found something" notification. With a prompt the approval
notification said "a dangerous command", as designed. The unprompted case is the one that
matters most: nobody was asked.

**How.** In `Notifier::events`, when a danger finding names a call whose result is already
in the same slice of events (or was seen earlier: keep the set of call ids with a result,
bounded like `sent`), send the finding at once instead of holding it. Do not reorder the
follower's batch (the board and the archive rely on log order).

**Test.** `notify.rs`: `[call c1, result c1, danger finding c1]` in one `events` call gives
one "ccboard found something" notice; the existing case (finding, then a permission prompt,
then the result) still gives one approval notice and no second one. A hub test with
`risky.jsonl` written in one append (call and result together) and the notifier live
(not during replay) records one `notify` in the test shell. **Done when** the owner's
auto-mode test above notifies.

### B.1 The debug log the plan promises does not exist (high)

- [x] **Where.** PLAN section 4 lists `tracing` and `tracing-subscriber`; section 11,
  `docs/SECURITY.md` and `ccboard audit` all name `<app dir>/debug.log`, written "when
  `CCBOARD_DEBUG=1`". No crate depends on `tracing`, nothing writes that file, and about 86
  places in `crates/*/src` and `app/src-tauri/src` drop a result with `let _ =` or `.ok()`
  (the recorder, every hub request that touches the store, the shell actions, the webhook
  thread, the dev-pane loop). The pane error boundary writes to the browser console only
  (PLAN 9.2: "the error goes to the debug log").

**Why.** When something misbehaves on the owner's Mac (a webhook that never posts, a
recorder that will not take its lock, a pane refused, a setting that does not save) there
is no way to find out why; the owner's reports can only say what the board shows. The plan
chose the dependency for this; the step was skipped, not decided against.

**How.** Add `tracing` and `tracing-subscriber` (section 4, so no Decisions-log line) to
`ccboard-core` (it has no network, tracing is not network code) and the two binaries. One
function `ccboard_core::paths::debug_log()` installs a subscriber with a file appender on
`<app dir>/debug.log` when `CCBOARD_DEBUG=1` (plain `std::fs::File` in append mode behind
`tracing_subscriber::fmt().with_writer(...)`; no extra appender crate), else nothing. Call
it first in `cli/main.rs` and `app/src-tauri/src/lib.rs`. Then replace the swallowed results
on the paths that matter with `tracing::warn!(error = %e, "what was being done")`: the
recorder's archive and index writes, `requests.rs` (each `.ok()?` that silently drops a
reply), `webhook.rs`'s post, `AppShell` (notification, dialog, child webview), the hub's
`locate`. A frame the board sends that the hub ignores (`parse_client` returns `None`)
logs at `debug`. The board stays out of it: `console.error` is the browser's log, and the
desktop app's webview console opens with right-click → Inspect in a dev build. Say so in
PANES.md where it says "the error goes to the debug log".

**Test.** `cli.rs`: with `CCBOARD_DEBUG=1` and `CCBOARD_DIR` set to a temp folder,
`ccboard status` on an empty folder leaves a non-empty `debug.log`; without the variable no
file appears. `docs/SECURITY.md` is already right; `ccboard audit` too. **Done when** the
owner can send `debug.log` with a bug report.

### B.2 Settings, layouts, notes and bookmarks must not depend on recording (high)

- [x] **Where.** `crates/core/src/protocol/hub.rs` `Hub::new` opens the database only when
  `cfg.record` is true; `requests.rs` `request()` answers `no_store` for every store request
  when there is no database. `app/src-tauri/src/lib.rs` reads the saved `recording` setting
  at start and passes it as `record`.

**Why.** With recording off (the tray's "Recording" unticked once, `ccboard serve
--no-record`, or `--no-record` in a browser tab) the app has no settings, no `last` layout,
no notes, no bookmarks, no saved keys, and the `notify.*` and `webhook_url` settings cannot
be read: `notify()` sees an empty map and shows every notification, and the webhook never
fires. PLAN 12 says `recording` is "the archive and index"; nothing says the user loses the
settings screen. `set_recording(false)` keeps the open database, so the behaviour also
differs between "started off" and "turned off": inconsistent.

**How.** Open the database always (`Hub::new`, unconditionally; `set_recording` no longer
opens it). `record` gates only the `Recorder` (archive copies and the indexer), exactly as
`set_recording` already does for running entries. Keep the `no_store` error for the one
case the file cannot be opened. The games' best-score note in the 5.2 decision ("kept only
until a reload when recording is off") then goes away: amend that line.

**Test.** `tests/hub.rs`: a hub with `record: false` answers `settings_put` and
`settings_get` with the values, and `layout_put`/`layout_get`; `followers()` still runs no
recorder (the archive folder stays empty after a tick). **Done when** the settings screen
works in a board served with `--no-record`.

### B.3 The errors slice: a keyed list, not the whole slice per entry (high)

- [x] **Where.** `crates/core/src/state/errors.rs` (`add` returns `set(self)`),
  `app/src/store/slices.ts` (`errors: whole`), `app/src/panes/errors/index.tsx`,
  `docs/PROTOCOL.md`. Listed in `TODO.md` since 2026-11-29 ("5,000 findings through `State`
  took 59 s").

**Why.** Every failed command, denial, finding or compaction serializes and sends the
entire slice again: O(n²) bytes over a session, and `entries` is the one list with no cap.
A long session with a few thousand errors makes each new one cost hundreds of KB on the
wire and a full re-render of the pane.

**How.** `Errors.entries` becomes `Keyed<ErrorEntry>` with `MAX_ENTRIES`, keyed by `seq`
(unique: one entry per log line; the awaiting-approval finding has the last event's seq,
so key findings by `format!("{seq}:{kind}")` to be safe), with `dropped` like `calls`.
`add` returns `upsert(NAME, key, &entry)` plus `removed(...)` for what fell off; `counts`
is dropped from the slice (the board counts the entries it has: the errors pane's
`Counters` reads `entries(slice)`), or kept and sent only with the snapshot. `drift` and
`rules` stay fields and keep using `set` (they change rarely; a `set` carries the whole
slice, which `fromSnapshot` handles). Board: `SHAPES.errors = { kind: "listIn", field:
"entries", key: by("key") }` (add a `key` field to `ErrorEntry`), the pane reads
`entries()` and shows the "N older entries not shown" line from `rest.dropped` like
commands. PROTOCOL.md: the snapshot shape and the `dropped` field.

**Test.** Core: `MAX_ENTRIES + 3` failed results give `dropped == 3` in the snapshot and
the last delta, and the delta for one new entry is an `upsert` smaller than 2 KB. Board:
the errors pane test still shows its first entries and the counters from a snapshot.
**Done when** the 5,000-findings case in the test above runs under 2 s.

### B.4 Retention never runs by itself (high)

- [x] **Where.** `archive_days` and `archive_max_mb` (PLAN 12: 90 days, 2,000 MB) are saved
  by the settings screen and read by nothing. Only `ccboard clean --archive-days
  --archive-max-mb` (`crates/cli/src/queries.rs`) calls `store::archive::clean_archive`.
  `TODO.md` has had this under 3.6 since phase 3.

**Why.** The app is meant to run all day for months (PLAN 1, 15). Every session is copied
into the archive and indexed; without a sweep the archive and the database grow without
bound and the settings the owner sees in the screen do nothing. Found by looking for who
reads them; the owner would find it on the day the disk fills.

**How.** In `Hub::tick`, once an hour (an `Instant` in `Inner`, first run two minutes after
start so startup stays fast), when `cfg.record` is on and the database is open: read
`archive_days` and `archive_max_mb` from the settings (defaults from PLAN 12 when absent;
`0` or negative means "no limit" for that one) and call `clean_archive(dir, Some(db),
days, max_mb, false, now_secs())`. `clean_archive` already skips sessions a recorder holds
and anything updated in the last 24 hours, so the live session is safe. Log what went
(B.1's `tracing::info!`, counts only, never titles). Expose the same through
`Hub::clean_now()` for a test and for the sessions screen later; no new frame now.

**Test.** `tests/hub.rs`: two archived sessions, one with its mtime set 100 days back
(`set_mtime`, an explicit time, never the clock), settings `archive_days = 90`; a tick
with the hub's "now" moved past the hour removes the old one, keeps the other and its
notes. **Done when** an archive over the limit shrinks within an hour of the app starting.

### B.5 Keyboard resize keeps the 120 × 80 px minimum (medium)

- [ ] **Where.** `app/src/layout/tree.ts` `resizeLeaf` clamps shares to 0.1–0.9;
  `Board.tsx` `Divider` clamps a drag by `MIN_LEAF` in pixels. `TODO.md` (found 2026-11-30:
  a pane went down to 80 px wide in Chrome).

**How.** `boardKey` for `resize_*` knows the focused leaf's element (`.leaf[data-path]`)
and its split parent's size on screen: compute `min = MIN_LEAF / parentSize` like
`Divider.move` does and pass it to `resizeLeaf` as the clamp (keep 0.1–0.9 as the fallback
when the element is not on screen, as in tests). **Test.** `tree.test.ts`: `resizeLeaf`
with an explicit `min` of 0.3 clamps there. **Done when** `Ctrl+Alt+←` held down stops at
120 px.

### B.6 `Tailer::paced` holds the whole archive and parses every line twice (medium)

- [ ] **Where.** `crates/core/src/follow/tailer.rs` `paced` reads the file into memory,
  parses each line as `serde_json::Value` to find its `timestamp`, and keeps every line as
  its own `Vec<u8>`; the adapter then parses the same lines again. All of it under the hub's
  lock in `subscribe` → `locate`.

**Why.** For the 220 MB archive of PLAN 15 that is 220 MB of copies plus the parse time
(seconds) during which no client is served, and a second copy of the data the follower's
history already keeps. A replay is rare, so this is medium, not high.

**How.** Keep `(offset, len, ms)` per line instead of the bytes and read the line from the
file when it is due (one `File` kept open); find the time with a cheap scan for
`"timestamp":"` instead of a full JSON parse (`adapter::claude::time` already parses the
value). **Test.** The existing replay tests, plus one that replays a log made of 50,000
fixture lines at speed 0 and asserts the tailer's resident data stays under 10 MB
(`lines.len() * size_of::<(u64, u32, i64)>`). **Done when** a 220 MB archive starts
replaying in under 2 s in `--release`.

### B.7 `history` re-reads the log from the start under the lock (medium)

- [ ] **Where.** `hub.rs` `reread_turn`: when the turn is older than `HISTORY_MAX` events,
  it reads the whole log and parses it from line 1 until the turn is passed. PLAN 2.2 said
  "history on demand with cached turn offsets"; the 2.2 decision chose re-reading.

**How.** Have the follower remember the byte offset at which each turn started (a
`Vec<(u32, u64)>`, pushed when the adapter's `turns` grows during `poll`); `reread_turn`
then seeks to that offset with a fresh adapter and parses one turn. The adapter needs the
state of its `pending_calls` only inside the turn, so a fresh adapter per turn is right
(tool results pair within the turn; a result for an earlier turn's call is already a
`Skipped("orphan-result")` case the panes do not need). **Test.** `tests/hub.rs`: a log of
`HISTORY_MAX + 50` events; `history` for turn 1 returns its events and reads fewer bytes
than the file (count with a wrapped reader or a `read` counter on the follower). **Done
when** `[` on turn 1 of a 200 MB log answers in under 200 ms.

### B.8 `ccboard hook --carry-over` parses the whole previous log (medium)

- [ ] **Where.** `crates/cli/src/hook.rs` `carry_over` reads and parses the previous
  session's full log to find its last `TodoUpdate`. PLAN 7.8: the hook must finish in under
  50 ms (Claude Code waits with a 5 s timeout; the opt-in flag is the only path affected).

**How.** Read the last 1 MB of the file (`end_offset`'s way), split into lines and feed
them to a fresh adapter; a `TodoUpdate` is a whole line, so the last one in the tail is the
last one in the file. Fall back to the whole file only when the tail has none and the file
is under 8 MB. **Test.** `cli.rs`: a 20 MB generated log with a to-do update near the end
carries over in under 50 ms. **Done when** that test passes in `--release`.

### B.9 A socket that never says hello is held forever (low)

- [ ] **Where.** `crates/serve/src/routes.rs` `session()` awaits the first frame with no
  timeout; the hub's 60 s silence rule starts only after `connect()`.

**How.** `tokio::time::timeout(Duration::from_secs(10), socket.recv())`; on timeout close
with 4408 ("hello timeout") and return. **Test.** `tests/server.rs`: a socket that sends
nothing is closed by the server (use a 1 s timeout in the test through a constant). Local
only, so low.

### B.10 The `shell notify` action lets any client post arbitrary text (low)

- [ ] **Where.** `requests.rs` `shell()` accepts `{"action": "notify", "args": {title,
  body}}` and shows it; the board never sends it (grep), and the notifications' rule is
  "the state and the pane name, never the content" (PLAN 3.7).

**How.** Remove the `notify` action (and the row in PROTOCOL.md's `shell` description);
notifications are the hub's alone (`protocol/notify.rs`). Keep `open_url`, `save`, `page`.
**Test.** `tests/hub.rs`: `shell notify` gets `bad_shell`. One Decisions-log line (Appendix
B lists `notify` among the shell actions; say why it went).

### B.11 Two live entries fight over the tray (low)

- [ ] **Where.** `hub.rs` `send_status` sets the tray for every live entry: the app's `any`
  entry and a browser tab's `project:` entry (or two projects) each push their state.

**How.** The tray shows the newest live session: the hub keeps the key of the entry whose
session file is newest (`Locator`'s `any` order) and only that entry sets the tray. **Test.**
Two subscriptions to two sessions; the tray gets the newer one's state only.

### B.12 The replay-speed test is opt-in and nothing runs it (low)

- [ ] **Where.** `crates/core/tests/follower.rs` `replay_of_a_220_mb_log` is `#[ignore]`
  (release only). `TODO.md` asks to run it by hand after adapter, watcher or state changes.

**How.** Add a `make bench` target that runs it (`cargo test --release -p ccboard-core --
--ignored replay_of_a_220_mb_log`) and a CI job on `macos-latest` that runs `make bench`
when a push touches `crates/core/src/{adapter,follow,state,watch}` (0.2 is set aside until
the owner has a GitHub origin; write the job now so it is ready). Also run B.6 and B.7's
numbers there.

### B.13 Test noise: jsdom has no canvas (low)

- [ ] `pnpm -C app test` prints "Not implemented: HTMLCanvasElement.prototype.getContext"
  eighteen times (cost, system, plot and the games draw on a canvas). Stub it in the vitest
  setup (`HTMLCanvasElement.prototype.getContext = () => null` with a type cast) so a real
  failure is visible in the output.

### B.14 Small things seen while reading (do with the step they belong to)

- [ ] `panes.rs` `csp`: `script-src 'self' 'unsafe-inline'` is needed for inline handlers
  in simple panes; say so in `docs/USER_PANES.md` ("what the page may do") so a pane author
  knows inline scripts are allowed and remote ones are not.
- [ ] `routes.rs` `pane_file` sets `Access-Control-Allow-Origin: *` and needs no token: only
  pane code is ever served there. Add one sentence to `docs/SECURITY.md` and a comment in the
  route: nothing from a session may ever be served under `/panes/`.
- [ ] `Shell.tsx` `onKey` skips `INPUT`, `TEXTAREA`, `SELECT` but not `contentEditable`
  elements; the notes editor is a textarea today, so this is a note for whoever changes it.
- [ ] `hub.rs` `subscribe` → `locate` catches up on a whole log under the hub lock (by
  design: PLAN 1.5's 2 s budget). B.6 and B.7 are the two places where that lock is held
  longer than the budget; after them, measure `make measure` with a 200 MB log once.
- [ ] `state/questions.rs` (found while doing B.3): `risks` holds every danger finding whose
  call has no result yet, uncapped, and the slice is sent whole (`set`) on each change. A
  result or the next prompt clears them, so in a real log it stays small; but 5,000 danger
  findings for calls that never finish took 41 s through `State` (that, not the errors
  slice, was most of TODO.md's "59 s"). Cap `risks` at 50 (the newest) and test that case
  under 1 s.
- [ ] `apply.ts`: `taskOutput` is keyed by task id and never pruned; bounded by the tasks of
  one session, so fine, but clear it on `session{switched}` like the slices.
- [x] `CLAUDE.md` "Rules that are never broken": "a test never depends on a file's mtime
  or on the calendar" (the retention test, section A). Added by the review with the owner's
  agreement, 2026-11-30, with a pointer to this file in "Session start".

### B.15 The web page pane in the desktop app (the owner, 2026-11-30)

Found by the owner while checking 4.3 in the built app. A YouTube page plays, but:

- [ ] **a. Clicking the page takes the board's keys away.** The page is a native child
  webview over the pane (`app/src-tauri/src/shell.rs` `page_on_main`). A click inside it
  gives that webview the keyboard focus, so `z`, `Ctrl+p`, `Alt+arrows` and every board key
  go to the page, and the board does not learn the pane was clicked (no focus ring, no
  zoom). Only a click on the title row reaches the board. **How:** in the pane's own bar
  (`panes/page/index.tsx` `.page-bar`, board HTML above the webview) add two buttons: zoom
  and back from zoom (a new `PaneProps.toggleZoom()` that calls the leaf's existing
  double-click handler; PaneProps already has `zoomed`), and "close page" (see b). A
  `mousedown` on the bar focuses the leaf like a click anywhere else. Help (rule 13, once
  9.1 exists) says: "a click inside the page sends your keys to the page; use the pane's
  bar or its title". Test: `page.test.tsx` the zoom button toggles zoom and focuses the
  leaf. **Done when** the owner zooms and un-zooms the page pane without the title row.
- [ ] **b. No way to clear the page.** Once an address is set it stays (it is saved in the
  leaf's `args`). Add a "✕" button in the bar that clears `args.url` (the webview closes:
  `useNativePage` sends `close` when `url` is empty) and focuses the address field. Also
  check with the owner that the address field is visible while zoomed (it is board HTML
  above `.page-slot`; the owner reported "no way to add a new url", which may be (a): the
  keys went to the page, and a click on the field may have been taken for the page's).
  Test: the ✕ empties the address and sends `close`.
- [ ] **c. The board freezes for a few seconds, several times.** Not confirmed, two likely
  causes to measure first (debug log with `CCBOARD_DEBUG=1`, Activity Monitor): (1) the
  pane's `tileThreshold` (260 × 160) switches it between tile and full when it is zoomed
  and un-zoomed or the window is resized; the tile has no webview, so each switch closes
  the webview and the next full view creates a new one and loads the whole page again
  (YouTube takes seconds and runs on the app's main thread for its layout); (2)
  `useNativePage` sends a `show` frame for every ResizeObserver callback while a divider or
  the window moves, each a main-thread call; (3) memory: the owner's feeling is that the
  video "asks for too much memory". The page's own content process holds YouTube (several
  hundred MB) on an 8 GB M1 Air next to Claude Code and a browser; under memory pressure
  macOS compresses and swaps and every process stalls, the board included. The other panes'
  data does not wait on the video (the hub has its own thread, the board its own content
  process); only the main thread and the memory are shared. Check with Activity Monitor's
  Memory Pressure graph during a freeze, and note the page process's memory. **How:** add a `debug!` line per `page` op in
  `AppShell::page` with the op and a monotonic time, reproduce with the owner, and read
  which op precedes each freeze. If it is (1), keep the webview across the tile/full switch
  (hide it in tile mode instead of closing it; close only when the leaf is hidden or gone,
  which is what PLAN 3.5 asks). If it is (2), coalesce `show` to one per animation frame.
  If it is (3), nothing in ccboard can make the page smaller; say so in help (a video pane
  costs what a browser tab costs) and make sure it is unloaded whenever it is not shown.
  **Done when** zooming the page pane in and out three times while a video plays freezes
  nothing for more than a frame or two.
- [ ] **d. YouTube's `/embed/` addresses fail** with "video player configuration error"
  (YouTube error 153): since 2025 YouTube refuses an embedded player without an HTTP
  Referer naming the embedding site, and the pane opens the embed address on its own. The
  watch page (`https://www.youtube.com/watch?v=<id>` or `youtu.be/<id>`) plays. **How:**
  `pageUrl()` turns `youtube.com/embed/<id>` into `youtube.com/watch?v=<id>`; PLAN 4.3's
  done-when becomes "a YouTube page plays" with a Decisions-log line saying why. Test:
  `pageUrl` maps an embed address and leaves others alone.

### B.16 The pane menu lists views by their id (the owner, 2026-11-30)

- [ ] `shell/PaneMenu.tsx` labels each view with its id and takes the line under it from
  `VIEW_HELP`, which has no entry for `page`, `runner`, `snake` and `plot`: the owner looked
  for "Web page" and found only `page`, described as "your pane: Web page" (as if a user
  pane). **How:** the label is the manifest's `title` (typing filters on the title and the
  id); add `VIEW_HELP` lines for the four (page: "a web page, for docs or a video; unloaded
  while hidden"; runner and snake: "a game for while Claude works"; plot: "one series per
  turn: tokens, cost, duration, context"); a test checks every registered built-in pane has
  a `VIEW_HELP` line. TODO.md's 5.1 instructions already say "Runner"; they then match.

### B.18 Progress notes in the commands pane: too long, and no way to hide them (the owner, 2026-11-30)

- [ ] **Where.** `app/src/panes/commands/data.ts` `notesBefore`, `Full.tsx` (the `.note`
  line above a call). Appendix D puts "progress notes above the commands they introduce"
  in the commands pane, ported from `ref:src/ccview/ui/commands.py` (`NoteLine(e,
  max_lines=2)`). The owner expected commands only and read the notes as "thinking
  messages" (they are non-final `AssistantText`, not `Thinking`).

**What is wrong.** (1) The reference cut a note to 2 lines; here the whole note is shown,
so a long one pushes the commands apart. (2) `notesBefore` keeps only the first note before
each call and drops later ones (the reference showed each note in order). (3) It scans
every event and does a `find` over the calls for each note on every render: O(notes ×
calls) on a 5,000-call session. (4) Nothing hides them.

**How.** The pane key `notes_toggle` (`n`) gets `panes: ["messages", "commands"]` (pane keys
clash per pane, so no clash); in commands it hides or shows the notes, **hidden by
default** (owner, 2026-11-30: "I thought this was only for the commands"); the choice is
kept in the leaf's `args` like the diff view's, and the header says "notes shown · n hides
them" while on. Each note is cut to 2 lines with "…" (Enter on the call below expands it
with the call). `notesBefore` walks the notes and the sorted call seqs once (two pointers)
and keeps every note in order, joined by a newline, for the call that follows; memoize it
on the events array, not on each render. One Decisions-log line: notes hidden by default in
commands, unlike Appendix D, by the owner's choice. Help (once 9.1 exists): the commands
section says what `n` does there.

**Test.** `commands.test.tsx`: from the fixture, no `.note` by default; after `n`, the note
before a call shows, at most 2 lines; two notes before one call both show; a 5,000-call,
5,000-note store renders the notes map in under 50 ms.

---

## C. The order for today (2026-11-30, agreed with the owner)

1. The engineer does B.1, B.2, B.3 and B.4, one commit each, then **stops and says so**:
   the owner wants to build and use the app before the rest of the list.
2. The owner runs the real-logs test once (only the owner can; it prints counts only):
   `CCBOARD_REAL_LOGS=1 cargo test -p ccboard-core --test real_logs`. A non-zero skipped
   count means the log format drifted: that goes before anything else (PLAN 16, first row).
3. The owner runs `make build`, starts the app with `CCBOARD_DEBUG=1` in the environment,
   and uses it on a real session for the afternoon. That covers the open checks for 4.1,
   4.2, 4.3, 5.1 and 8.2 in one sitting (the lists are in `TODO.md`); after B.1 anything odd
   leaves `<app dir>/debug.log` to hand back.
4. Then B.5 onwards, in order, then phase 9 of `PLAN.md` (the owner's features, added
   2026-11-30). Not now: the strip's rows for several sessions (3.2), phase 7, the MCP
   command.

---

## D. What this review did not read line by line

The hub, server, access gate, webhook, notifications, shell, Tauri app, user panes, SDK,
examples, store wiring on the board, layout tree, keys, transport, follower, tailer, status
reader, user rules, project reader and task output were read in full. The adapter, the
watchers' rule tables, the SQLite schema and queries, the exporters, the individual pane
views, the pane menu and the three screens were skimmed only: they are ports with the
reference's tests passing, so they are lower risk, but no one has audited them against
`docs/LOG_FORMAT.md` and the reference since they were written. A second review should
take the adapter first, right after the owner runs `CCBOARD_REAL_LOGS=1 cargo test -p
ccboard-core --test real_logs` following a Claude Code update.

---

## E. Already in TODO.md, confirmed open

- 3.2 strip rows for several sessions (needs the hub to report them; B.11 is a first step:
  the hub knows which entry is newest).
- 3.6 the recording and archive-limit settings are stored but nothing reads them
  (`archive_days`, `archive_max_mb` → `clean_archive` on a timer in the hub, once an hour;
  `recording` is read by the app at start only).
- 0.2 CI, 4.4 release, 4.5 all-day measurement, 7.x: with the owner.
