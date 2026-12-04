# Open work

`PLAN.md` is the roadmap. This file is the short status. Priorities: 1 = next.

- [ ] **Next: PLAN section 14, step 0.2 CI** (the first unticked step). CI is green on
  Linux, macOS and Windows on the pull requests from `dev` (#18, #19; Decisions log
  2026-12-04 · 0.2). Left: a test tag `v*` making the four artefacts (`.dmg`, `.AppImage`,
  `.deb`, `.msi`) with `release.yml`; check `tauri-action` v1's inputs first (see "Major
  upgrades waiting"). Then 3.7, 4.3, 4.4, 4.5 and the rest, in order.
- [x] **First push to https://github.com/faburry23/ccboard** (public; remote `origin`).
  Done: `main` is pushed and CI runs (on pull requests from `dev` since 2026-12-04). Left
  for the owner: delete the local branch `backup-before-email-rewrite` once happy.
  The history was rewritten on 2026-12-03 so no commit carries the owner's personal
  address (all 341 now use 144298115+faburry23@users.noreply.github.com); hashes cited in
  commit messages and in these documents were translated to the new commits. The old
  history is kept locally in the branch `backup-before-email-rewrite`: push `main` only,
  and delete that branch once the push is fine. Then look at the first CI run (Actions
  tab); expect red on Linux and Windows and decide whether those jobs are informational.
- [x] **Phase 8b, a BRD item (owner, 2026-12-03): the board renders the default layout, then
  swaps to the saved one.** Shell.tsx renders panes as soon as the page loads and asks for
  the saved layout only when the connection opens (seconds at startup); every default pane
  subscribes and renders for nothing. Render panes only once `layoutRead` is set (or the
  server says there is no saved layout), the strip and an empty board meanwhile; after a
  second or two with no answer, the default. Tests: no pane before the answer; the saved
  layout renders first; the default on no answer. Done 2026-12-04: `layoutWait` (set by
  main.tsx), the default after LAYOUT_WAIT_MS = 2 s or at once on the server's "none".
