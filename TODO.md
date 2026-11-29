# Open work

`PLAN.md` is the roadmap. This file is the short status. Priorities: 1 = next.

## Waiting for the owner (nothing here blocks phase 3; keep working)
- [ ] Run the 1.10 and 1.11 checks below (they read your real sessions, which only you may do).
- [ ] Choose text colours that reach 4.5:1 (3.2 below).
- [ ] Chrome's task manager on the board, idle (3.2 below).
- [ ] Layout `size`: PLAN 9.3 says "the first child's share" and "the reference's format,
  unchanged, so saved layouts keep working", but the reference reads `size` as the share of the
  **second** child, or a whole number of terminal cells for it (`ref:src/ccview/ui/workspace.py`
  lines 5-6, 45, 347-356). A layout you saved with the previous tool opens with its sizes
  mirrored, and a cell count is clamped to 95 %. Which one should the board follow?
- [ ] Files pane: the reference showed the whole project tree and a preview of the file read from
  disk. PLAN section 11 lists everything the app reads, and project files are not on it (only
  git's read-only commands). Should the server read the project's file list and file contents
  for the files pane (a new frame, read-only, size-capped), or stay with what the log holds? Until
  then the pane shows the files Claude touched, their changes and versions, no preview.
- [ ] Confirm the name `ccboard` (default in use) and the licence (MIT by default).
- [ ] Create the GitHub repository and add it as `origin` (needed by CI, PLAN 0.2; until
  then CI simply does not run, and 0.2 is written and committed anyway).

## Open boxes from earlier steps
- [ ] PLAN 0.2 CI: workflows written and committed; the box stays open until a push is green on
  three OSes and a test tag produces four artefacts (needs `origin`).
- [ ] PLAN 1.10 CLI: written and tested on fixtures; open for two checks on the owner's machine:
  `ccboard status --short` during a live Claude Code session, and `ccboard import-ccview` then
  `ccboard grep <a word you remember>`.
- [ ] PLAN 1.11: written and tested on fixtures; open for the owner's check:
  `ccboard query "SELECT turn, LENGTH(text) - LENGTH(REPLACE(text,'a','')) AS a_count FROM answers
  WHERE session_id = ? ORDER BY turn" --params <id>` on the imported archive.
- [ ] PLAN 3.1: checked in Chrome on 2026-11-28 against `ccboard serve` on a made-up session
  (status, events, live lines, reconnect message). Left for the owner: the same with a real
  Claude Code session (`pnpm -C app build`, `cargo run -p ccboard -- serve` in a project folder).
- [ ] PLAN 3.2: (1) Appendix C asks every text colour to reach 4.5:1 on every surface; these do
  not as written: dark `--fg-dim` (3.4), `--state-idle` (4.0); light `--fg-dim` (3.4),
  `--state-yours` (3.0), `--state-approval` (4.1), `--state-input` (3.0), `--state-idle` (2.9),
  `--find-claim` (3.4), `--accent` (3.6). Pick new values (or say these are not used as text).
  (2) Chrome's task manager at 0 % CPU once idle: the board makes 0 DOM changes in 20 s idle, but
  the tab's process showed 0.6-0.9 % CPU with the Chrome extension's scripts in it, so only your
  task manager can settle it.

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
- [ ] P1 · 3.7: parity done (docs/PARITY.md). Open: ten minutes of the `twelve` layout in Chrome on
  a live Claude Code session with `make measure` (owner: it reads your real session), numbers into
  docs/MEASURE.md.

## Later phases (PLAN section 14)
- Phase 4, the desktop app: 4.1 window, server, tray · 4.2 notifications, open URL, save ·
  4.3 web panes (spike first) · 4.4 release build and updater · 4.5 all-day measurement.
- Phase 5, active panes: 5.1 games · 5.2 plot pane.
- Phase 6, alerts: 6.1 user rules · 6.2 webhook.
- Phase 7, other devices and systems: 7.1 browser on another device · 7.2 Linux · 7.3 Windows.
- Phase 8, user panes: 8.1 package and sandbox · 8.2 SDK and dev loop · 8.3 example panes.

## Done at setup (2026-11-28, by the lead)
- [x] Repository created; `PLAN.md`, `CLAUDE.md`, `.claude/settings.json`, `.gitignore`,
  `rust-toolchain.toml`, `docs/LOG_FORMAT.md`, `tests/fixtures/` in place.
- [x] Toolchain checked: Rust 1.100, Node 22, pnpm 9, cargo-deny, Xcode CLT.
