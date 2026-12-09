# Open work

The one place where status lives: every open item is here, and only here, with a checkbox.
Detail lives in the file an item links to; when an item is done, tick it (or delete it) in
the same commit. What each document is for: CLAUDE.md, "The documents". Work happens on
`dev`; `main` changes through a pull request.

## Before every commit, Claude: keep every file current (read this each time)

The owner found on 2026-12-09 that a whole session kept only this file and the owner's
notes current, while `docs/plans/next.md` and CLAUDE.md still said to push after each
commit (a rule the owner replaced: commit at every step; push only when the owner asks,
and a push opens the pull request with it; merge only when told), a closed issue stayed open and done notes stayed. CLAUDE.md had the
docs rules; they were not applied. So, at every commit, not only at the end of a session:

1. **Re-read CLAUDE.md** "The documents", "Before each commit, the docs checklist" and
   "Rules that are never broken". The owner's word in this conversation wins over any
   file; a file that says otherwise is fixed in the same commit.
2. **The checklist, every line, every time:** this file (tick, add, or delete a done
   line); `docs/SPEC.md` if behaviour changed; one `docs/DECISIONS.md` line if something
   was chosen; `docs/help/` if the user sees it; `CHANGELOG.md` if a user would notice.
3. **`docs/plans/`, every file, not only owner-notes:**
   - `next.md`: its order matches "Next for Claude" below; a done phase's section is
     deleted; its working rules match CLAUDE.md's (push only when asked, and then push
     and open the pull request together; merge only when told).
   - `steps.md`: a done step is deleted (its record goes to `docs/archive/phases.md`).
   - `owner-notes.md`: a note done and checked by the owner is deleted; links to it fixed.
   - `issues.md`: an issue the owner confirmed gone moves to `docs/archive/issues.md`.
   - A plan file whose work is all done moves to `docs/archive/` with the archive header.
4. **The owner's checks:** when the owner reports a test, record each result here the
   same day (ticked, or what is left), not only in the notes.
5. **Before saying "done" to the owner,** run
   `git diff --stat origin/dev` and look at each plan file once: is anything in it no
   longer true?

## Next for Claude, in order

- [x] **FLW-4 The window's lock** (owner's notes 12 and 13): [archive/follow.md](docs/archive/follow.md),
  FLW-4. Done 2026-12-07 in four commits (3fff016, e65759d, 3a15bd1, and FLW-4d); the lock
  is a setting, not localStorage (Decisions log).
- [x] **FLW-5 The two settings: a new session starts, the session on the board ends** (notes
  12, 14, 18, 19): [archive/follow.md](docs/archive/follow.md), FLW-5. Done 2026-12-07 in four
  commits (e3e4c61, 17f88e7, b4bfbe8, FLW-5d); both default to `ask`; "New window" waits for
  note 10.
