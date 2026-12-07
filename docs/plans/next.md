# The next phases: FLW-4 to React 19

> **Live plan**, written 2026-12-07 for the sessions that come next, in the order the owner
> set. Status lives only in [TODO.md](../../TODO.md) ("Next for Claude"); this file says how.
> When a phase is done, delete its section here and tick its line there, in the same commit.

Ten phases, one at a time, in this order: **FLW-4**, **FLW-5**, **merge to main**, backlog
notes **6**, **5**, **4**, **8**, **9**, then the upgrades **notify 9** and **React 19**.
Each phase is one or more commits; each commit is green (`make lint && make test`) and
carries its documents (CLAUDE.md, "Before each commit, the docs checklist").

## 0. How to work this plan (read first, every session)

1. `git status` (clean, on `dev`), `git log -3 --oneline`, read `TODO.md` "Next for Claude".
   The first unticked line names the phase; open its section here and, for FLW-4 and FLW-5,
   its step in [follow.md](follow.md). Say in one line which step you start. Do that step only.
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
6. `git push` after each green commit: `dev` is the branch; pull request #23 (draft) runs
   CI on every push. **Never push to `main`; never merge #23 except in phase 3.**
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

## 1. FLW-4 · The window's lock

The design is [follow.md](follow.md) **FLW-4** (items 1–5, Tests, Done when): follow it
exactly. This plan splits it into four commits so each is small; `follow.md`'s "one commit
per step" yields to that here.

Where things are today (2026-12-07):
- `app/src/store/store.ts`: `live: LiveSession[]` (~line 54) and `pinned: string | null`
  (~57) with their defaults (~140). `pinned` becomes the lock.
- `app/src/shell/Strip.tsx` `SessionRows`: the `back` effect (~lines 45–54) that follows
  live again when the pinned session leaves `live` is the behaviour FLW-4 item 2 removes;
  `if (live.length < 2) return null` (~55) is the "rows only with two running" rule.
- `app/src/transport/live.ts` `liveSubscribe()`: the frame the board sends to follow live.
  `crates/core/src/protocol/frames.rs` ~58: the `subscribe` frame already has
  `session: Option<String>`; `crates/core/src/protocol/hub.rs` `subscribe` (~852) takes it.
  No core change should be needed; if one is, stop and say which.
- `app/src/shell/Screens.tsx`: the Sessions screen's rows and their actions (Replay).
- `docs/help/10-start.md` has the following section (around "follow again").

Commits:
- **FLW-4a** the lock in the store and the strip: `pinned` kept when its session leaves
  `live`; the `back` effect removed and `Strip.test.tsx`'s "the pinned session is gone …
  follows live again" test changed to the new rule; rows shown whenever a running session
  is not the one on the board; a "follow newest" menu item next to Follow all clears the
  lock. Saved in `localStorage` under one key; at start, used only while that session is in
  `live` (item 1).
- **FLW-4b** the ended banner (item 3): shown when the session on the board was in `live`
  and no longer is: "This session ended · go to <project> · stay" (the most recently active
  running one), or "This session ended" alone. "go to" subscribes that session and locks.
  FLW-5 later decides whether the banner asks or the window moves by itself; here it asks.
- **FLW-4c** the Sessions screen: **Follow** first on a running session (a live `subscribe`
  with `session: <id>`, locks), Replay for every row (item 4).
- **FLW-4d** back to live goes to the lock (item 5): `liveSubscribe` takes the lock; the
  three callers pass it. Help updated (10-start.md: the lock, "follow newest", the banner).
- Done when: follow.md FLW-4's tests pass, and its Done-when holds. Tick FLW-4 in TODO.md.

## 2. FLW-5 · The two settings

The design is [follow.md](follow.md) **FLW-5**, as amended by the owner's notes 18 and 19
([owner-notes.md](owner-notes.md)): defaults are **`ask` and `ask`**; `stay` on an ended
session keeps its conversation on the board, readable like a replay; the new-session
question is designed with a third answer, **New window**, not shown until note 10 (more than
one window) exists.

Where things are today:
- Setting keys are string constants in the core, e.g. `crates/core/src/protocol/notify.rs`
  ~97 `pub const IDLE_MINUTES: &str = "notify.idle_minutes"`. Add `follow.on_new_session`
  and `follow.on_session_end` the same way (their module: `crates/core/src/follow/`, or
  next to the other keys if they live in one place; look first).
- The Settings screen is `app/src/shell/Screens.tsx`: defaults (~34, `follow_again_seconds:
  20`), reading (~65), the row (~577 `Follow again after (s)`). Add two rows next to it,
  each a three-way choice.
