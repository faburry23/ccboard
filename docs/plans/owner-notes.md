# Owner's notes from testing the builds

> **Live detail.** Each note is a backlog item in [TODO.md](../../TODO.md), which tracks its
> status; this file keeps what was seen and what is wanted. Notes 12–14 are planned in
> [follow.md](follow.md).

## Notes of 2026-12-05

Issues found while building and trying the app after the 2026-12-05 fix plan (commits
720908e to 38b5bfd on `dev`). Nothing here is fixed yet; each note says where, what was
seen, and what is wanted.

## 1. Build warning: the main JavaScript file is over 500 kB; load the games separately

- **Seen:** `vite build` warns "Some chunks are larger than 500 kB after minification":
  `dist/assets/index-*.js` is 534 kB (172 kB gzip). `uPlot` (the plot pane's charts) is
  already a chunk of its own (52 kB).
- **Wanted:** the Runner and Snake games loaded only when a game pane is opened, not with
  the rest of the board.
- **For the fixer:** the games are about 670 lines of source
  (`app/src/panes/games/{common.tsx,runner/,snake/}`), a small part of the 534 kB, so
  splitting them alone will probably not clear the warning. Measure first which packages
  take the space (a source-map breakdown of the bundle). PLAN §15's budget that this
  touches is "launch to first frame under 0.5 s warm, 1.5 s cold". If the warning stays
  after the split, raising `build.chunkSizeWarningLimit` a little with a Decisions-log
  line keeps it as a tripwire for real growth.

## 2. `make build` builds the board twice

- **Seen:** the whole `vite build` output, the size warning of note 1 included, is
  printed twice during one `make build`.
- **Why:** the board (the app's interface: the React screens and panes) is compiled from
  TypeScript into `app/dist`. The Makefile does it first, and that one is needed: the
  `ccboard` command, compiled next, bakes a copy of `app/dist` into itself (Makefile
  comment, review SYS-23). Tauri then does it again before packaging the `.app`, because
  `app/src-tauri/tauri.conf.json` says `"beforeBuildCommand": "pnpm build"` (so that
  `tauri build` works on its own). Same source, same files: the second run only costs a
  few seconds and repeats the output.
- **Wanted:** one board build per `make build`.
- **For the fixer:** set `beforeBuildCommand` to empty in `app/src-tauri/tauri.sidecar.json`
  (today it holds only `externalBin`). Only `make build` and `release.yml` merge that file
  in, and both build the board themselves first (checked: `release.yml` runs
  `pnpm -C app build` at line 49, before `cargo build --release -p ccboard` at line 54),
  so the release, which builds it twice today too, gets the same fix. `make dev` and a
  plain `tauri build` do not use the file and keep building the board through Tauri.

## 3. Tests that depend on time, CPU or memory: test the work, not the clock

- **Seen:** the owner has met tests that fail on timing or load (which ones: to be noted
  as they happen; none failed in the 2026-12-05 runs).
- **Wanted:** tests that check what a time, CPU or memory budget stands for through a
  variable that does not depend on the machine.
- **Where things are (checked 2026-12-05):**
  - Already kept out of `make test`: the wall-clock and memory budgets are `#[ignore]` and
    run only in `make bench` (and the `bench` CI job, `CCBOARD_BENCH_SLACK` 1.5):
    `replay_speed.rs` (220 MB replay, first frame), `store.rs`
    `search_over_a_hundred_sessions_is_fast` (100 ms), `cli.rs`
    `the_hook_answers_in_under_500_ms`, `memory_owners.rs`.
  - The one wall-clock assertion inside `make test`: `crates/core/tests/query.rs`
    `a_query_that_never_ends_is_stopped_after_five_seconds` asserts 5 s ≤ elapsed < 7 s,
    so a busy machine can fail it, and it costs 5 s every run. Better: the time limit as a
    parameter of `query_readonly` (the five seconds stay the default), the test at about
    100 ms, asserting only `TooSlow` and that the connection still works.
  - Already of the robust kind: the `hub_slow_*` tests (a named pipe blocks until the test
    releases it), the git timeout test (a `sleep 5` killed at 100 ms).
- **For the fixer, work-based companions to the bench budgets**, cheap enough for
  `make test`: search uses its index (`EXPLAIN QUERY PLAN`, or rows visited), a replay
  reads each byte of the log once (bytes read counted), what the hook reads and opens on
  a plain start (to be listed from `crates/cli/src/hook.rs`, then pinned), the locator
  stats each log once per poll (counted through the injectable `times` hook). The wall-clock numbers stay in `make bench` as measurements.
- **Memory: the live heap, not RSS (the 9.7 history, 2026-12-03).** RSS mixes our code
  with the allocator and the system: on the 228 MB log the program's live heap peaked at
  112 MB, while RSS grew by 322 to 337 MB with macOS's malloc (it keeps and fragments
  what 30,000 parsed lines used) and by 187 MB with mimalloc, hence mimalloc in the two
  programs and the 250 MB budget (commits ed406cd, d41589a, ca03fc3; Decisions log
  2026-12-03 · 9.7). The same day, a comparison across two machine states read mimalloc
  as 70 % slower, which back-to-back runs disproved. The variable that does not depend on
  the machine is already there: `crates/core/tests/memory_owners.rs` has a counting
  allocator (live bytes and their high-water mark, stage by stage), and it found the
  real causes (the catch-up holding every parsed event, the `calls` slice keeping whole
  outputs). But it only prints: "a measurement, not a check", `--ignored`, release
  only. The pass/fail memory test is RSS: `replay_speed.rs`
  `a_first_subscription_to_a_220_mb_log_stays_small` (growth under 250 MB, `make bench`).
- **Wanted from that:** a check on the live heap's high-water mark of a first
  subscription to a synthetic log (`common::write_big_log`, small enough for
  `make test`), under a fixed number tied to the ring's bound, so a change that holds
  more data fails on any machine and allocator; the RSS test stays in `make bench`, as
  what the user sees. For time, the same idea: count work (bytes read, events cloned,
  allocations) rather than seconds; the 9.7 fix itself was "every event cloned into the
  ring before it is trimmed", a count.

## 4. A subagent sent to the background still shows as "done" in the agents pane

- **Seen:** subagents start, and the agents pane says they are done as soon as they go to
  the background, while they are still working (the bug LEAD-1 was about, 2026-12-02).
- **What LEAD-1 fixed (and the 2026-12-05 review confirmed):** an agent that Claude
  *launches* in the background: an `Agent`/`Task` call with `run_in_background: "true"`.
  Its launch result ("Async agent launched successfully…") becomes a `BackgroundStart`
  (`crates/core/src/adapter/claude/background.rs`, `from_result`), and the pane takes its
  state from that task until the `<task-notification>` (`<tool-use-id>` = the call's id)
  ends it (`app/src/panes/agents/index.tsx`, `agentsOf`, `stateOfTask`).
- **The gap (owner, 2026-12-05: the agents were launched in the background by Claude, not
  moved there):** Claude Code now launches agents in the background *without*
  `run_in_background`. Seen in the very session that wrote these notes: none of its
  `Agent` calls passed the flag, and every one was answered at once with "Async agent
  launched successfully … The agent is working in the background", its end coming later
  as a `<task-notification>` with `<task-id>` and `<tool-use-id>` (the launching call's
  id). LEAD-1's fix (`from_result`'s arm `"Agent" | "Task" if flag(input,
  "run_in_background")`) needs the flag, so: no `BackgroundStart`, the launch result
  reads as an ordinary end (`stateOf` says done), and the notification finds no task to
  end and is dropped. The owner's survey of 2026-12-03 (LOG_FORMAT.md, "9 of 9" launches
  with the string `"true"`) was of an older Claude Code, or of launches that did pass it.
