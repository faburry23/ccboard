# Open work

`PLAN.md` is the roadmap. This file is the short status. Priorities: 1 = next.

## Waiting for the owner (nothing here blocks phases 0 to 3; keep working)
- [ ] Confirm the name `ccboard` (default in use) and the licence (MIT by default).
- [ ] Create the GitHub repository and add it as `origin` (needed by CI, PLAN 0.2; until
  then CI simply does not run, and 0.2 is written and committed anyway).

## Not before phase 4 (do not mention or plan for these earlier)
- Code signing and notarisation of the macOS build (PLAN 4.4). Needs the owner's paid
  Apple Developer Program membership. Until phase 4, builds are unsigned and that is fine.

## Next
- [ ] P1 · PLAN 0.1 Repository and workspace (the first step).

## Done at setup (2026-11-28, by the lead)
- [x] Repository created; `PLAN.md`, `CLAUDE.md`, `.claude/settings.json`, `.gitignore`,
  `rust-toolchain.toml`, `docs/LOG_FORMAT.md`, `tests/fixtures/` in place.
- [x] Toolchain checked: Rust 1.100, Node 22, pnpm 9, cargo-deny, Xcode CLT.