- `LiveSession` carries `pid` since FLW-2 (`app/src/store/types.ts`): the `/clear`
  continuation (same `pid`, new id) uses it.
- Help: `docs/help/10-start.md` (following) and `50-notifications.md` (settings table).

Commits:
- **FLW-5a** the two settings: keys, defaults, Settings rows, `ccboard config export` carries
  them (it carries every setting; a test that the two are in the export).
- **FLW-5b** continuations (item 2): same `pid` new id, and same folder after an end:
  followed at once whatever the settings, the lock moving with them.
- **FLW-5c** a new session (item 3): `switch` / `ask` ("New session in <project> · Switch ·
  Stay", one at a time) / `stay`; nothing when locked. The third answer exists in the code
  path as "new window" and is hidden behind a constant until note 10.
- **FLW-5d** the session on the board ends (item 4): `switch` / `ask` (FLW-4b's banner) /
  `stay` (the ended conversation stays, "ended" in the strip). Help and CHANGELOG.
- Tests: follow.md FLW-5's list; frames pushed by hand, no timers.
- Done when: follow.md FLW-5's Done-when, with `ask` for both defaults: with no setting
  saved, a new session in another folder asks and Stay keeps the board; an `/exit` of the
  session on the board asks, and Stay keeps it readable.
- After FLW-5d: delete FLW-4 and FLW-5 from `follow.md` (its sections 1–5 become history:
  move the file to `docs/archive/follow.md` with the archive header), tick FLW-5 in TODO.md.

## 3. Merge `dev` into `main`

Only here, and only with FLW-4 and FLW-5 ticked.
1. `git push`; wait for #23's checks: `gh pr checks 23 --watch`. All green, including
   `bench`. A red check is a stop: fix on `dev`, push, wait again.
2. `gh pr ready 23`, then `gh pr merge 23 --merge` (a merge commit, never squash). If the
   owner is present, ask before merging; if the owner told you to merge in this session,
   merge.
3. Afterwards: `git fetch origin && git log --oneline -1 origin/main` shows the merge
   commit. Dependabot alert #16 (minimatch) closes by itself; check with
   `gh api 'repos/faburry23/ccboard/dependabot/alerts/16' --jq .state` (expect `fixed`).
   Open a new draft pull request `dev → main` the same way #23 was opened, so CI keeps
   running on `dev` (`gh pr create --base main --head dev --draft --title "dev: …"`).
4. `CHANGELOG.md`: nothing to do unless a release is cut; the owner decides releases.

## 4. Note 6 · A dangerous command behind a prompt is announced before the approval

Read [owner-notes.md](owner-notes.md) **note 6** whole. The fix is in
`crates/core/src/protocol/notify.rs`, `Notifier`: `status()` (~185–210) sends the approval
notice; `events()` (~299–340) holds a danger finding for a call without a result
(`self.held`). The race: the status file says `NeedsApproval` one tick before the call's
line arrives, so `status()` sends a plain "Needs approval" with no held finding, and the
finding goes out only after the result.
- Do: in `events()`, when a danger finding arrives for a call with no result **and the last
  state given to `status()` was `NeedsApproval`** (keep that state in the `Notifier`), send
  "Needs approval · a dangerous command (commands pane)" at once, keyed `call:<id>` through
  `once()` so the prompt that did carry it sends nothing more. Do not change the
  no-prompt path (B.17).
- Test (`crates/core/tests/hub.rs`, next to `a_fast_dangerous_command_without_a_prompt_notifies`):
  status `waiting` / `permission prompt` first, the risky call's line one tick later; one
  "a dangerous command" notice goes out before any result, and only one in all.
- Done when: the test fails on today's code and passes after; the existing notify tests
  still pass. Tick note 6 in TODO.md (the backlog list; add `[x]`-free wording: delete its
  line and say so in the commit). Note 6's section in owner-notes.md is deleted.

## 5. Note 5 · `server_tool_use` and `advisor_tool_result` blocks

Read **note 5**. Two block types the adapter counts as drift.
- Where: `crates/core/src/adapter/claude/assistant.rs` ~12 `ASSISTANT_BLOCKS` and the match
  on block types (~60–75) for the assistant side (`server_tool_use`); the user side's
  content blocks (`tool_result` is matched somewhere under `crates/core/src/adapter/claude/`,
  find it) for `advisor_tool_result`.
- Do: accept both without a drift count. For `server_tool_use`, a `Notice` with kind
  `server_tool` and the tool's `name` as text (never its `input`). For `advisor_tool_result`,
  nothing kept (its content is encrypted): accepted and dropped. Key on the block type, not
  on the word "advisor".
- Fixture: a made-up line of each in `tests/fixtures/mixed.jsonl` or a new
  `tests/fixtures/server_tools.jsonl` (shapes from note 5, invented values). A row for each
  in `docs/LOG_FORMAT.md` §11 (the shapes table). `tests/expected/*` regenerate if the
  fixture changed them (`dump-frames`, see the test that compares them: it says how).
- Test: `crates/core/tests/adapter.rs`: the two lines parse with zero drift; the notice
  carries the name and no input. Then `CCBOARD_REAL_LOGS=1 cargo test -p ccboard-core
  --test real_logs -- --nocapture`: it must be green (it printed these two as unknown on
  2026-12-05). If it prints another unknown shape, write it down (keys and types only) and
  stop.
- Done when: both tests green, LOG_FORMAT updated, PROTOCOL.md if the notice kind is new on
  the wire (it is: list it where notice kinds are listed). Delete note 5.

## 6. Note 4 · A background agent launched without `run_in_background` shows "running"

Read **note 4** whole; it has the survey's findings. The fix is in
`crates/core/src/adapter/claude/background.rs` `from_result` (~12–50): the arm
`"Agent" | "Task" if flag(input, "run_in_background")` needs the input flag.
- Do: know a launch by its **result**: the `tool_result` text starts with "Async agent
  launched successfully" (the one sign known to be there), or the input flag (keep it).
  Then the same `BackgroundStart` keyed by the call's id. The `<task-notification>` with
  that `<tool-use-id>` ends it, as today.
- Survey fix (same commit or the next): `crates/core/tests/real_logs.rs`'s LEAD-1 counter
  counts the JSON `true` only; count the string `"true"` too, and print the notified calls'
  result **lines'** `toolUseResult` keys (types, never values).
- Fixture: a launch without the flag in `tests/fixtures/agents.jsonl` (made up), and its
  notification. `docs/LOG_FORMAT.md` "Background agents": the flag is not always there.
- Test: `crates/core/tests/adapter_part3.rs` or `state/background.rs`: such an agent is
  running until its notification; fails on today's code.
- Done when: the test passes; the agents pane's test (`app/src/panes/agents/agents.test.tsx`)
  still passes; `tests/fixtures/frames/agents.json` regenerated if the fixture changed.
  Delete note 4.

## 7. Note 8 · `secret-assignment` reports code declarations

Read **note 8**. The rule is in `crates/core/src/export/redact.rs` `SECRET_RULES`
(`"secret-assignment"`, ~57 and ~76; two entries, one per form).
- Do: the name must look like an environment variable: upper case, digits and `_` only,
  matched **case-sensitively** (drop the `i` flag for the name part; keep it where the
  value is concerned). Lower-case `key: value` lines stay with `secret-field` and the
  random-token rule. Do not try to recognise types; the case rule is enough and simpler.
- Test (`crates/core/src/export/redact.rs` tests and `crates/core/tests/watchers.rs`):
  `tokens: bool,`, `password: String`, `token: string;` find nothing; `API_TOKEN=abc123`,
  `export DB_PASSWORD="hunter22"`, `SECRET_KEY: s3cr3t`, `-API_KEY=old` still found.
- Done when: the tests pass; a Decisions line (the rule now departs from the reference's
  `redact.py`: case-sensitive names); `docs/EXPORT.md` if it describes the rule. Delete
  note 8.

## 8. Note 9 · Install hook… from outside /Applications

Read **note 9**. **Owner decides first:** refuse, or ask ("the hook would point into a
folder that can change; move the app to Applications first?"). Stop and ask the owner
before coding; the default to propose is **ask**, since the owner may want a dev build's
hook on purpose.
- Where: `app/src-tauri/src/hook_menu.rs` `refusal` (~105) refuses a translocated app and
  a missing program; the Install flow that calls it.
- Do (if "ask"): when the app's path is not under `/Applications` or `~/Applications`, the
  install dialog says so and offers Install anyway / Cancel. Refuse stays as it is for the
  two cases it has.
- Test: `hook_menu.rs` tests, next to `install_is_refused_without_the_command_or_from_a_translocated_app`:
  a path under `/Users/me/dev/target/release/…` gets the warning text; `/Applications/…`
  and `/Users/me/Applications/…` get none. Help `40-screens.md` (the Help menu's items) if
  the wording shows there.
- Done when: the tests pass; 9.6's owner check in TODO.md is unchanged. Delete note 9.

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
   and the hub tests; CI's three systems through #23's successor (push and watch
   `gh pr checks`). Windows is the one to watch: ReadDirectoryChanges quirks.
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

The remaining backlog (notes 1, 3, 7, 10, 11, 15, 16, 17, 18, 19), the other upgrades and
the owner's own checks are in TODO.md. The owner picks what comes next.
