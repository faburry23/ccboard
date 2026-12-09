# The next phases: note 37 to React 19

> **Live plan**, written 2026-12-07, order updated 2026-12-09 for the sessions that come
> next, in the order the owner set. Status lives only in [TODO.md](../../TODO.md) ("Next for
> Claude"); this file says how. When a phase is done, delete its section here and tick its
> line there, in the same commit.

Done and deleted here: FLW-4, FLW-5, the merge to main, notes 6, 5, 4, 8, 9, 23, 22's fix,
20, 24, 34, the pin and its countdown, 31's test button, 21, B, 36, 25 (merged in PR #26,
2026-12-09). The owner's order now (2026-12-09): **note 37** (the zip's `._` files),
**note 39** (Save debug logs…), **Home** (note 35), **the linked board** (note 38),
**notify 9**, **React 19**. Note 22 waits on the owner's check only.
Each phase is one or more commits; each commit is green (`make lint && make test`) and
carries its documents (CLAUDE.md, "Before each commit, the docs checklist").

## 0. How to work this plan (read first, every session)

1. `git status` (clean, on `dev`), `git log -3 --oneline`, read `TODO.md` "Next for Claude".
   The first unticked line names the phase; open its section here (FLW-4 and FLW-5 are
   done: [archive/follow.md](../archive/follow.md)). Say in one line which step you start.
   Do that step only.
2. Read every file a step names **before** changing it, whole. The line numbers given here
   are from 2026-12-07 and may have moved: search for the names, not the numbers.
3. Write the test first when the step gives one, see it fail, then make it pass. A step's
   **Done when** is the bar; nothing more.
4. Before every commit: `make lint && make test`, both exit 0. Then the docs checklist:
   tick or edit `TODO.md`; `docs/SPEC.md` if behaviour it describes changed; one line in
   `docs/DECISIONS.md` if you chose something the plan did not say; `docs/help/` if the user
   sees or presses something new (SPEC 13, rule 13: keys as `{key:<id>}`); `CHANGELOG.md`
   under "Unreleased" if a user would notice.
5. Commit subjects: `Follow: FLW-4a <what>`, `Notes: 6 <what>`, `Deps: notify 9 <what>`. Body:
   what was done, what the tests cover, what was left out and why. End with the
   attribution line the session's reminder gives.
6. **Commit after each green step; do not push until the owner says so** (owner,
   2026-12-08: a push to `dev` while a pull request is open restarts its CI). CI runs only
   on a pull request from `dev` to `main`, opened when the owner asks. **Never push to
   `main`, never merge: the owner merges** (a merge commit, never a squash).
7. **Stop and write to the owner** (in your reply, not in a file) when: a Done-when item
   cannot be met after a real try; a test fails sometimes; a real log differs from
   `docs/LOG_FORMAT.md`; a step says "owner decides"; you would need to read anything under
   `~/.claude/projects`, `~/.claude/sessions` or the app's data folder (never do that; the
   opt-in `CCBOARD_REAL_LOGS=1 cargo test -p ccboard-core --test real_logs -- --nocapture`
   prints keys and types only and is the one allowed look). Report the exact command and
   the exact output.
8. Do not redesign, do not refactor around a step, do not add dependencies outside
   `docs/SPEC.md` section 4 (a Decisions line if you must). Small, boring code; functions
   under 50 lines; comments say why.

## 37. The zip of `ccboard debug send` holds macOS `._` files

`crates/cli/src/debug.rs`, the `ditto -c -k --keepParent` call: add `--norsrc` (it implies
`--noextattr` and `--noacl`; `man ditto`). A test if one fits without macOS-only flakiness.
- Done when: a zip made by `debug send` has no `._` entries (`unzip -l`); TODO ticked.

## 39. Help → Save debug logs…