- [x] **First, before phase 8a: the tray's switches do not reach an open Settings screen**
  (owner's check, 2026-12-03). Unticking Recording in Settings unticks the tray, but
  ticking it in the tray leaves Settings showing the old value until the board reconnects.
  Cause: the board asks for the settings once per connection (`settings_get` in
  Shell.tsx), and the tray writes the database itself (`save_recording`,
  `save_launch_at_login` in tray.rs) without the hub sending a `settings` frame. Launch at
  login has the same gap from the tray. Fix: after a tray change, the hub sends the fresh
  settings to every client; test: a tray-style toggle sends each client a `settings`
  frame with the new value. Done 2026-12-04: the tray writes through `Hub::put_settings`,
  which sends every board the settings (test `a_setting_changed_from_the_tray_reaches_every_board`).
- [x] **The review's fix plan, docs/review/2026-12-02-phases.md: finished 2026-12-04.** Phase 0 is done
  (2026-12-02), phases 1 (git parser, panic profile, notes) and 2 (following a session)
  too, phase 3 (the hub and the protocol: 3a, 3b and 3c, 2026-12-03) and phase 4
  (watchers and state slices, 2026-12-03), phase 5 (the adapter and background agents,
  2026-12-03, from the owner's log survey), phase 6 (store, search and export,
  2026-12-03), phase 7a (the shell path and the release, 2026-12-03), phase 7b (the hook, settings.json
  and the command line, 2026-12-03), phase 8a (find in a pane, 2026-12-04: every pane
  that counts counts its marks, with a test each; tasks, files and tests too), phase 8b
  (frame, store and screens, 2026-12-04, with the owner's startup-layout item), phase 9
  (panes, user panes, SDK and examples, 2026-12-04; STO-D4 was already in USER_PANES.md
  and panes.rs) and phase 10 (the plan and the project documents, 2026-12-04; DOC-5 was
  done in 7b, DOC-16's keys part in 8b as BRD-27).
  What the phases left open, by id:
  Phase 8b left open: the "── new ──" divider goes as soon as a pane follows, not once it
  has also scrolled off the top (additions 4; BRD-11: the hook has no scroll position).
  One session per phase.
  Phase 6 left open: the sessions screen's filter (`sessions()`, `LIKE '%query%'`)
  still takes `_` and `%` as wildcards (STO-15; the session was told not to touch
  sessions()); the day view uses one UTC offset for the year (STO-13, Decisions log).
  Phase 5 left unverified: `<bash-stderr>` alone and `<local-command-stderr>` were not
  in the owner's logs (LOG_FORMAT §4 says so); sidechain prompts are tested with
  made-up lines only.
  PRO-6's two leftovers from phase 3 (the project listing and history's reread of an
  old turn) run off the hub's lock since 7a. `make bench` after phase 3: greet 1.28 s,
  paced 1.24 s, turn-1
  history 0.15 ms, replay 0.34 / 1.12 s; 9.7 still fails as before (+699 MB; +678 and
  +695 MB at the commit before phase 3, same machine, same hour).

## Done: the lead's review of 2026-11-30 (`review.md`)
- [x] Section B, every item, one commit each (B.1–B.4, B.17, B.5 earlier; B.6–B.16 and B.18
  on 2026-11-30 afternoon). The owner's checks for B.15 are below.

## Owner checks left by the unattended run of 2026-11-30 (built and tested; only you can check these)
- [ ] B.15a: in the app (`make build`), zoom and un-zoom the web page pane with the ⤢ / ⤡
  button in its bar, without touching the title row.
- [ ] B.15b: in the app, ✕ in the page pane's bar closes the page; the address field is
  there while zoomed; type a new address.
- [ ] B.15c: start the app with `CCBOARD_DEBUG=1`, play a video in the page pane, zoom in and
  out three times and drag a divider. Nothing should freeze for more than a frame or two.
- [ ] B.17: with Claude Code in auto mode, have it run `rm -rf ~/ccboard-check-does-not-exist`
  (no prompt): the app shows the "ccboard found something" notification, not only the
  errors pane's ☠ (review.md B.17's done-when; ticked there, never asked here).
  If something still does: `debug.log` has a "page op asked" / "page op done" line per op
  with `waited_ms` and `took_ms`; send the lines around the freeze, and note Activity
  Monitor's Memory Pressure graph and the page process's memory at that moment.

- [ ] 9.1: in the app (`make build`): every menu bar item does something visible (Settings…,
  Export…, Sessions…, Zoom pane, Pane menu…, Follow all, each layout, theme and density;
  About shows the version; Close Window hides to the tray); `?` and Help → ccboard Help open
  the help screen, Help → Keys opens it at the keys table; Help → Open data folder opens
  Finder there; Help → Open debug log opens `debug.log` (started with `CCBOARD_DEBUG=1`),
  or says there is none yet.
- [ ] 9.2: in the app, with "Remind me after Claude waited" at 1 minute and the window
  hidden: one "Claude is waiting for you" after your turn has lasted a minute, not again
  until the next wait; the tray menu's first line while Claude works ("WORKING · 1m20s ·
  <folder> · turn N") and its second line on a question or an approval; with quiet hours
  around now, a finished turn waits and comes back as "While you were away…" when they end;
  a session where Claude retried a failing command three times shows "↻ loop" in errors
  and on the command.
- [ ] 9.3: on your archive: S, search for a word you typed last week, Enter on a hit: the
  replay opens with that turn selected in every pane, "back to live" returns; S with kind
  "prompts" and no words lists your newest prompts. The approvals pane (Ctrl+p → Change
  pane to… → Approvals) lists a rule you recognise after you approved a command by hand
  (approvals are recorded from now on). The sessions screen's squares show your days in
  local time (a session started late in the evening lands on its own day); a click filters
  the table. Select a turn, e, "Only turn N": the file opens in a Markdown viewer with that
  turn only.
- [ ] 9.4: the agents pane (Ctrl+p → Change pane to… → Agents) shows an Agent call from
  one of your sessions; Settings → Open in editor → VS Code, then Ctrl+o on a change in
  the diffs pane opens VS Code at that line; v in the diffs pane shows a real diff side by
  side; Ctrl+y (or View → Copy board as text) and paste in a chat: it reads well.
- [ ] 9.5: on a log with a line ccboard does not know, the errors pane's "log format" entry
  → shapes shows keys and types you could paste into docs/LOG_FORMAT.md ("copy for
  docs/LOG_FORMAT.md"); after the next Claude Code update, run
  `CCBOARD_REAL_LOGS=1 cargo test -p ccboard-core --test real_logs -- --nocapture` (it now
  prints the shapes, keys and types only). `ccboard config export ~/Desktop/c.json`, then
  `CCBOARD_DIR=/tmp/fresh ccboard config import ~/Desktop/c.json`: your settings and
  layouts arrive.

## Phase 9 (PLAN section 14)
- [x] 9.1 → 9.5, every lettered part, one commit each (2026-11-30); the help screen shows
  each. Deferred by the owner: budget alerts, compaction warning, cost outliers.
- [x] Verified 2026-12-02 (review phase 0): `make fmt`, `make lint && make test` green
  after fixes (BRD-1, PAN-2, DOC-3, rustfmt, clippy, export test, commands fold test);
  `make build` and the bundled `ccboard --version` run. `make bench` failed 9.7 then (fixed 2026-12-03, below).
- [x] 9.9 Find in a pane: 9.9a marks (d286d8c), 9.9b counter and stepping (3920ffe).
  Owner: the 9.9 Done-when on the Mac (zoomed messages and commands).
- [x] 9.6 The hook from the app: 9.6a core (ac85fe4), 9.6b sidecar (531779a), 9.6c Help
  menu item (82fb937). Owner: the 9.6 Done-when from `/Applications`.
- [x] 9.7 A lighter first page: 9.7a byte bound (c4a0138), 9.7b first page and `before`
  (93277ca), 9.7c budget row and bench test (8be897d); over budget until 2026-12-03: the
  `calls` slice cuts its lines (93aabcb), the catch-up streams (d41589a), mimalloc in the
  two programs and the budget at 250 MB (docs/MEASURE.md 9.7). Owner: open the longest
  archived session; Activity Monitor's peak for `ccboard-app` under 250 MB above idle.
- [x] 9.8 Panes that fit their size: 9.8a size and fit (4b29cec), 9.8b gauges and
  sparklines fill (5e9a87e), 9.8c priorities and "…" (b01620a). Owner: cost smallest and
  zoomed, system zoomed, no pane spills on the iPad screen.
- [ ] 9.13 Tester kit (built 2026-12-02 evening, not run): after the verification pass,
  `make tester`; Help → Debug log ticks, a restart writes debug.log; unzip the kit on a Mac
  without Rust (or a fresh user) and double-click both `.command` files. Then send the zip
  to the tester with TESTER.md's four steps.

- [ ] Deferred by the owner, written up 2026-12-02 (PLAN 9.10 to 9.12; build only when the
  owner schedules them): 9.10 budget alerts (daily and weekly USD limits, one notice each,
  the spend in Settings), 9.11 compaction warning (one notice at 85 % of the context),
  9.12 turn-cost outliers (a mark in turns, recap and cost).

## Report of the unattended run (2026-11-30 afternoon)

Every box in review.md section B and in PLAN phase 9 is ticked; nothing is blocked.
`make lint && make test` exit 0 on the last commit. "Owner" means built and tested here,
with a check only you can make (the list above, under "Owner checks left by the
unattended run").

| Item | Commit | Status |
|---|---|---|
| B.6 paced replay keeps offsets | 611a173 | done |
| B.7 history from the turn's offset | 0504e33 | done |
| B.8 carry-over parses only to-do lines | 1b42e99 | done |
| B.9 hello timeout | c560835 | done |
| B.10 shell notify removed | cf0c8a2 | done |
| B.11 newest live session owns the tray | 4e6cf40 | done |
| B.12 make bench, CI job ready | b938ed2 | done (the CI job runs once 0.2 has an origin) |
| B.13 canvas stub in tests | ffb6b3e | done |
| B.14 pane policy in USER_PANES.md | 316b032 | done |
| B.14 tokenless /panes/ in SECURITY.md | 6483c2b | done |
| B.14 keys skip editable elements | 13549b4 | done |
| B.14 measure a 228 MB first subscription | bd12271 | done (701 MB peak RSS during catch-up, docs/MEASURE.md) |
| B.14 questions risks capped at 50 | 5584704 | done |
| B.14 taskOutput cleared on a switch | 505e60d | done |
| B.15a page pane zoom button | 24fe6b7 | owner |
| B.15b page pane ✕ | 31e5c3f | owner |
| B.15c page webview kept across zoom, show per frame, op log | 7029f88 | owner (the freeze needs your Mac) |
| B.15d YouTube embed → watch page | 8d9c89f | done |
| B.16 pane menu by title | ac2786d | done |
| B.18 notes out of commands | 1046948 | done |
| 9.1 menu bar and help screen | baad088 | owner |
| 9.2a idle reminder | 4f04bb1 | owner |
| 9.2b background task finished | 27e4722 | done |
| 9.2c tray quick glance | 21d6627 | owner |
| 9.2d do-not-disturb | d15a031 | owner |
| 9.2e loop detector | 51e41c3 | owner |
| 9.3a search screen | 4e6f185 | owner |
| 9.3b approvals pane | c21c915 | owner |
| 9.3c day view | 2af9600 | owner |
| 9.3d export one turn | 75df815 | owner |
| 9.4a agents pane | 53feb80 | owner |
| 9.4b open in editor | 7e754fa | owner |
| 9.4c side-by-side diffs | fe8b350 | owner |
| 9.4d copy board as text | 9988017 | owner |
| 9.5a drift report | fc874e6 | owner |
| 9.5b settings and layouts as a file | 7239e8d | owner |

Decided where the plan did not say (each has its Decisions-log line in PLAN 18 unless noted):
- B.8: the carry-over reads every line that can make a to-do list (two regex scans), not the
  last 1 MB the review proposed: the task tools build the list from every create, so a
  tail would lose items.
- B.15c: the page pane's webview id lives in the leaf's args and survives the tile/full
  switch; a close waits one tick.
- B.15d: YouTube embed addresses open as watch pages; 4.3's done-when now says "a YouTube
  page plays".
- 9.1: `#screen/help/<section>` added to the hash grammar (Help → Keys); no accelerators in
  the menu bar.
- 9.2b: the plan named tasks.jsonl for the test; it holds task-tool to-dos, so the test
  uses mixed.jsonl and web.jsonl (in the commit message only).
- 9.3b: hand approvals were never recorded (record_approval had no caller); the hub now
  records one when a permission prompt's Bash call gets a result without a denial.
- 9.4a: subagent calls are counted by when they ran (events have no agent id).
- One commit (9.3a) was first made with a failing frames test and amended before anything
  else; the history has only the green one.

## Waiting for the owner (nothing here blocks the next phase; keep working)
- [ ] PLAN 3.7: the server's numbers are in docs/MEASURE.md (0.2 % CPU, 15 MB while Claude
  worked). Missing: the Chrome tab's CPU while Claude works (Chrome's task manager).
- [ ] PLAN 0.2 CI: needs a GitHub repository as `origin` (set aside by the owner for now).
- [ ] Confirm the name `ccboard` and the licence (MIT by default; set aside by the owner for now).

## Checked by the owner on 2026-11-28
- [x] 1.10: `ccboard status --short` gave YOUR TURN (exit 1) and WORKING (exit 0) on a live
  session; `ccboard grep cat` found a prompt, a command and an answer in a session ccboard
  recorded.
- [x] 1.11: the letter-count query returned one row per answered turn on that session.
- [x] 3.1: the board followed a live Claude Code session in Chrome.
- [x] 3.2: the board idle in an Incognito tab: 0 % CPU, 59 MB in Chrome's task manager.

## From additions.md (owner's answers of 2026-11-29; do these before 4.2)
- [x] Selection and zoom (additions 1.1–1.3, 1.5): no click-zoom; `seq`/`src` in selections;
  each pane's landing rule; `g`; the notices; the 1.5 s flash. Checked in Chrome.
- [x] Tiles follow the selection, and a click in a tile selects (additions 1.4). Checked in Chrome.
- [x] History on demand (additions 3) in messages: an older turn loaded and shown detached, the
  bar, back to live on End/f/click; "older entries not shown" when the event ring dropped turns.
- [x] History on demand in the other timeline panes: owner, 2026-11-29: keep the 5,000-entry
  limit and say so (additions.md 9.2).
- [x] Following details (additions 4): filter keeps a pane paused; the divider also when the
  window is in the background; strip shows "⏸ N panes paused · f". (Scrolling to the bottom
  already followed again.)
- [x] Bookmarks carry `seq` and a label (additions 5).
- [x] Replay `space` (additions 6), the replay bar's states. (Notices and copy feedback: done.)
- [x] Tasks live output (additions 6; owner accepted): `task_output` frame, 40 lines / 256 KB,
  only while expanded and visible; section 11 line.
- [x] 4.2 notifications per additions 2.2 (option a; none while the window is visible and
  focused; one per call id or question; state and pane name only). Built; the owner's check
  is under 4.2 below.
- [x] Additions 6: the pane menu (`Ctrl+p`: add, change to, move, close, zoom, save/load/reset
  layout, keys) and close pane (`Ctrl+w`), as the reference has them. Owner, 2026-11-29. Checked
  in Chrome; not in the app.
- [x] Turn rules in commands (missing) and diffs (too faint), as the reference's TurnRule: "turn N ·
  prompt", sticky while scrolling, a click selects the turn. The selected entry is visible in dark
  and light (owner, 2026-11-29: "almost invisible").
- [x] "Expand all / collapse all" button above the commands and diffs lists (owner, 2026-11-29).
- Owner decisions of 2026-11-29 evening are in additions.md section 9; build them in this
  order, one commit each:
- [x] 9.1 List panes show their full view at any size (no tile); state panes keep their tile.
- [x] 9.2 Slice panes: the 5,000-entry limit stays; "N older entries not shown" line; a jump to
  an older turn says so. (Closes the history-on-demand question above.)
- [x] 9.3 Keyboard resize `Ctrl+Alt+arrows`, 5 % a step, fixed keys.
- [x] 9.4 Right-click on a pane title opens the pane menu for that pane.
- [x] 9.5 Claims do not notify: PLAN 3.7 wording, Decisions-log line (no code).
- [x] 9.6 Presets stay rows-first; write the "build from the middle" guidance in PARITY and the
  menu's help (no code).
- [x] `docs/LOG_FORMAT.md` line 311: dropped "the iPad monitor a note in the title".
- Other devices (7.1): set aside by the owner, 2026-11-29. Nothing to build.

## Gaps found by the audit of 2026-11-28 (not yet fixed)
- [x] 3.2: the strip shows one session; several sessions as rows need the hub to report them.
  Done 2026-12-02 (not yet run, see 9.6 → 9.9): the hub sends a `live` frame with every
  running session; the strip shows a row each when there are several; a click follows one.
- [x] Core: the findings slice is not capped (the other list slices keep 5,000) and keys its
  entries by index. Now capped like calls and diffs, keyed by its number in the session.
- [x] Core: the errors slice is sent whole ("set") on every new entry, so a session with
  thousands of failed commands sends ever-larger frames (found 2026-11-29: 5,000 findings
  through `State` took 59 s in a test). Make it a keyed list like calls. Done 2026-11-30
  (review.md B.3): 5,003 findings through `State`, each call with its result, take well
  under 1 s; each new entry is one upsert. Without results the questions slice is still
  slow (review.md B.14).
- [x] Core: an inferred status (no live file) has no `since`, so the strip shows no time.
  Now the log's modification time when the state began.
- [x] The replay-speed test is opt-in (`--ignored`, release); a slowdown can land unnoticed.
  Now `make bench` runs it (and B.6, B.7's timings), and `.github/workflows/bench.yml` runs
  that on macOS when the adapter, follower, state or watchers change, once CI has an origin.

- [x] Test gap (found 2026-11-30, fixed the same day): `notifications_once_per_event_with_no_session_content` in
  crates/core/tests/hub.rs checks "notify.finished is off" by going busy → idle in the same
  turn, which sends no second "finished" anyway (one per turn), so it would pass with the
  setting ignored. Needs a new turn before that check.

- [x] Keyboard resize (9.3) keeps shares between 0.1 and 0.9 but not the 120 × 80 px minimum a
  divider drag keeps: in Chrome a pane went down to 80 px wide (found 2026-11-30; fixed the same day, review.md B.5).
- [x] Test gap (found by the review 2026-11-30, fixed): `retention_removes_only_what_it_should`
  read a fixture copy's mtime (kept by `fs::copy` on macOS) as its age and failed once the
  fixtures were a day old. Tests never depend on a file's mtime or the calendar from here on.

## Next: the rest of phase 3 (PLAN section 14)
- [x] 3.5 history: a row shows that change's diff inline (additions 1.3), from the archived log.
- [x] 3.6: the recording and archive-limit settings are stored but nothing reads them yet (the
  server takes `--no-record`, `ccboard clean` its own flags); notifications and launch at login
  act in phase 4. The archive limits: applied by the hub once an hour since review.md B.4
  (2026-11-30). The `recording` setting acts at once from the settings screen, the tray
  follows, and `ccboard serve` starts with it (2026-12-02; not yet run, see 9.6 → 9.9).
- [ ] 3.7: parity done (docs/PARITY.md); the measurement is above, with the owner.

## Phase 4: the desktop app (PLAN section 14; section 10)
- [x] 4.1 Window, server, tray (M). Checked by the owner 2026-11-30: the window closes to the
  tray and the tray reopens it; the icon blue while working, green when done; Sessions… lists
  every session. Do: section 10 items 1, 2, 3, 5: the app starts the
  ccboard-serve server in a thread on 127.0.0.1:0 with a random 32-byte token; opens its window
  on `http://127.0.0.1:<port>/?token=<token>`; tray icon and menu (Open board, Sessions,
  Recording on/off, Launch at login, Quit), the icon follows the state through
  `Shell::set_tray_state`; window position and size remembered, one instance only, launch at
  login (off by default). Test: a Rust unit test for the token and URL building; manual checks
  in the commit body. Done when: the app opens the board from its own server; closing the
  window keeps the tray; the tray icon changes within 1 s of Claude's state changing (owner).
  Built and committed (e68b7b7); left for the owner: `make dev` (or `pnpm -C app tauri dev`),
  then: the window shows the board; closing it leaves the tray icon; a click on the icon brings
  it back; the icon turns blue while Claude works and green on your turn within about a second;
  Sessions… opens the sessions screen; Recording and Launch at login tick and untick.
- [x] 4.2 Shell: notifications, open URL, save (S). Checked by the owner 2026-11-30 in the built
  app: approval, question, finished, and a finding (with a prompt) all notify; none while the
  board is in front. A finding without a prompt did not (review.md B.17). Do: `TauriShell`; the four notifications
  with their settings; clicking one brings the board to the front on that session. Test: the
  payload builder never includes session content (unit test); manual run. Done when: all four
  notifications work on the owner's Mac (owner).
  Built and committed; left for the owner: `make dev`, then hide or leave the window behind
  another app and, in a Claude Code session: (1) a command that needs approval → "Claude needs
  your approval"; (2) a question from Claude → "Claude asks a question"; (3) Claude finishes →
  "Claude finished"; (4) a dangerous command (for example `rm -rf` outside the project) →
  "Needs approval · a dangerous command" or, without a prompt, "ccboard found something".
  None while the board window is in front. macOS asks once to allow notifications. Also: a
  click on a notification brings the app forward (does it show a window hidden in the tray?);
  a link in the web pane opens the system browser; an export (`e`) opens a save dialog.
  Owner, 2026-11-29: the built app (`make build`) posts them; `make dev` posts none, because the
  plugin sends as Terminal.app in a dev build (tauri-plugin-notification 2.8.1, desktop.rs:520).
  Seen so far: "Claude finished" arrives in Notification Center.
- [ ] 4.3 Web panes (M; spike first, 2 hours: can a child webview be placed over a leaf and
  follow resizes on macOS with Tauri 2's `unstable` feature?). Do: on yes, a child webview
  shown and hidden with its leaf; on no, an always-on-top window and a Decisions-log line. URL
  field, back, reload, open in system browser. Done when: a YouTube page plays (an embed
  address opens as its watch page, B.15d); hiding the
  pane frees its memory (Activity Monitor numbers noted; owner).
- [ ] 4.4 Release build and updater (M). Do: release.yml builds the .dmg on a tag; unsigned until
  the owner provides secrets, README says how to open it the first time; updater against
  GitHub releases. Done when: a tag builds a .dmg that opens on the owner's Mac (needs GitHub,
  set aside by the owner for now).
  Found 2026-12-01: the `.app` alone has no hook; step 9.6 (PLAN, phase 9) adds the
  command to the bundle and a Help → Install hook… item. Build it before the release.
- [ ] 4.5 All-day measurement (S). Do: eight hours on the owner's side monitor on a working day,
  `make measure` every 30 s. Done when: numbers in docs/MEASURE.md meet section 15 and memory
  grew less than 20 % (owner).
  Run started by the owner 2026-12-02 on top of 599bc0a (`--find --seconds 28800 --interval 30
  --log ~/Desktop/measure.csv`). The WebKit helper (Activity Monitor, 127.0.0.1:49553) used
  64 MB at the start; the sampler does not see it, so note its end value by hand.

## Major upgrades waiting (from Dependabot's first run, 2026-12-03)
`.github/dependabot.yml` skips major versions; this is the list of the ones it offered (PRs
closed). Security fixes still come as PRs even when they need a major. Each is a step of its
own: read the changelog, upgrade, `make lint && make test`, check the board by hand.
- [ ] **notify 7 → 9** (core, the file watcher; 3 files). Worth it: the watcher is central and
  two majors behind. Medium: check the event kinds and the poll fallback.
- [ ] **React 18 → 19 with react-markdown 9 → 10 and @types/react** (app). Worth it, not
  urgent: 18 still gets fixes. The largest one: every pane, then a check of the board by hand.
- [ ] **eslint-plugin-react-hooks 5 → 7** (app). Worth it, low risk (lint only): adds the
  React Compiler rules, so expect new warnings to work through. After React 19.
- [ ] **@vitejs/plugin-react 4 → 5** (app). With a Vite 6 → 7 upgrade, which it expects.
- [ ] **vitest 4 → 5 and jsdom 25 → 31** (app and SDK together). Test-only; do with or after
  React 19, whose testing-library needs a newer jsdom anyway.
- [ ] **TypeScript 5.9 → 7** (app and SDK together; the new native compiler). Wait until
  typescript-eslint supports it.
- [ ] **tokio-tungstenite 0.27 → 0.29** (serve, the WebSocket; 2 files). Low priority; keep it
  on the tungstenite version axum uses.
- [ ] **similar 2 → 3** (core, diffs; 2 files). Low value unless a fix in it matters.
- [ ] **getrandom 0.3 → 0.4** (serve, the token; 1 call). Trivial; any time.
- Not wanted: **@types/node 22 → 26** in the SDK: the types follow the Node it runs on (22).
- In PR #4 (merged with the actions): **tauri-action 0 → 1** in `release.yml`. Check its
  inputs against v1 before the next release tag; that workflow runs only on a tag.

## Later phases (added to this list phase by phase, as the owner asked)
- Phase 5, active panes:
  - [ ] 5.1 Games: runner and snake built (2026-11-30). In Chrome the runner held 60 fps (worst
    frame 18 ms). Left for the owner: 60 fps in the desktop app
    (focus a Runner or Snake pane: Ctrl+p → Change pane to…), and keys stay in the game.
  - [x] 5.2 Plot pane (checked in Chrome).
- Phase 6, alerts: [x] 6.1 user rules (`<app dir>/rules.toml`, format in the Decisions log) · [x] 6.2 webhook (settings → Webhook URL).
- Phase 7, other devices and systems: 7.1 browser on another device · 7.2 Linux · 7.3 Windows.
- Phase 8, user panes: [x] 8.1 package and sandbox (docs/USER_PANES.md)
  - [ ] 8.2 SDK and dev loop: built (sdk/pane-sdk, `ccboard pane dev`, the tutorial in
    docs/USER_PANES.md). Left for the owner: build a pane from the tutorial without reading
    the app's code.
  - [x] 8.3 example panes (`make examples`, then `ccboard panes install examples/panes/<name>`).

## Done at setup (2026-11-28, by the lead)
- [x] Repository created; `PLAN.md`, `CLAUDE.md`, `.claude/settings.json`, `.gitignore`,
  `rust-toolchain.toml`, `docs/LOG_FORMAT.md`, `tests/fixtures/` in place.
- [x] Toolchain checked: Rust 1.100, Node 22, pnpm 9, cargo-deny, Xcode CLT.
