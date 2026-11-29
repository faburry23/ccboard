# Open work

`PLAN.md` is the roadmap. This file is the short status. Priorities: 1 = next.

## Waiting for the owner (nothing here blocks the next phase; keep working)
- [ ] PLAN 3.7: ten minutes of the `twelve` layout in Chrome on a live Claude Code session with
  `make measure MEASURE_ARGS="--find --seconds 600"` (it prints only at the end), numbers into
  docs/MEASURE.md.
- [ ] PLAN 0.2 CI: needs a GitHub repository as `origin` (set aside by the owner for now).
- [ ] Confirm the name `ccboard` and the licence (MIT by default; set aside by the owner for now).
- [ ] `ccboard query --params` binds values as written, so a session needs its full id there
  (`WHERE session_id LIKE ? || '%'` works with the short one). Owner to choose how to make the
  short id work here (question asked 2026-11-28).

## Checked by the owner on 2026-11-28
- [x] 1.10: `ccboard status --short` gave YOUR TURN (exit 1) and WORKING (exit 0) on a live
  session; `ccboard grep cat` found a prompt, a command and an answer in a session ccboard
  recorded.
- [x] 1.11: the letter-count query returned one row per answered turn on that session.
- [x] 3.1: the board followed a live Claude Code session in Chrome.
- [x] 3.2: the board idle in an Incognito tab: 0 % CPU, 59 MB in Chrome's task manager.

## Gaps found by the audit of 2026-11-28 (not yet fixed)
- [ ] 3.3: rebuilding a pane from an older turn's history ("⟲ history from turn N · End for
  live", section 3.3). The API exists; no pane uses it yet.
- [ ] 3.2: the strip shows one session; several sessions as rows need the hub to report them.
- [ ] Core: the findings slice is not capped (the other list slices keep 5,000) and keys its
  entries by index.
- [ ] Core: an inferred status (no live file) has no `since`, so the strip shows no time.
- [ ] 3.5 tasks: "output live" (Appendix D) needs the server to read a task's output file and
  send it in a frame; the protocol has no such frame, so the pane shows the newest event and the
  summary only.
- [ ] The replay-speed test is opt-in (`--ignored`, release); a slowdown can land unnoticed.
  Run it whenever the adapter, watchers or state change.

## Next: the rest of phase 3 (PLAN section 14)
- [ ] 3.5 history: a row should open that session's diff (replay now exists; the row could open
  the session as a replay at that turn).
- [ ] 3.6: the recording and archive-limit settings are stored but nothing reads them yet (the
  server takes `--no-record`, `ccboard clean` its own flags); notifications and launch at login
  act in phase 4.
- [ ] 3.7: parity done (docs/PARITY.md); the measurement is above, with the owner.

## Phase 4: the desktop app (PLAN section 14; section 10)
- [ ] 4.1 Window, server, tray (M). Do: section 10 items 1, 2, 3, 5: the app starts the
  ccboard-serve server in a thread on 127.0.0.1:0 with a random 32-byte token; opens its window
  on `http://127.0.0.1:<port>/?token=<token>`; tray icon and menu (Open board, Sessions,
  Recording on/off, Launch at login, Quit), the icon follows the state through
  `Shell::set_tray_state`; window position and size remembered, one instance only, launch at
  login (off by default). Test: a Rust unit test for the token and URL building; manual checks
  in the commit body. Done when: the app opens the board from its own server; closing the
  window keeps the tray; the tray icon changes within 1 s of Claude's state changing (owner).
  Built and committed (19cf607); left for the owner: `make dev` (or `pnpm -C app tauri dev`),
  then: the window shows the board; closing it leaves the tray icon; a click on the icon brings
  it back; the icon turns blue while Claude works and green on your turn within about a second;
  Sessions… opens the sessions screen; Recording and Launch at login tick and untick.
- [ ] 4.2 Shell: notifications, open URL, save (S). Do: `TauriShell`; the four notifications
  with their settings; clicking one opens the board on that session and turn. Test: the
  payload builder never includes session content (unit test); manual run. Done when: all four
  notifications work on the owner's Mac (owner).
- [ ] 4.3 Web panes (M; spike first, 2 hours: can a child webview be placed over a leaf and
  follow resizes on macOS with Tauri 2's `unstable` feature?). Do: on yes, a child webview
  shown and hidden with its leaf; on no, an always-on-top window and a Decisions-log line. URL
  field, back, reload, open in system browser. Done when: a YouTube embed URL plays; hiding the
  pane frees its memory (Activity Monitor numbers noted; owner).
- [ ] 4.4 Release build and updater (M). Do: release.yml builds the .dmg on a tag; unsigned until
  the owner provides secrets, README says how to open it the first time; updater against
  GitHub releases. Done when: a tag builds a .dmg that opens on the owner's Mac (needs GitHub,
  set aside by the owner for now).
- [ ] 4.5 All-day measurement (S). Do: eight hours on the owner's side monitor on a working day,
  `make measure` every 30 s. Done when: numbers in docs/MEASURE.md meet section 15 and memory
  grew less than 20 % (owner).

## Later phases (added to this list phase by phase, as the owner asked)
- Phase 5, active panes: 5.1 games · 5.2 plot pane.
- Phase 6, alerts: 6.1 user rules · 6.2 webhook.
- Phase 7, other devices and systems: 7.1 browser on another device · 7.2 Linux · 7.3 Windows.
- Phase 8, user panes: 8.1 package and sandbox · 8.2 SDK and dev loop · 8.3 example panes.

## Done at setup (2026-11-28, by the lead)
- [x] Repository created; `PLAN.md`, `CLAUDE.md`, `.claude/settings.json`, `.gitignore`,
  `rust-toolchain.toml`, `docs/LOG_FORMAT.md`, `tests/fixtures/` in place.
- [x] Toolchain checked: Rust 1.100, Node 22, pnpm 9, cargo-deny, Xcode CLT.
