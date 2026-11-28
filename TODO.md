# Open work

`PLAN.md` is the roadmap. This file is the short status. Priorities: 1 = next.

## Waiting for the owner (nothing here blocks phases 0 to 3; keep working)
- [ ] Run the 1.10 and 1.11 checks below (they read your real sessions, which only you may do).
- [ ] Choose text colours that reach 4.5:1 (3.2 below).
- [ ] Confirm the name `ccboard` (default in use) and the licence (MIT by default).
- [ ] Create the GitHub repository and add it as `origin` (needed by CI, PLAN 0.2; until
  then CI simply does not run, and 0.2 is written and committed anyway).

## Next
- [ ] P1 · PLAN 0.2 CI: workflows written and committed; the box stays open until a push is
  green on three OSes and a test tag produces four artefacts (needs `origin`).
- [ ] P2 · PLAN 1.10 CLI: written and tested on fixtures; the box stays open for two checks on
  the owner's machine: `ccboard status --short` during a live Claude Code session, and
  `ccboard import-ccview` then `ccboard grep <a word you remember>`.
- [ ] P3 · PLAN 1.11: written and tested on fixtures; the box stays open for the owner's check:
  `ccboard query "SELECT turn, LENGTH(text) - LENGTH(REPLACE(text,'a','')) AS a_count FROM answers
  WHERE session_id = ? ORDER BY turn" --params <id>` on the imported archive.
- [ ] P4 · PLAN 3.1: done except the look in a real browser (no browser was available to me): run
  `pnpm -C app build`, `cargo run -p ccboard -- serve` in a project folder, open the URL; the page
  should show the state and an event count that grows while Claude works.
- [ ] P5 · PLAN 3.2: built and tested; the box stays open for two things only the owner can settle:
  (1) Appendix C asks every text colour to reach 4.5:1 on every surface, but these do not as
  written: dark `--fg-dim` (3.4), `--state-idle` (4.0); light `--fg-dim` (3.4), `--state-yours`
  (3.0), `--state-approval` (4.1), `--state-input` (3.0), `--state-idle` (2.9), `--find-claim`
  (3.4), `--accent` (3.6). Pick new values (or say these are not used as text), and I change the
  table, the CSS and the test. (2) Chrome's task manager at 0 % CPU once the fixture stops (no
  browser connection here).
- [ ] P6 · PLAN 3.3 Pane framework and the first pane.

## Done at setup (2026-11-28, by the lead)
- [x] Repository created; `PLAN.md`, `CLAUDE.md`, `.claude/settings.json`, `.gitignore`,
  `rust-toolchain.toml`, `docs/LOG_FORMAT.md`, `tests/fixtures/` in place.
- [x] Toolchain checked: Rust 1.100, Node 22, pnpm 9, cargo-deny, Xcode CLT.