- **Fix direction:** know a background launch by its *result*, not its input. Prefer a
  key of `toolUseResult` if the result has one (an agent id, a status, an async flag:
  unknown until surveyed), else the result text "Async agent launched successfully";
  keep the input flag as one more sign. Then the same `BackgroundStart` as today (keyed
  by the call's id, which the notification names as `<tool-use-id>`).
- **Needed first (keys and types only, never values; CLAUDE.md):** the shape of such a
  launch's result line and `toolUseResult`. The real-logs survey
  (`CCBOARD_REAL_LOGS=1 cargo test -p ccboard-core --test real_logs -- --nocapture`)
  prints keys and JSON types, never values (it asserts so), and already gathers it: for
  every call a `<task-notification>` names, the call's shape and its result's
  (`notified_call_shapes`, `notified_result_shapes` in `crates/core/tests/real_logs.rs`).
  These launches show there as notified `Agent` calls without `run_in_background`.
- **The owner's survey, 2026-12-05 (real_logs, keys and types only), confirms it:** of
  the 97 ids that `<task-notification>`s name, 15 are `Agent` calls, in three input
  shapes: `{description, subagent_type, prompt, run_in_background: string}` (the flag,
  as LEAD-1 expects), `{description, subagent_type, prompt}` and `{description, prompt,
  subagent_type, model}` (no flag: the ones LEAD-1 misses). Their `tool_result` blocks
  are `{tool_use_id, type, content: array[{type, text}]}` (the launch text) or
  `{tool_use_id, type, content: string, is_error: bool}` (a failed launch). Not yet
  known: the result *line*'s `toolUseResult` keys; the survey's "backwards" part prints
  the blocks, not their lines. Until it does, the text is the sign that is known to be
  there.
- **The survey itself:** its LEAD-1 counter says "Agent/Task calls with
  run_in_background: true: 0" because it counts the JSON `true` only; real launches
  write the string `"true"` (and Bash a JSON bool). Count both, and print the lines of
  the notified calls' results too.
- **For the fixer, then:** the result-based check in `from_result`, the shape in
  LOG_FORMAT.md (the "Background agents" paragraph says the flag is always there), a
  made-up launch without the flag in `tests/fixtures/agents.jsonl`, and a test that such
  an agent shows as running until its notification, failing on today's code.
- **Related, not the case seen:** an agent moved to the background while it runs
  (Ctrl+B) would hit the same gap, and the same result-based check may cover it; the
  survey output will show whether its result looks the same.

## 5. Two block types the adapter does not know: `server_tool_use` and `advisor_tool_result`

- **Seen:** the real-logs test (`CCBOARD_REAL_LOGS=1 cargo test -p ccboard-core --test
  real_logs -- --nocapture`, 2026-12-05) fails: 69 logs, 1 with problems, and two unknown
  shapes: `block:server_tool_use: {"type", "id", "name", "input": object{}}` and
  `block:advisor_tool_result: {"type", "tool_use_id", "content": object{"type",
  "encrypted_content"}}`.
- **Where from:** almost surely the session that wrote these notes, which called the
  `advisor` tool: a tool that runs on the API's side, so the assistant's message holds a
  `server_tool_use` block and the result comes back as an `advisor_tool_result` block
  with encrypted content.
- **Wanted:** both known to the adapter (`crates/core/src/adapter/claude/assistant.rs`, the
  content blocks): at least taken without a drift count; perhaps a notice ("asked the
  advisor") for the call, never the encrypted content. Other server-side tools may write
  `server_tool_use` too, so key the result on its block type, not on "advisor". A
  made-up line in a fixture, a row in docs/LOG_FORMAT.md §11, and the real-logs test
  green again.
- **Also from that run, for TODO.md's "Phase 5, unverified":** `<bash-input>` (×2) and
  `<bash-stdout>` (×2) are now in the owner's logs, so ADP-2's bash-mode handling meets
  real data; `<bash-stderr>` alone and `<local-command-stderr>` are still unseen.

## 6. A dangerous command behind a permission prompt is announced only after it ran

- **Seen (2026-12-05, B.17's check):** Claude ran `rm -rf ~/ccboard-check-does-not-exist` (the
  folder does not exist); the owner's permission rules ask before any `rm -rf`, even in
  auto mode. Two macOS notifications came: first the approval, then, only after the owner
  had agreed and it had run, "ccboard found something" (a dangerous command). The danger
  should have been said *before* approving: that is when it is useful.
- **The design** (`crates/core/src/protocol/notify.rs`, `Notifier`): a danger finding about
  a call with no result yet is held; if a permission prompt opens for that call, the
  approval notification says "Needs approval · a dangerous command (commands pane)" and
  nothing more is sent; with no prompt, "ccboard found something" goes when the result
  comes (or at once when it already came, B.17). Within one tick the order is right:
  `Hub::tick_entry` gives the notifier the batch's events (the finding is held) before
  `send_status` asks for the approval notice (`n.status(…, f.waiting_on(), …)`).
- **Likely cause, a race between two files:** the prompt reaches ccboard through Claude
  Code's live status file (and the hook's wake) a moment before the call's line reaches
  the session log. In that tick the notifier sends a plain "Claude needs your approval"
  (no held finding yet; `waiting_on()` does not know the call, so the key is the
  prompt's time), and marks that prompt as told. The next tick reads the call, the
  finding is held "until its result", and it goes out once the owner has approved and
  the command has run. Plausible, not yet proven: the debug log
  (`CCBOARD_DEBUG=1`) or a test that feeds the status before the call would settle it.
- **Wanted:** the warning before the approval. **For the fixer:** when a danger finding
  arrives for a call that has no result while the live state is `NeedsApproval`, send
  "Needs approval · a dangerous command" at once instead of holding it (once per call, so
  a prompt that did carry it sends nothing more). A hub test: status `waiting` /
  `permission prompt` first, the risky call's line one tick later; the danger is
  notified before any result, and only once.
- **What ccboard cannot do:** it is read-only toward Claude Code, so it can never stop a
  command; with no prompt (auto mode, no rule asking), the command runs at once and the
  warning can only come as it runs or after (B.17). Preventing it is Claude Code's
  permission rules' job, as the owner's `rm -rf` rule does.

## 7. The risk rules: turn them off, downgrade or upgrade them, and find the file at all

- **Seen:** Help → Open data folder shows `archive`, `sessions`, `ccboard.sqlite` (with its
  `-shm` and `-wal`), `debug.log`, `server.json` and `wake`, and no `rules.toml`: the
  file is read only if it exists (`crates/core/src/watch/rules.rs`), nothing creates it,
  and only the help's errors section (docs/help/20-panes.md) and SECURITY.md name it.
- **What exists today:**
  - Built-in rules, compiled in (`crates/core/src/watch/risk.rs`): `RULES` (structural
    checks on the parsed command: `rm-recursive`, `git-push-force`, `git-reset-hard`,
    `git-checkout-dot`, `git-restore-dot`, `git-clean`, the branch delete, `chmod-777`,
    `pipe-to-shell`, `sudo`, `dd`, `mkfs`, `write-device`, `kill-all`, `pkill-any`,
    `write-outside`) and `RAW_RULES` (regexes on the raw line: `sql-drop`,
    `sql-truncate`, `sql-delete-all`, `fork-bomb`). None can be turned off or changed.
  - User rules in `<app dir>/rules.toml`: `[[rule]]` with `name`, `level` (`danger`,
    `caution`), `reason`, and `pattern` or `command` + `flags`. Add only.
  - Notifications: Settings has a switch per kind (approval, question, finished,
    finding, background task), the idle reminder and quiet hours. "finding" is one switch
    for a dangerous command and a secret together.
- **Wanted (owner, 2026-12-05: "an advanced user's tool; do not limit them"):**
  1. Turn the whole rule set off: no risk findings at all (no ☠, no red mark, no
     notification), the commands still shown.
  2. Turn one built-in rule off, by its name.
  3. Change a built-in rule's level: `danger` → `caution` (shown, not notified), or
     `caution` → `danger`.
  4. Add rules, as today.
  5. Notifications per rule as well: a rule that marks the command without notifying.
     And, in Settings, the "finding" switch split into dangerous commands and secrets.
  6. The file easy to find: Settings (or Help) → "Edit rules…" creates `rules.toml` when
     missing, with a commented template that lists every built-in rule by name and shows
     how to turn one off, change its level and add one, then opens it; Help → Open data
     folder then shows it too.
- **For the fixer:** one file, e.g. a `[builtin]` table (`enabled = false` for the whole
  set; `<name> = "off" | "caution" | "danger"`) and a `notify = false` key on a rule
  (built-in or user). Rules have names already (findings carry them in their detail), so
  they are the keys. A rule name the file gives that no built-in has is one message in
  the errors pane, as a broken file is today. Tests: a built-in rule turned off finds
  nothing; one downgraded gives a caution and no notification; the whole set off gives
  no finding. Docs: the help's errors section, SECURITY.md ("what it reads" already lists
  the file), a Decisions-log line (a user can now silence a safety warning: that is the
  owner's call, made here).
- **For the owner to decide:** the same switches for the other watchers: secrets (a rule
  per kind of secret), the success-claim heuristic and the loop detector.
- **Where the user does it (owner, 2026-12-05: an advanced user's settings to play with
  the rule set).** Recommended, and open to the owner's redirect:
  - Settings gets an **Advanced** section: one switch for the whole rule set, then a
    table of the built-in rules (name, what it catches, a level picker off / caution /
    danger, a notify switch).
  - Those choices are **settings** (e.g. `rules.enabled`, `rules.<name>.level`,
    `rules.<name>.notify`), not the file: the settings screen, `settings_put`, live
    updates and `ccboard config export` / `import` already carry settings, so no new
    frame is needed. The watcher reads them from the settings the hub already has.
  - The user's **own rules stay in `rules.toml`** (a form for regexes is a lot of UI for
    little gain): the Advanced section lists them, with the file's error if any, and an
    "Edit rules…" button that creates the file from the commented template (item 6
    above) and opens it.
  - The tradeoff: two places (settings for the built-ins, the file for the user's own).
    The other way, one file the board rewrites, needs new frames for the board to write
    a file and can clash with hand edits. With settings, the `[builtin]` table suggested
    above is not needed.

## 8. A secret reported for a line of code: `tokens: bool,`

- **Seen (2026-12-05):** the errors pane reported "secret assignment in command output
  (turn 12)" for this session. Turn 12 holds no secret: the match is the line
  `        tokens: bool,`, a parameter of `SecretsWatch::scan`, printed by a
  `sed -n 75,130p crates/core/src/watch/secrets.rs` (checked by running the rule over the
  turn's lines: it is the only match).
- **Why:** `secret-assignment` (`crates/core/src/export/redact.rs`, `SECRET_RULES`), meant
  for `.env` and config lines (`API_TOKEN=abc123`), is
  `(?im)^[ \t]*(?:[+\-][ \t]*)?(?:export[ \t]+)?[A-Z0-9_]*(?:PASSWORD|…|TOKEN|…)[A-Z0-9_]*[ \t]*[=:][ \t]*['"]?([^\s'"#]{4,})`:
  the name is case-insensitive (`tokens` counts as `TOKEN`), `:` counts as the
  separator, and any four characters count as the value. So a declaration in code
  (`tokens: bool,`, `password: String`, `api_key: Option<String>`, `secret: &str`,
  `token: string;` in TypeScript) reads as a secret whose "value" is the type. Not from
  STO-18's change (the optional `+`/`-` before the name): this line has neither.
- **Harm beyond the false alarm:** redaction uses the same rule, so a redacted export of
  code turns such a line into `tokens: [REDACTED:secret-assignment]`.
- **Wanted:** no finding (and no redaction) for code declarations; real assignments still
  caught.
- **For the fixer, options:** match the name case-sensitively as an environment variable
  (upper case, digits, `_`), which is the convention of `.env` files, and leave lower-case
  `key: value` (YAML, JSON) to `secret-field` and the random-token rule; or refuse a value
  that is a type (`bool`, `str`, `String`, `string`, `number`, `int`, `Option<…>`, `&…`)
  or that ends in `,` or `;`. Tests: `tokens: bool,`, `password: String`, `token: string;`
  find nothing; `API_TOKEN=abc123`, `export DB_PASSWORD="hunter22"`, `SECRET_KEY: s3cr3t`
  still found. The rule is a port of the reference's `redact.py`: a Decisions-log line for
  the difference. Note 7's switches would let a user turn this rule down meanwhile.

## 9. Install hook… from an app outside /Applications points Claude Code at a path that can vanish

- **Seen (2026-12-05):** the app run from the build folder
  (`target/release/bundle/macos/ccboard.app`, with `CCBOARD_DEBUG=1`) installed the hook
  without a word. `~/.claude/settings.json` now names
  `…/ccboard/target/release/bundle/macos/ccboard.app/Contents/MacOS/ccboard hook` (three
  entries, one with `--carry-over`; only the lines naming ccboard were read, the file can
  hold secrets).
- **As designed today:** `app/src-tauri/src/hook_menu.rs` (`refusal`) refuses only a
  translocated copy (`/AppTranslocation/` in the path: a downloaded, quarantined app run
  in place) or an app whose `ccboard` program is missing (review SYS-2, SYS-6). The build
  folder is neither.
- **The risk:** the next `make build` replaces that program and a `cargo clean` deletes it;
  then Claude Code runs a missing program on every hook event (the SYS-2 situation), and
  the hook's work (pointers, carry-over) silently stops.
- **For the owner to decide:** refuse, or ask first ("the hook would point into a folder
  that can change; move the app to Applications first?"), when the app is not under
  `/Applications` or `~/Applications`. 9.6's check ("from /Applications") stays as it is.
- **For now:** copy the app to /Applications and use Help → Update hook… there, which moves
  the three entries to the new path.
- **Also seen in that run, for TODO.md:** 9.7 on the owner's data: the longest archived
  session (16.3 MB) put the app at 84 MB, 97 MB back on the live session, far under
  "250 MB above idle" (the bench's 228 MB log is much larger than any real session yet).
- **Also seen, unclear yet:** a bookmark right after switching sessions showed "bookmark 1"
  appear and go, in the new session and back on live. A likely reading: a replay just
  started has only turn 1 so far, so `b` with nothing selected marks turn 1, and a second
  `b` unmarks it. To retry slowly before calling it a bug.

## 10. More than one window: two monitors, or two projects at once

- **Wanted (owner, 2026-12-05):** more than one board window in the desktop app: the same
  session on two monitors, or one window per project when Claude works on two.
- **What already works:** the server takes any number of boards; each is a client with its
  own subscription (`subscribe` with a project, a session or `any`). Notifications are
  one per session whatever the number of boards (review PRO-10). Two boards on one
  session share the selected turn (`select` goes to every entry on the same log).
  A second board today: `ccboard serve --no-record` and its address in a browser
  (`--no-record` so the session is not archived twice; the recorder's lock would also
  keep one).
- **What is missing:**
  1. The app has one window, labelled `main` (`app/src-tauri/src/lib.rs`,
     `WebviewWindowBuilder::new(app, "main", …)`); no File → New Window (⌘N). The web
     page pane's child webviews attach to `main` (`shell.rs`, `page_on_main`), and the
     capability names `main` (the board itself uses no IPC, PLAN 4.1).
  2. The layout is saved as one `last` (`app/src/shell/Shell.tsx`, `layout_put` "last"):
     two windows would overwrite each other. One per window (e.g. `last:<window>`).
  3. No "this window follows project X": a window follows `any` or a pin from the strip,
     and a pin ends with its session. A per-window follow target (any, a project, a
     session), kept with the window's layout.
  4. Close: "Close Window hides to the tray" is right for the last window only; the
     others close.
- **For the fixer:** windows `main`, `main-2`, … from the same board address with the
  window's name in it (`&window=2`), so the board keeps its own layout and follow target;
  the tray's "show" brings the last focused one. A test on the board side (two windows'
  layouts kept apart) and a hand check of two monitors.

## 11. Ctrl+O in diffs: show the changes in VS Code, not only open the file

- **Seen:** Ctrl+O on an entry of the diffs pane opens the changed file in the editor at its
  first changed line (`app/src/panes/diffs/index.tsx`, `open_editor` →
  `lib/editor.ts` `openInEditor`, a `vscode://file/<path>:<line>` link). With no entry
  picked it takes the newest change (`lib/jump.ts` `currentOf` falls back to the last).
  To confirm with the owner: whether the entry clicked before Ctrl+O was the owner-notes
  file's own; if not, opening the notes is a bug of its own.
- **Wanted (owner, 2026-12-05):** the changes in VS Code: all that Claude did to that file
  over the session's turns, or at least a choice when Ctrl+O is pressed: open the file at
  this line, diff this turn's change, diff all of this session's changes to the file.
- **Already there:** the review export builds each file's net diff, from its content
  before the session's first change to after the last ("net diff over N changes";
  `crates/core/src/export/review.rs`, `state/versions.rs` `versions`,
  `first_originals_from_log`), and the pane has each change's own diff.
- **Two ways to show it, for the owner to pick:**
  - A `.diff` file: the server writes the unified diff to `<app dir>/diffs/<session>-<file>.diff`
    and the board opens it with the same editor link; VS Code shows it coloured. Nothing
    new is run; the write is in the app's own folder (a SECURITY.md row; old files swept
    with the archive).
  - VS Code's side-by-side diff view: write the before and after files and run
    `code --diff before after`. Nicer, but ccboard would start a program, which it does
    today only for read-only `git`: opt-in in Settings, the program's path checked, and a
    Decisions-log line.
- **For the fixer:** a frame asking the server for one file's diff (a turn's or the
  session's), since the board does not hold the files' contents; the choice as a small
  menu on Ctrl+O in diffs (and in files, for the session's diff); tests for the diff's
  content from a fixture; the help's keys table.

## 12. Following: ask before switching to a new session, and lock onto one

- **Seen (2026-12-05):** a new Claude Code session in another folder; at its first message
  the board moved to it by itself.
- **Today:** the app's window opens with `follow=any` (`app/src-tauri/src/lib.rs`,
  `board_url`), and the locator follows the newest session, without asking. A strip row
  pins another session, but the strip shows rows only while two or more sessions run,
  and the pin ends with that session.
- **Wanted (owner):**
  1. With one window: ask first, "ccboard detected a new session (<project>): switch,
     stay, or open it in a new window?"
  2. More than one window (note 10).
  3. A lock: a window stays on the session the user chose until the user changes it.
- **For the fixer:** the hub knows when following `any` would switch (the locator returns
  another session); instead of switching, tell the board, which asks. A setting: "When a
  new session starts: switch / ask / stay", with "ask" as the default. The lock is the
  window's follow target of note 10, item 3.

## 13. Bug: a session picked in Sessions is replayed, and "back to live" goes to a session that ended

- **Seen (2026-12-05):** the board had moved to a new session in another folder (note 12).
  The owner opened this session from the Sessions screen: it replayed at 10× instead of
  following live. Then the other session was ended with `/exit`, and "back to live"
  went to that ended session, not to the one the owner had chosen.
- **Why, three parts:**
  1. The Sessions screen always opens a *replay* at the picked speed
     (`app/src/shell/Screens.tsx`, `Sessions`' `open`), even for a session still
     running; nothing there follows a session live.
  2. "Back to live" subscribes to `any` again (`app/src/transport/live.ts`,
     `liveSubscribe`), and `any` follows the newest session's pointer or log
     (`crates/core/src/follow/locator.rs`, `poll_any`) without asking whether it still
     runs: the ended session was the newest.
  3. Nothing keeps the owner's choice as the window's session.
- **Wanted:** picking a running session follows it live, and the window stays on it
  (note 12's lock); "back to live" returns to that session; `any` prefers a running
  session, and takes an ended one only when none runs.
- **Worse than it looked (2026-12-05, later):** the owner kept writing in this session,
  restarted the app, and it still opened on the ended one, with no way back. The cause,
  read in the code:
  - The hook writes a session's pointer file on `SessionStart` only
    (`crates/cli/src/hook.rs`; `Notification` and `Stop` only touch `wake`). This
    session started before the hook was installed (earlier the same day), so it has
    no pointer; the other one, started after, has one.
  - `any` (`locator.rs`, `poll_any`, the FOL-1 rule) lets a log beat the newest pointer
    only when the log was *born after* the pointer was written, and once locked, only a
    log born after the lock takes over. This session's log was born hours before the
    other's pointer, so it never wins, however much it writes, and a restart picks the
    same way.
  - Nothing tells `any` that the pointer's session ended.
  So any session started without the hook (before installing it, or with the hook
  failing) is stuck behind a hooked one, and an ended hooked session keeps the window.
- **Fix direction:** base `any` on the sessions that run: Claude Code's live status files
  (`~/.claude/sessions/<pid>.json`: the session id, the folder, the pid, which the
  locator already reads per folder in `live`) give them; follow the most recently active
  running one, pointers only telling which log a session writes. And the hook writes (or
  refreshes) the pointer on `Notification` and `Stop` too, so a session started before
  it gets one at its next turn. A locator test: a session without a pointer, running
  and writing, beats an ended hooked one; a restart picks it too.
- **Workaround meanwhile:** in the folder of the session wanted, `ccboard serve
  --no-record` and its address in a browser: a server started there follows that
  folder's newest session (`poll_project`, which reads the live files), not `any`.

## 14. `/exit` should finish the session in ccboard

- **Today:** the hook is registered for `SessionStart`, `Notification` and `Stop` only
  (`crates/core/src/hook_setup.rs`, `EVENTS`). Claude Code's `SessionEnd` (sent on
  `/exit`, `/clear`, logout) is not, so ccboard learns that a session ended only when
  its live status file goes away, and treats it as any idle session.
- **Wanted (owner):** an `/exit` finishes the session in ccboard. If the board follows it:
  "this session ended: go to <another running session>, or stay to read it". The strip
  and the Sessions screen show it as ended. Replaying it later stays possible.
- **For the fixer:** register `SessionEnd` (the hook writes an "ended" mark next to the
  session's pointer and touches `wake`; Update hook… adds it to existing installs; a
  LOG_FORMAT/SECURITY row); the locator then never prefers an ended session (note 13).

## 15. Replay: jump to a turn or to the end, not only play at a speed

- **Seen:** opening this session from Sessions replays it at 10×; there is no way to go
  straight to a turn, or to the end and then live.
- **Today:** the speed is picked before opening (Sessions), space pauses, and a search hit
  (S) replays at full speed and selects its turn.
- **Wanted:** replay controls: go to the end (the whole session at once, then live if it
  still runs), go to turn N (a list or a slider of turns), step a turn at a time, change
  the speed while it plays.

## 16. Sessions: delete one, keep one, and the database's size

- **Today:** a row of the Sessions screen only opens a replay. Retention (Settings, "Keep
  the archive": days and MB; `ccboard clean`) removes old archived sessions, keeping
  their notes and bookmarks; nothing acts on one session.
- **Wanted (owner):** a right-click on a session: delete it (its archive and its search
  index rows; its notes and bookmarks after a question), and keep it (a "keep" toggle
  that retention skips), perhaps a project's default ("keep this project's sessions").
  Several at once, too.
- **The database's size, for the fixer:** what grows is the archive (a copy of each log)
  and its search index in SQLite. A delete must remove both; the SQLite file only
  shrinks after a `VACUUM` (or with `auto_vacuum = incremental`). The Sessions screen
  already shows each session's size; a total (archive plus database) would help the
  owner judge.
- **Owner's view, recorded:** an advanced user's tool should let the user decide what is
  kept and for how long; retention stays the default for the rest.

## 17. Windows like Word or Excel: a session per window, and split views

- **Wanted (owner):** open an old session's replay in a new window while the live one goes
  on (as a second document), and, in one window, two views side by side: two sessions
  (live or replayed) or two places of one session (as Excel's New Window and Split).
- **Today:** a window's board holds one session (`app/src/store/store.ts`: one `session`,
  its `events`, its `slices`); the layout splits panes, but every pane shows that
  session. Note 10 is about the windows.
- **For the fixer:** windows first (note 10). A split by session needs the board's store
  kept per subscription (the protocol already names one, `sub`, always `"main"` today)
  and each pane bound to a subscription: a deeper change, a phase of its own.

---

## Notes of 2026-12-07

The build with FLW-1 to FLW-3 (commits b0e4516 to 78e598a), the hook from `cargo install`
and `ccboard init` with `SessionEnd`. The late pointer and the `SessionEnd` registration
checked out; these two are about what the board did next.

## 18. A new session in another project became a strip row; the owner wants a window

- **Seen (owner):** with the app following a session, a second Claude Code was started in
  another project. The board did not ask whether to move; the new session appeared as a
  second row in the strip (a "tab"), the board stayed where it was.
- **Today:** `app/src/shell/Strip.tsx` `SessionRows`: one row per running session when
  there are several, a click follows that one. Since FLW-3 `any` stays on its pick, so the
  rows are the only way to another session. The question ("switch / stay") is FLW-5's
  `on_new_session`; "open it in a new window" is written there as coming with note 10.
- **Wanted (owner):** the rows are fine on one screen, and for the owner's own use; windows
  are wanted as well, for two monitors: two windows on the same project (two views of one
  session) or on two projects (notes 10 and 17). When FLW-5's question is built, "new
  window" should be one of its answers, not a later addition.

## 19. `/exit` closed the session on the board; the owner wants to ask, and to keep it readable

- **Seen (owner):** `/exit` in the session made it go away at once. The conversation could
  no longer be reviewed on the board.
- **Today:** two things do it. `Strip.tsx` `SessionRows`: a pinned session that left `live`
  (or is the only one left) sends `liveSubscribe()` and the board follows live again. And
  FLW-2 leaves an ended session out of `live`, so its row goes with it.
- **Wanted (owner):** never close an ended session by itself. Ask ("this session ended: go
  to <other> / stay"), and on stay show the conversation as it was, marked ended or
  disconnected, readable and scrollable like a replay. This changes FLW-5's plan: its
  `on_session_end` default is `switch`; the owner's answer on 2026-12-07 makes the default
  `ask`, with `stay` keeping the ended session on the board.
