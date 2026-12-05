# ccboard — notes for Claude Code sessions in this repository

## What this is
A desktop monitor for Claude Code sessions: Rust core, Tauri 2 shell, React board.
`PLAN.md` is the complete specification. It was written for you. Read it fully once
before writing any code. Then read `additions.md`: the owner's answers and the reference's
behaviour for what the plan names without saying how (selection and zoom, notifications,
history on demand, following, bookmarks, tiles). It binds like `PLAN.md` and wins when the
two disagree. Then work the phases in order (section 14). `TODO.md` is the short list of
what is open right now.

## The reference project
The previous version of this product, `ccview` (Python), is checked out next to this
repository at `../claude_visual`. `PLAN.md` points into it with paths written as
`ref:` (for example `ref:src/ccview/parser.py` means `../claude_visual/src/ccview/parser.py`).
- **Read it, never change it.** No edits, no commits, no new files in `../claude_visual`.
- When a step says "Look at" a reference file, open it and read all of it before coding.
- Its tests are the acceptance criteria when a step gives no more specific ones.
- Already copied here: `tests/fixtures/*.jsonl` (made-up, scrubbed) and
  `docs/LOG_FORMAT.md` (the verified log format). Do not re-copy them.

## The decisions are made
The stack is final: Rust core, Tauri 2 shell, React board, one WebSocket transport
(PLAN sections 4 and 18). Do not compare alternatives or propose other stacks. Start
coding the first unticked step.

## Session start
1. `git status` and `git log -3 --oneline`.
2. Read `TODO.md`. While `review.md` has an unticked item in its section B, that item comes
   first, in the order written there (the lead's review of 2026-11-30; each item says where,
   why, how, test and done when). Otherwise, find the first unticked step in `PLAN.md`
   section 14.
3. Say in one line which step you are starting. Do that step and only that step.

## Rules that are never broken
- **One step = one commit**, subject starting with the step id, tests included, box
  ticked in `PLAN.md` in the same commit. `make lint && make test` must exit 0 first.
- **Work on `dev`.** Commit and push there; `main` changes only through a pull request
  from `dev`, which is where CI runs (Linux, macOS, Windows). Merge with a merge commit,
  never squash, so each step keeps its commit.
- **Never open real logs or archives**: nothing under `~/.claude/projects`,
  `~/.claude/ccview`, `~/.claude/sessions`, or this app's data directory. They hold
  secrets and are huge. Use `tests/fixtures/` for everything. The only exception is the
  opt-in test `CCBOARD_REAL_LOGS=1 cargo test -p ccboard-core --test real_logs`, which
  prints counts only. `.claude/settings.json` also denies reading those paths.
- **The core has no network code.** `crates/core` must never depend on an HTTP or
  WebSocket library. `cargo deny` and CI check it; you check it too.
- **Read-only toward Claude Code.** Nothing here sends input to Claude, runs `claude`,
  reads credentials, or writes under `~/.claude` (except `ccboard init`, with the
  user's permission). Git commands in the code are read-only.
- **Do not redesign.** If `PLAN.md` does not say how, do the simplest thing that meets
  the step's "Done when" list and add one line to the Decisions log (PLAN section 18).
- **Stop and ask the owner** when a "Done when" item cannot be met, a test is flaky,
  a real log differs from `docs/LOG_FORMAT.md`, or you need something only the owner
  has. Report the exact command and the exact error.
- **No fixed sleeps in tests.** Wait on conditions with a timeout.
- **A test never depends on the clock or on a file's mtime.** Set every time explicitly
  (`set_mtime`, a `now` parameter). `fs::copy` keeps a fixture's mtime on macOS, and a test
  that read it as "recent" passed for a day and then failed for good (review.md, section A).
- **No new dependencies** outside `PLAN.md` section 4 without a Decisions-log line.

## Environment (checked 2026-11-28 on the owner's Mac)
- Rust 1.100 stable via rustup; `cargo-deny` installed (`cargo deny check bans`).
- Node 22, pnpm 9 (via corepack). The Tauri CLI is a project dependency: use
  `pnpm -C app tauri dev` / `pnpm -C app tauri build`, never a global install.
- Xcode command line tools present.
- `make dev | test | lint | fmt | build | measure` are the only commands you need
  once step 0.1 creates the Makefile. Before 0.1 exists, there is nothing to run.
- `gh` (GitHub CLI) is installed and logged in (checked 2026-12-05). CI runs only on pull
  requests to `main`, so a push to `dev` starts nothing; `gh pr create --base main --head
  dev` does.

## Layout
`PLAN.md` section 5 is the map. Short version: `crates/core` (library, no network),
`crates/serve` (axum server), `crates/cli` (the `ccboard` binary), `app/src-tauri`
(desktop shell), `app/src` (the React board, one folder per pane under `panes/`),
`sdk/pane-sdk` (phase 8), `docs/`, `tests/fixtures/`.
