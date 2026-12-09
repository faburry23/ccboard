# ccboard — notes for Claude Code sessions in this repository

## What this is
A desktop monitor for Claude Code sessions: Rust core, Tauri 2 shell, React board.
`docs/SPEC.md` is how it works; `TODO.md` is what is open. Read SPEC fully once before
writing code; read TODO at every session start.

## The documents
One question, one place. If you are about to write the same fact in two files, link instead.

| File | What it answers | Who updates it, when |
|---|---|---|
| `TODO.md` | What is open, in what order, waiting on whom. **The only file with status (checkboxes).** | Every commit that finishes or adds work |
| `docs/SPEC.md` | How the product works (sections 1–17, Appendices A–E) | A commit that changes behaviour the spec describes |
| `docs/DECISIONS.md` | Why something differs from SPEC or was chosen when SPEC was silent | Append one line; never rewrite old ones |
| `docs/plans/*.md` | The detail of open work: `next.md` (the current order of work, how each phase is done), `steps.md` (open steps), `owner-notes.md` (backlog), `issues.md` | When the plan changes; delete a section when its work is done |
| `docs/archive/*.md` | History: steps done (`phases.md`), finished reviews, `PARITY.md` | **Never.** Read for history and for a done step's "Done when"; never edit it |
| `docs/help/` | The in-app help screen (bundled into the board) | A commit that changes what the user sees or presses (SPEC 13, rule 13) |
| `docs/*.md` (others) | Reference for strangers: LOG_FORMAT, SCHEMA, PROTOCOL, SECURITY, EXPORT, MEASURE, PANES, USER_PANES | When the thing they describe changes |
| `README.md`, `CHANGELOG.md` | For users: what it is, how to install; what changed | CHANGELOG with every user-visible change |

**Old names** in code comments and older documents still resolve: "PLAN 3.3" / "PLAN
Appendix D" = the same number in `docs/SPEC.md`; "PLAN 18" / "Decisions 1.5" =
`docs/DECISIONS.md`; "PLAN 14" or a step id like "9.6" = `docs/archive/phases.md` (done)
or `docs/plans/steps.md` (open); "additions N.M" = SPEC Appendix E.N.M; "review.md B.n",
"PARITY.md" and the `docs/review/…` files = `docs/archive/`; "issues.md N" =
`docs/plans/issues.md`.

**Before each commit, the docs checklist:** TODO.md (tick or add); SPEC if behaviour
changed; DECISIONS if you chose something SPEC did not say; `docs/help/` if the user sees
it; CHANGELOG if a user would notice. A plan file whose work is all done moves to
`docs/archive/` with the archive header.

## The reference project
`ccboard` was rebuilt from `ccview`, a Python tool. That project is gone (removed
2026-12-07) and nothing here needs it: SPEC's `ref:` paths are provenance only.
`tests/fixtures/*.jsonl` (made-up, scrubbed) and `docs/LOG_FORMAT.md` (the verified log
format) were copied from it; the code and its tests are the reference now.

## The decisions are made
The stack is final: Rust core, Tauri 2 shell, React board, one WebSocket transport
(SPEC section 4, DECISIONS). Do not compare alternatives or propose other stacks.

## Session start
1. `git status` and `git log -3 --oneline`.
2. Read `TODO.md` and take the first unticked item under "Next for Claude". If that
   section is empty, ask the owner what comes next; do not pick from the backlog yourself.
3. Say in one line which item you are starting. Do that item and only that item.

## Rules that are never broken
- **A question from the owner gets an answer, not work.** When the owner asks a question
  ("is there a way to…?", "can it…?", "what do you think about…?"), answer it, propose what
  you would do, and ask whether to start. Change nothing until the owner says yes. Only a
  plain instruction ("do X", "fix Y") is permission to start.
- **One step = one commit**, subject starting with the step id, tests included, its
  line ticked in `TODO.md` in the same commit. `make lint && make test` must exit 0 first.
- **Work on `dev`.** Commit there at every step; **push only when the owner says so**
  (owner, 2026-12-08: pushes while a pull request was open restarted CI again and again).
  **"Push" means push and open the pull request** from `dev` to `main` (or keep the open
  one) in the same go (owner, 2026-12-09); CI runs on it (Linux, macOS, Windows). `main`
  changes only through that pull request. **Merge only when the owner says so**, with a
  merge commit, never a squash, so each step keeps its commit.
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
- **Do not redesign.** If SPEC does not say how, do the simplest thing that meets the
  item's "Done when" list and append one line to `docs/DECISIONS.md`.
- **Stop and ask the owner** when a "Done when" item cannot be met, a test is flaky,
  a real log differs from `docs/LOG_FORMAT.md`, or you need something only the owner
  has. Report the exact command and the exact error.
- **No fixed sleeps in tests.** Wait on conditions with a timeout.
- **A test never depends on the clock or on a file's mtime.** Set every time explicitly
  (`set_mtime`, a `now` parameter). `fs::copy` keeps a fixture's mtime on macOS, and a test
  that read it as "recent" passed for a day and then failed for good (archive/review.md, A).
- **No new dependencies** outside SPEC section 4 without a line in `docs/DECISIONS.md`.

## Environment (checked 2026-11-28 on the owner's Mac)
- Rust 1.100 stable via rustup; `cargo-deny` installed (`cargo deny check bans`).
- Node 22, pnpm 9 (via corepack). The Tauri CLI is a project dependency: use
  `pnpm -C app tauri dev` / `pnpm -C app tauri build`, never a global install.
- Xcode command line tools present.
- `make dev | test | lint | fmt | build | measure` are the only commands you need.
  `make test` prints a line per test binary or file and names what was ignored or failed;
  the full output is in `target/test.log` (`make test-verbose` prints it as before).
- `gh` (GitHub CLI) is installed and logged in (checked 2026-12-05). CI runs only on pull
  requests to `main`, so a push to `dev` starts nothing; `gh pr create --base main --head
  dev` does.
- The repository moved on 2026-12-07 to `~/Desktop/Development/Rust/ccboard`. Builds
  compile absolute paths in (`CARGO_MANIFEST_DIR`, pnpm's `.bin` shims): after a move,
  `cargo clean` and `pnpm -C app install`, or tests fail with "No such file or directory".

## Layout
`docs/SPEC.md` section 5 is the map. Short version: `crates/core` (library, no network),
`crates/serve` (axum server), `crates/cli` (the `ccboard` binary), `app/src-tauri`
(desktop shell), `app/src` (the React board, one folder per pane under `panes/`),
`sdk/pane-sdk` (phase 8), `docs/`, `tests/fixtures/`.