- Then, in this order (the owner's, 2026-12-07; how: [plans/next.md](docs/plans/next.md)):
- [x] **Merge `dev` into `main`** (next.md §3): merged by the owner 2026-12-08 (`0bc7920`),
  CI green on the three systems; `dev` fast-forwarded to it. The owner merges; no new pull
  request until the owner asks.
- [x] **Note 6** a dangerous command behind a prompt is announced before the approval (§4).
  Closed by the owner's check 2026-12-08 in the app after #23: "Claude needs your approval ·
  Needs approval · a dangerous command (commands pane)" came first, then a plain "Claude
  needs your approval" (a duplicate the owner does not mind: backlog note 26). No code
  change was needed; the hub test from 469ac94 guards it.
- [x] **Note 5** `server_tool_use` and `advisor_tool_result` blocks known to the adapter (§5).
  Done 2026-12-08; the real-logs survey is green again (79 logs, 0 with problems).
- [x] **Note 4** a background agent launched without `run_in_background` shows running (§6).
  Done 2026-12-08: known by `toolUseResult.isAsync` or its launch text. Checked by the
  owner in the app the same day (a background agent showed running, then done).
- [x] **Note 8** `secret-assignment` no longer reports code declarations (§7). Done
  2026-12-08: the name is matched in upper case only (Decisions log). Checked by the owner
  in the app: `tokens: bool,`, `password: String,`, `API_TOKEN=abc123` gave one finding.
- [x] **Note 9** Install hook… from outside /Applications: owner decides refuse or ask (§8).
  Done 2026-12-08: the owner chose ask; "Install anyway" or "Cancel", macOS only.
- Then, before the upgrades (the owner's order, 2026-12-08: fix what breaks following first):
- [x] **Note 23** (bug) a session followed before its log exists never shows anything: the
  locator looks for the log again until it appears. Done 2026-12-08; the owner checks it
  in the app: a new `claude`, followed before its first prompt, fills the panes once it
  starts. `claude --resume` not working that day: to retry with this fix.
- [ ] **Note 22** a new session neither asks nor switches. Cause found and fixed 2026-12-08:
  the board wiped the hub's first list of running sessions, so a new session became the
  baseline. Left: the owner checks it in the app (start `claude` in another folder: it
  asks). The owner's decision is built (2026-12-08): a locked window still asks, and asks
  instead of switching; the lock shows as 🔒; rows oldest on the left. Left: the owner's
  check in the app; if it still does not ask, the debug lines (next) say why.
- [x] **Following decided on the board** (2026-12-09, from the owner's debug log): `F`, back
  to live and the restart pick the session themselves, not the hub's `any`; the lock is a
  🔓/🔒 toggle that never moves; a pick does not lock. The owner checks it in the app.
- [x] **Note 20, the following decisions** in the debug log (the owner moved it first,
  2026-12-08: "not even able to know if F is working"): the board's `log` frame and the
  hub's list of running sessions. Done 2026-12-08.
- [x] **Note 24** rows as tabs: an ended session's tab stays, marked ended, until closed
  with × (owner-notes.md 24). Done 2026-12-09. Left: what **+** would do (the owner's
  answer); the owner's check in the app.
- [x] **Note 20, steps 1 and 2** the debug log: a crash handler with the backtrace and an
  "ended without quitting" mark; a header at every start (build and commit, machine,
  setup) (owner-notes.md 20). Done 2026-12-09. Left of note 20: one file per start with
  the last 10 kept, `ccboard debug on/send`, and the heartbeat.
- Accepted by the owner (2026-12-09), to start **only when the owner asks**, in this order:
- [x] **A pinned tab instead of the lock** (owner, 2026-12-09; note 33, done): the window
  returns to it after 60 s without activity on the board; `F` unpins. Built 2026-12-09;
  the owner tests it (with the three bug fixes) before Home is built. Checked by the owner
  2026-12-09 in the build of PR #26 (note 37).
- [x] **The pin's countdown and pop-up** (note 33, done). Done 2026-12-09, in the same
  build as the pin for the owner's test; measured: ~0.03 ms a tick, no memory growth.
- [ ] **Home** (note 35): the first tab, cards of every session; + goes there; × hides a
  running tab; replays as tabs; Copy resume command; the menu-bar dot. The owner tested
  the pin (2026-12-09): Home is next after the two small steps below. Restate the design
  to the owner and confirm before any code; stop when Home is first visible.
- [x] **Bug:** "stay" on an ended tab is asked again on return (note 33, done). Fixed
  2026-12-09: the board remembers the sessions answered "stay". Checked by the owner
  2026-12-09.
- [x] **Note 34:** no tab for a session that never had a log; continuations for any tab.
  Done 2026-12-09 (`has_log` in the `live` frame). Checked by the owner 2026-12-09: the
  picker leaves no tab, a resume with a prompt reconnects with its history.
- [x] **Bug:** an empty board at some starts (note 33, done). Worked around 2026-12-09:
  the board follows its session by id at every start (the owner's log: empty on the hub's
  pick, fine by id); the cause is not confirmed, a `board: shows` line now says what the
  board held. Checked by the owner 2026-12-09 over several restarts: no empty board.
- Then, in this order (the owner, 2026-12-09; Home, above, comes after these two):
- [ ] **Note 37** the zip of `ccboard debug send` holds macOS `._` files: `ditto --norsrc`
  in crates/cli/src/debug.rs.
- [ ] **Note 39** Help → Save debug logs…: `debug send` from the menu, a save dialog for
  where the zip goes.
- [ ] **Note 38** the linked board: one place in time, one paused state for the reading
  panes, "⏸ paused · f to catch up"; four steps; ask the owner before rewriting SPEC 3.3.
- [ ] **notify 7 → 9** (§9; the line under "Major upgrades" below is the same item).
- [ ] **React 18 → 19, react-markdown 10** (§10; same as below). Owner checks the board after.
- After these, ask the owner which backlog item comes next.

## Waiting on the owner (built; only the owner can finish these)

Steps of the old PLAN section 14; each one's full text is in
[docs/plans/steps.md](docs/plans/steps.md).

- [ ] **3.7 Parity check and first measurement.** Parity is in docs/archive/PARITY.md; the server's
  numbers in docs/MEASURE.md. Left for the owner: the Chrome tab's CPU while Claude works
  (Chrome's task manager), ten minutes of the `twelve` layout on a live session.
- [ ] **4.4 Release build and updater.** The tag builds the four packages (0.2, 2026-12-04),
  unsigned until the owner provides secrets; the README says how to open them. Left: the
  updater against GitHub releases, which needs a signing keypair from the owner
  (`tauri signer generate`; the private key and its password as repository secrets, the
  public key in tauri.conf.json), and a `.dmg` that opens on the owner's Mac. The `.dmg` is
  Apple silicon only; an Intel build would add an `x86_64` runner.
- [ ] **4.5 All-day measurement.** Eight hours on the owner's side monitor, `make measure`
  every 30 s; numbers into docs/MEASURE.md, memory grown less than 20 %. A run was started
  2026-12-02 on 599bc0a (`--find --seconds 28800 --interval 30 --log ~/Desktop/measure.csv`);
  the WebKit helper (not seen by the sampler) was at 64 MB at the start: note its end value.
- [ ] **5.1 Games.** Built; in Chrome the runner held 60 fps. Left for the owner: 60 fps in the
  desktop app, and the keys stay in the game (focus a Runner or Snake pane).
- [ ] **7.1, 7.2, 7.3** other devices and systems. 7.3: the core tests pass on Windows in
  CI, the `.msi` builds and fetches WebView2 (2026-12-04); left: a manual run on a Windows
  machine or VM, noted in a commit. 7.2: the `.AppImage` and `.deb` build; left: a live
  session in an Ubuntu VM, the tray, WebKitGTK quirks. 7.1 was set aside by the owner.
- [ ] **8.2 SDK and dev loop.** Built. Left for the owner: build a pane from the tutorial in
  docs/USER_PANES.md without reading the app's code.
- [ ] **9.13 Tester kit.** `make tester` gives the zip (13 MB, checked 2026-12-04). After
  the owner checks below: Help →
  Debug log ticks and a restart writes this run's file in debug-logs (checked by the owner
  2026-12-09); unzip the kit on a Mac without Rust (or a
  fresh user) and double-click both `.command` files; then send the zip with TESTER.md.

## Owner checks (built and tested; only you can check these, in the built app)

- [ ] **B.17** (safety): with Claude Code in auto mode, have it run
  `rm -rf ~/ccboard-check-does-not-exist` (no prompt): the "ccboard found something"
  notification shows, not only the errors pane's ☠.
- [ ] **9.1** menu bar and help: every item does something visible (Settings…, Export…,
  Sessions…, Zoom pane, Pane menu…, Catch up (every pane), each layout, theme and density; About shows
  the version; Close Window hides to the tray); `?` and Help → ccboard Help open the help,
  Help → Keys opens it at the keys table; Help → Open data folder; Help → Open debug log.
- [ ] **9.2** attention: "Remind me after Claude waited" at 1 minute with the window hidden
  gives one "Claude is waiting for you", not again until the next wait; the tray menu's
  first line while Claude works and its second on a question or an approval; quiet hours
  around now hold a finished turn and bring it back as "While you were away…"; three
  retries of a failing command show "↻ loop" in errors and on the command.
- [ ] **9.3** looking back: S, a word you typed last week, Enter on a hit: the replay opens
  with that turn selected in every pane, "back to live" returns; S with kind "prompts" and
  no words lists your newest prompts; the approvals pane lists a rule you recognise after a
  hand approval (recorded from 2026-11-30 on); the sessions screen's squares show your
  days in local time and a click filters; select a turn, e, "Only turn N".
- [ ] **9.4** seeing the work: the agents pane shows an Agent call of yours; Settings → Open
  in editor → VS Code, then Ctrl+o on a change in diffs opens VS Code at that line; v in
  diffs shows a real diff side by side; Ctrl+y and paste in a chat: it reads well.
- [ ] **9.5** health: on a log line ccboard does not know, the errors pane's "log format"
  entry → shapes shows keys and types to paste into docs/LOG_FORMAT.md; after the next
  Claude Code update, `CCBOARD_REAL_LOGS=1 cargo test -p ccboard-core --test real_logs --
  --nocapture`; `ccboard config export ~/Desktop/c.json`, then
  `CCBOARD_DIR=/tmp/fresh ccboard config import ~/Desktop/c.json` brings your settings and
  layouts.
- [ ] **9.6** the hook from the app: the Done-when ([archive/phases.md](docs/archive/phases.md), 9.6) from `/Applications` (Install hook…,
  Update hook…, Remove hook…; a translocated copy is refused).
- [ ] **9.7** the lighter first page: open the longest archived session; Activity Monitor's
  peak for `ccboard-app` under 250 MB above idle. (Seen 2026-12-05 from the build folder:
  the longest, 16.3 MB, put the app at 84 MB, 97 MB back on the live session.)
- [ ] **9.8** panes that fit: cost smallest and zoomed, system zoomed, no pane spills on the
  iPad screen.
- [ ] **9.9** find in a pane: the Done-when ([archive/phases.md](docs/archive/phases.md), 9.9) on the Mac (zoomed messages and commands).
- [x] **FLW-4** (the lock, since replaced by the pin): the pin checked by the owner
  2026-12-09 (note 37). The old steps, for the record: click a strip row, then `/exit` that
  session: the board stays and the strip says "This session ended · go to … · stay"; Sessions
  → Follow on a running session follows it live; replay another, "back to live" comes back to
  the locked one; quit and reopen while it runs: the app opens on it; `F` lets go.
- [ ] **FLW-5** the two settings, with nothing changed in Settings: start Claude Code in
  another folder: the strip asks "New session in … · Switch · Stay", and Stay keeps the
  board; `/exit` the session on the board while another runs: "This session ended · go to …
  · stay", and stay keeps it readable; `/clear` in the session on the board: followed at once.
- [ ] Delete the local branch `backup-before-email-rewrite` once happy with the pushed history
  (it holds the pre-rewrite commits with the personal address; never push it).
- [x] **FLW-1 to FLW-3** (following): checked by the owner 2026-12-07 with the hook from
  `cargo install` and `ccboard init` (it offered `SessionEnd`): the late pointer, the
  `.ended` mark, a restart opens on the running session. Left: paste one real `SessionEnd`
  input into LOG_FORMAT §9 (optional).

## Known issues (detail in [docs/plans/issues.md](docs/plans/issues.md))

- [x] **1. The app froze while quitting, and the Mac with it** (2026-11-29). Fixed in code
  2026-11-30 (the server stops within 2 s). Closed 2026-12-08: the owner quit with Cmd+Q on
  a live session and it closed quickly, and reopened on that session. The whole-Mac freeze
  was never explained; reopen this if it comes back. Detail: [archive/issues.md](docs/archive/issues.md).

## Backlog: the owner's notes of 2026-12-05

Not planned yet unless said. Each note's detail (where, what was seen, what is wanted) is in
[docs/plans/owner-notes.md](docs/plans/owner-notes.md).
1. The main JS file over 500 kB: load the games separately (measure the bundle first).
2. Done 2026-12-05: `make build` builds the board once, and its two cargo runs no longer
   rebuild each other's C dependencies (Decisions log, 4.4).
3. Tests that depend on time or memory: count the work; the live heap, not RSS.
4. Done 2026-12-08: background agents launched without `run_in_background` show running.
5. Done 2026-12-08: `server_tool_use` and `*_tool_result` blocks are known to the adapter.
6. Done 2026-12-08: closed by the owner's check (the danger comes before the approval).
7. The risk rules: an Advanced settings section to turn them off, change levels, add more.
   Since note 8 (2026-12-08), a lower-case `password: hunter22` or `password=hunter22`
   (a YAML or config file printed by a command) is found by no rule; a switch for a
   case-insensitive `secret-assignment` would bring it back for those who want it.
8. Done 2026-12-08: `secret-assignment` no longer reports code declarations.
9. Done 2026-12-08: Install hook… from outside /Applications asks first.
10. More than one window (two monitors, two projects).
11. Ctrl+O in diffs: show the changes in VS Code (this turn's, or the session's).
12. Done 2026-12-07 (FLW-4, FLW-5): the new-session question, the window's lock; its
    "new window" answer waits for note 10.
13. Done 2026-12-07 (FLW-3, FLW-4): Sessions follows a running session; back to live goes
    to the lock.
14. Done 2026-12-07 (FLW-1, FLW-2): `SessionEnd` marks the session ended.
15. Replay controls: go to the end, go to a turn, step, change the speed.
16. Sessions: delete one, keep one (retention skips it), a project's default; database
    size.
17. Windows like Word or Excel: a session per window, and split views of two sessions.

From the test of the `dev` build, 2026-12-07 (same file, notes 18 and 19):
18. A new session in another project became a strip row, not a question. Rows are fine
    for one screen; the owner also wants windows, for two monitors, on the same project or
    on two (with notes 10, 17). FLW-5's question has "New window" in its code, shown once
    note 10 is built.
19. Done 2026-12-07 (FLW-5d): an end asks by default, and Stay keeps it readable.

From the test of the app after #23, 2026-12-08 (same file, notes 20 to 25; noted, not
worked on yet):
20. The debug log: done 2026-12-09 (one file per run, kept 7 days / 50 MB in Settings;
    `ccboard debug on|off|send`; crashes; the header; following lines; a heartbeat once a
    minute). Left: the notice decision lines.
22. Fixed 2026-12-08/09 (the first list kept; a locked window asks; rows oldest first):
    the owner's check in the app is left (start `claude` in another folder, type a prompt:
    it asks).
23. Done 2026-12-08: a session followed before its log exists is read once the log comes.
24. Done 2026-12-09: an ended session's tab stays until closed with ×. Open: a +.
26. Someday: better notifications: their text, colours, different sounds; and the plain
    "Claude needs your approval" that follows the dangerous-command one (a duplicate).
27. Someday: a tour on first launch (the board darkened but one part, step by step);
    skippable, again from Help → Tour. Before note 28.
28. Someday: Spanish, and everything ready for other languages (the board, the help, the
    menus, the notifications); once the screens settle, around v1.
29. Done 2026-12-08: a resumed copy of a session that ends no longer hides the original
    (the `.ended` mark names the process that ended). The owner checks it in the app.
30. The debug log filled with "another process records this session": said once per
    session since 2026-12-09; the cause (the same session followed twice, `any` and by id,
    for the 30 s an idle follower lives) is left. Two fixes noted (share the follower, or
    the board subscribes by id from the start): ask the advisor which before starting.
31. The webhook never worked for the owner (ntfy) and nothing tells a user how to use it:
    find out why, then keep it, made usable (a test button, an ntfy example, the help), or
    take it out. Settings → Send a test and the ntfy steps in the help built 2026-12-09;
    the owner's try with ntfy, then keep or take out, is left. The owner's try (2026-12-09):
    ntfy never arrived, Tailscale worked; proposed rework: Tailscale the default (perhaps
    the only) way to get alerts off the Mac.
32. Updates: the owner chose for v1 (2026-12-09) a Help item that opens the releases page
    in the browser (built 2026-12-09); someday, perhaps an opt-in, signed update check.
35. A "Home" tab (owner, 2026-12-09; decided, not built): cards of every session, tabs
    opened from it, + goes there; × hides a running tab; replays as tabs; "Copy resume
    command" on ended ones; the menu-bar dot shows the most urgent (or a slice per session).
36. `serve` and Tailscale from the desktop app: no menu for it; the command is inside
    the app. Noted (owner, 2026-12-09); the help's line on the command inside the app
    written 2026-12-09 (help 70); a menu item is still only an idea.
37. **The build of PR #26** (owner's test, 2026-12-09): restart, debug log by run,
    heartbeat, pin and countdown, stay, resume, no empty board, Check for updates, Catch
    up, help all pass. To do: `debug send`'s zip holds macOS `._` files (`ditto
    --norsrc`); `debug send` in the menu too (to confirm); the webhook to rework. Closed:
    the debug-off notification was delivered; times stay UTC; the countdown ignores mouse
    moves; the paused tile is by design. Left for the owner: a new session right after
    start, running `serve`.
39. Help → "Save debug logs…" (owner, 2026-12-09): `debug send` from the menu, with a save
    dialog to pick where the zip goes (not always the Desktop).
40. macOS asks for access to the user's files at each new install (owner, 2026-12-09): a
    usage text in Info.plist, a help line; Linux and Windows do not ask. Not decided.
38. Catching up selects the last turn (the turns pane highlights it); scrolling a pane
    such as messages moves the turns pane's highlight with it (owner, 2026-12-09). Decided,
    not built ("soon"): the linked board, one place in time and one paused state for all
    panes; the strip says "⏸ paused · f to catch up", no count.

## Deferred by the owner

- [ ] **The Web page pane** (4.3, B.15a–c): turned off by the owner 2026-12-08 (YouTube no
  longer plays in an embedded webview; a site in a small pane is not usable; checked in the
  app: the pane menu no longer offers it). The code and
  its tests stay; `PAGE_PANE` in `app/src/panes/page/index.tsx` turns it back on, and then
  these two checks come back:
  - **4.3 Web panes.** Built (the child webview, B.15a–d). Done when, for the owner: a
    YouTube page plays (an embed address opens as its watch page); hiding the pane frees its
    memory (Activity Monitor numbers noted).
  - **B.15a–c** (the web page pane): zoom and un-zoom it with the ⤢ / ⤡ button in its bar;
    ✕ closes the page, the address field is there while zoomed, a new address can be typed;
    with `CCBOARD_DEBUG=1`, play a video, zoom in and out three times and drag a divider:
    nothing freezes for more than a frame or two. If something does, `debug.log` has a
    "page op asked" / "page op done" line per op with `waited_ms` and `took_ms`: send the
    lines around the freeze, with Activity Monitor's memory pressure and the page process's
    memory at that moment.
- [ ] **9.10, 9.11, 9.12** budget alerts, compaction warning, turn-cost outliers: written up,
  deferred by the owner (2026-12-02); build only when scheduled.

## Left open by the reviews' fix plans (docs/archive/, 2026-12-02 and 2026-12-05), by id

- ADP-14 (2026-12-05, 7): `MAP_HOLDERS` hides the keys of the data-keyed maps known today;
  a drift survey that finds another adds it there.
- STO-13 (6): the day view uses one UTC offset for the year (Decisions log).
- Phase 5, unverified: `<bash-stderr>` alone and `<local-command-stderr>` were not in the
  owner's logs (LOG_FORMAT §4 says so); sidechain prompts are tested with made-up lines only.
  (`<bash-input>` and `<bash-stdout>` were seen in them on 2026-12-05: owner's note 5.)
- Phase 10's second "Done when" (every ticked step's text matches the code) was not re-read
  step by step: every mismatch the review found is fixed, plus those met on the way. The
  2026-12-05 review did not do it either; the owner decides whether it comes before v1.0.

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
