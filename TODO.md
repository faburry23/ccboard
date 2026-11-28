# Open work

`PLAN.md` is the roadmap. This file is the short status. Priorities: 1 = next.

## Waiting for the owner (nothing here blocks phases 0 to 3; keep working)
- [ ] Confirm the name `ccboard` (default in use) and the licence (MIT by default).
- [ ] Create the GitHub repository and add it as `origin` (needed by CI, PLAN 0.2; until
  then CI simply does not run, and 0.2 is written and committed anyway).

## Next
- [ ] P1 · PLAN 0.2 CI: workflows written and committed; the box stays open until a push is
  green on three OSes and a test tag produces four artefacts (needs `origin`).
- [ ] P2 · PLAN 0.3 Docs and fixtures.

## Done at setup (2026-11-28, by the lead)
- [x] Repository created; `PLAN.md`, `CLAUDE.md`, `.claude/settings.json`, `.gitignore`,
  `rust-toolchain.toml`, `docs/LOG_FORMAT.md`, `tests/fixtures/` in place.
- [x] Toolchain checked: Rust 1.100, Node 22, pnpm 9, cargo-deny, Xcode CLT.
