# Open work

`PLAN.md` is the roadmap and its Decisions log (section 18) the record; this file is the short
list of what is open now, in priority order. What was done and how is in git and in
`docs/review/` (the review of 2026-12-02 and its fix plan, finished 2026-12-04; the pre-v1.0
review of 2026-12-05 and its fix plan, open below). Work happens on `dev`; `main` changes
through a pull request (CLAUDE.md).

## First: the 2026-12-05 review's fix plan (docs/review/2026-12-05-phases.md)

Phases 1 to 4 blocked the v1.0 tag and are done (2026-12-05); 5 to 7 can follow in 1.0.x.
The findings' full text is in `docs/review/2026-12-05-trace.md`. One commit per finding,
`Review: <id> <what>`.
- [x] **Phase 1 · PAN-27** (High): `marks_set` carries the session id and the server refuses
  another session's bookmarks (the PAN-1 fix, ported); the board empties its bookmarks on a
  switch and `b` waits for the new session's. Blocker.
- [x] **Phase 2 · PRO-21** (High): `search` and `export` frames run off the hub lock. Blocker.
- [x] **Phase 3 · STO-18** (Medium): a redacted `review` export redacts the originals read from
  the log, and the assignment rule matches after a diff prefix. Blocker.
- [x] **Phase 4 · BRD-28** (Medium), BRD-29, BRD-30: a replay started from Search or Sessions
  clears `pinned`; two Settings inputs save on blur; one help anchor. Blocker (BRD-28). With
  the trace's three notes: the Export screen stops waiting on an error, search marks a
  regex's matches, tests that change the address reset it in `afterEach`.
- [ ] **Phase 5 · BRD-11** (the rest) and PAN-28 hardening: the "new" divider in errors, turns,
  timeline, recap, web and tests; `top` becomes required.
- [ ] **Phase 6 · SYS-29 to SYS-35, DOC-22**: 6a settings.json's tmp file (mode from creation,
  `create_new`) and the webhook log's userinfo; 6b `panes dev` on Ctrl+C, the tailscale stop,
  the network-crate check's own failure, the footprint's listen rows, the signing gate.
- [ ] **Phase 7 · ADP-13, FOL-17 to FOL-20**: rereads two turns back, one stat per log, the
  pointer sweep, the secrets/claims watchers' eviction, one clock-reading test.

## Next: PLAN section 14, in order

- [ ] **3.7 Parity check and first measurement.** Parity is in docs/PARITY.md; the server's
  numbers in docs/MEASURE.md. Left for the owner: the Chrome tab's CPU while Claude works
  (Chrome's task manager), ten minutes of the `twelve` layout on a live session.
- [ ] **4.3 Web panes.** Built (the child webview, B.15a–d). Done when, for the owner: a
  YouTube page plays (an embed address opens as its watch page); hiding the pane frees its
  memory (Activity Monitor numbers noted).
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
- [ ] **9.10, 9.11, 9.12** budget alerts, compaction warning, turn-cost outliers: written up,
  deferred by the owner (2026-12-02); build only when scheduled.
- [ ] **9.13 Tester kit.** `make tester` gives the zip (13 MB, checked 2026-12-04). After
  the owner checks below: Help →
  Debug log ticks and a restart writes debug.log; unzip the kit on a Mac without Rust (or a
  fresh user) and double-click both `.command` files; then send the zip with TESTER.md.

## Owner checks (built and tested; only you can check these, in the built app)

- [ ] **B.17** (safety): with Claude Code in auto mode, have it run
  `rm -rf ~/ccboard-check-does-not-exist` (no prompt): the "ccboard found something"
  notification shows, not only the errors pane's ☠.
- [ ] **B.15a–c** (the web page pane): zoom and un-zoom it with the ⤢ / ⤡ button in its bar;
  ✕ closes the page, the address field is there while zoomed, a new address can be typed;
  with `CCBOARD_DEBUG=1`, play a video, zoom in and out three times and drag a divider:
  nothing freezes for more than a frame or two. If something does, `debug.log` has a
  "page op asked" / "page op done" line per op with `waited_ms` and `took_ms`: send the
  lines around the freeze, with Activity Monitor's memory pressure and the page process's
  memory at that moment.
- [ ] **9.1** menu bar and help: every item does something visible (Settings…, Export…,
  Sessions…, Zoom pane, Pane menu…, Follow all, each layout, theme and density; About shows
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
- [ ] **9.6** the hook from the app: the Done-when from `/Applications` (Install hook…,
  Update hook…, Remove hook…; a translocated copy is refused).
- [ ] **9.7** the lighter first page: open the longest archived session; Activity Monitor's
  peak for `ccboard-app` under 250 MB above idle.
- [ ] **9.8** panes that fit: cost smallest and zoomed, system zoomed, no pane spills on the
  iPad screen.
- [ ] **9.9** find in a pane: the Done-when on the Mac (zoomed messages and commands).
- [ ] Delete the local branch `backup-before-email-rewrite` once happy with the pushed history
  (it holds the pre-rewrite commits with the personal address; never push it).

## Left open by the review's fix plan (docs/review/2026-12-02-phases.md), by id

- BRD-11 (8b): the hook takes the first row on screen (`top`, f8398d0), but only commands,
  diffs and messages pass it; errors, turns, timeline, recap, web and tests still drop the
  "── new ──" divider as soon as they follow again. Phase 5 of the 2026-12-05 plan.
- STO-13 (6): the day view uses one UTC offset for the year (Decisions log).
- Phase 5, unverified: `<bash-stderr>` alone and `<local-command-stderr>` were not in the
  owner's logs (LOG_FORMAT §4 says so); sidechain prompts are tested with made-up lines only.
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