Detail: [owner-notes.md](owner-notes.md) 39. The app gathers what `debug send` gathers and
saves the zip through the save dialog (the Shell's `save_file`), so the gathering moves
where both the command and the app reach it. SECURITY.md's zip row, help 90, CHANGELOG.
- Done when: the item asks where, the zip lands there with the logs and run marks and no
  `._` files; `debug send` still puts it on the Desktop; TODO ticked.

## 35. Home

Detail: [owner-notes.md](owner-notes.md) 35 (decided 2026-12-09). **Before any code,
restate the decided design to the owner in one paragraph and wait for the yes.** Then
build it in steps, one commit each, and **stop when Home is first visible** for the
owner's test. Use the advisor before the first step.

## 38. The linked board

Detail and steps: [owner-notes.md](owner-notes.md) 38 (decided 2026-12-09, "soon"). The
open questions listed there are the owner's at build time: ask them first. Ask the owner
before rewriting SPEC 3.3 (it says the per-pane behaviour is kept); the Decisions line
goes in that commit.

## 9. notify 7 → 9 (the file watcher)

Read TODO.md "Major upgrades waiting", the `notify` line. Where: `crates/core/Cargo.toml`
`notify = "7"`; `crates/core/src/follow/watch.rs` (`recommended_watcher`, `Watcher::watch`,
`RecursiveMode::NonRecursive`, the `Event` callback); `crates/core/src/protocol/hub.rs` ~80
and ~498 hold a `RecommendedWatcher`.
1. Read notify's changelog for 8.0 and 9.0 (`https://github.com/notify-rs/notify/blob/main/CHANGELOG.md`;
   if the network is not available, `cargo doc -p notify --open` after the bump and read the
   `Watcher` trait and `Event`). Write the breaking changes that touch these three uses in
   the commit body.
2. `Cargo.toml`: `notify = "9"`; `cargo update -p notify`; fix what no longer compiles.
   If notify 9 pulls a crate the core must not have (`make lint`'s network check and `cargo
   deny` tell), stop and report.
3. Behaviour to keep: a folder that does not exist yet is not watched and `watching` is
   false (poll fallback, `POLL_FALLBACK`); a watcher dropped stops; macOS FSEvents and Linux
   inotify both deliver on a file written in a watched folder.
4. Tests that prove it: `crates/core/tests/follower.rs`
   `file_system_notifications_report_a_growing_log`, `status_is_read_once_a_second_unless_woken`,
   and the hub tests; CI's three systems on the next pull request (opened when the owner
   asks; watch `gh pr checks`). Windows is the one to watch: ReadDirectoryChanges quirks.
- Done when: `make lint && make test` green here, CI green on the three systems, a
  Decisions line (the version and what changed). Tick the line in TODO.md.

## 10. React 18 → 19, react-markdown 9 → 10

Read the TODO line. Where: `app/package.json` (`react`, `react-dom` ^18.3.1,
`react-markdown` ^9, `@types/react`, `@types/react-dom` ^18.3; `@testing-library/react` ^16
already supports 19). The SDK (`sdk/pane-sdk`) has no React.
1. Read React 19's upgrade guide (`https://react.dev/blog/2024/04/25/react-19-upgrade-guide`)
   and react-markdown 10's release notes. The board's exposure, checked 2026-12-07:
   `ReactDOM.createRoot` already (main.tsx); no `forwardRef`, `defaultProps`, `propTypes`,
   `react-dom/test-utils`, or `useRef<T>()` without an argument; `act` comes from
   `@testing-library/react` everywhere. **Six uses of the global `JSX` namespace**, which
   `@types/react` 19 removes: `app/src/shell/Search.tsx:51`, `app/src/panes/recap/index.tsx:88`,
   `app/src/panes/diffs/index.tsx:115, 134, 179, 180`. Replace `JSX.Element` with
   `React.JSX.Element` (or `ReactElement` from "react").
2. `pnpm -C app up react@19 react-dom@19 @types/react@19 @types/react-dom@19 react-markdown@10`.
   `pnpm -C app install`. `make lint` (tsc and eslint first), then `make test`.
3. Expect: type errors from the `JSX` namespace (step 1), possibly from `ref` typing and
   from react-markdown's `components` prop types. Fix each at its line; no `any`.
   `console.error` noise about `act(...)` in tests is a sign of a real change in React 19's
   scheduling: read it, do not silence it.
4. Keep `@vitejs/plugin-react` 4, `eslint-plugin-react-hooks` 5, `vitest` 4 and `jsdom` 25
   in this phase; they are separate TODO lines, after this one.
- Done when: `make lint && make test` green, CI green on the three systems, `pnpm -C app
  build` warns of nothing new, a Decisions line. **Then stop and ask the owner to check
  the board by hand** (every pane once, the games, a replay, the settings screen): that is
  part of the TODO line's Done-when and only the owner can do it. Tick the line when the
  owner says so.

## After this plan

The remaining backlog (TODO.md "Backlog"; open questions for the owner: the webhook
reworked as Tailscale (31), macOS file access (40), note 30's fix, ask the advisor which),
the other upgrades and the owner's own checks are in TODO.md. The owner picks what comes
next.
