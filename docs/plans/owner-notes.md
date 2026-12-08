# Owner's notes from testing the builds

> **Live detail.** Each note is a backlog item in [TODO.md](../../TODO.md), which tracks its
> status; this file keeps what was seen and what is wanted. Notes 12–14 and 19 were built
> as FLW-1 to FLW-5 ([archive/follow.md](../archive/follow.md)) and are deleted here.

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
- **Tested 2026-12-08: not that race.** `crates/core/tests/hub.rs`
  `a_prompt_seen_before_its_dangerous_call_is_announced_before_the_approval` feeds the
  prompt first and the call one tick later: the hub already says "Needs approval · a
  dangerous command" before the result (the call changes the strip's "doing", so that tick
  sends the status again, keyed by the call, and it takes the held finding). It passes on
  the code as it is. Two causes are left, and only a real run tells which:
  1. Claude Code writes the call's line to the log only after the prompt is answered:
     then nothing ccboard reads names the command before the approval (the status file
     says only "permission prompt"), and this cannot be fixed here.
  2. The risky call came with another call in the same message: "the call Claude waits
     on" (`Follower::waiting_on`, the newest without a result) is the other one, the
     prompt's key does not match, and the finding waits for its result.
  What narrows it: the owner's second notification was "ccboard found something", the
  notice `Notifier::events()` sends only when a held danger finding's call gets its result.
  So while the state was `NeedsApproval` and the finding was held, `status()` never ran
  with that call's id: the call's line came after the answer (1), or `waiting_on()` named
  another call (2). It was not sent and missed.
  **Owner's check, 2026-12-08 (the app after #23):** with the owner's rule asking before
  `rm -rf`, `rm -rf ~/ccboard-check-does-not-exist` gave the dangerous-command notice
  **before** the approval, then a "Claude needs approval": the warning now comes in time.
  Pending: the two notices' exact words, to know whether it is one notice carrying the
  danger plus a duplicate plain approval (a small fix), or a separate finding then the
  approval.
  To tell them apart: a `CCBOARD_DEBUG=1` line per notice decision (finding held or sent,
  status sent with its call id) and the owner's `rm -rf` check once more; owner decides.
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

## 9a. A bookmark that came and went (seen with note 9, 2026-12-05)

- **Seen, unclear yet:** a bookmark right after switching sessions showed "bookmark 1"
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

## Notes of 2026-12-08

The owner's test of the app built after #23 (FLW-4 and FLW-5), steps 4a–4f of the test
list, and the debug log. Nothing here is fixed yet (owner: note them, look for causes, do
not work on them). Causes marked "likely" were read from the code, not reproduced.

## 20. The debug log keeps every run since it was first turned on

- **Seen:** `debug.log` held runs from 2026-11-30 to 2026-12-08. For a crash today, the
  November lines only get in the way.
- **Today:** `ccboard_core::paths` appends to one file for ever.
- **Wanted (owner):** one file per start, the last **10** runs kept (5 at least), so an
  app that crashes several times before anyone can export shows every one of them.
- **And when the app cannot even open:** the switch already works without the app (the
  file `debug-log.on` in the data folder, or `CCBOARD_DEBUG=1` on the app's program, or
  the tester kit's `ccboard-debug.command`), but nothing gathers the logs. Proposed: the
  command inside the app, so it works without `cargo install`:
  `/Applications/ccboard.app/Contents/MacOS/ccboard debug on` (the next start writes the
  log) and `… ccboard debug send` (a zip of the last 10 runs on the Desktop: ids and times,
  never conversation text); the troubleshooting help says "cannot open the app? run these
  two and send the zip".
- **What the log should also say (owner, 2026-12-08: machine info, CPU, memory, sizes;
  never the conversation).** Built in this order:
  1. **Crashes:** a panic handler writes the panic and its backtrace to `debug.log` before
     the app dies; a run that did not quit cleanly is marked "ended without quitting" at
     the next start.
  2. **A header at every start:** the version **and git commit** (which build is this?);
     macOS version, Apple silicon or Intel, CPU model and cores, total memory, WebKit
     version; the Claude Code versions seen; where the hook points and which events it
     lacks (paths with `~`, never the user's name); the settings that change behaviour
     (the two follow choices, whether a lock is saved, quiet hours, recording).
  3. **A heartbeat once a minute** (only while the log is on): the app's CPU and memory,
     the board's (WebKit's) memory, windows connected, sessions followed, events held, the
     database's and archive's sizes, and per followed session its log size (bytes, lines),
     turns and how far behind the end ccboard is. The system pane's sampler is reused.
  4. **Why, not only what:** a line per following decision (start, lock put back, row,
     Follow, continuation, switch, the question answered: the board decides these, so it
     sends the server a small "log" frame, a new client frame for PROTOCOL.md); a line per
     notice decision (finding held, sent, carried by an approval, with the call id: what
     note 6 needs); connections opened and lost with their codes.
- **Never in it:** prompts, answers, commands, file names or contents, session titles,
  paths beyond `~`. Session ids, counts, sizes and times only; a test checks the log for
  content, as the real-logs survey checks its own output. Size: about 20 lines a start and
  60 short lines an hour.

## 21. Turning the debug log on should offer to restart (owner's idea)

- **Wanted:** Help → Debug log asks "Turn on the debug log? ccboard restarts to start
  it" and, on yes, restarts the app. Today it ticks and says "from the next start".

## 22. A new session: no question, and its row comes on the left

- **Seen (4b):** `claude` in folder B while the board showed A: no "New session in B ·
  Switch · Stay"; B became a strip row, to the **left** of A's, and the board stayed on A.
- **Likely cause of no question:** the window was locked. A lock is saved as the setting
  `follow.lock` by any strip-row click, Sessions → Follow, or Switch, and the strip puts it
  back at every start while its session runs (FLW-4); a locked window is never asked
  (FLW-5c, by design). So after one click the question almost never comes again, until
  `F`. To check: press `F` (Follow newest session) once, then start a session elsewhere:
  does it ask? Also possible: the app tested was built before FLW-5 (check the build).
  The design question for the owner: should a lock stop the question?
- **More, same day:** with "When a new session starts" set to **switch**, a new session
  in B still left the board on A (B a row, on the left). The app had just reopened on A
  after a restart: the saved lock was back, and a locked window does nothing on a new
  session whatever the setting. That fits the lock as the cause; `F` then a new session
  would confirm it. A proposal for the owner: a lock still asks, and only stops the
  automatic switch.
- **Then the owner pressed `F` and started a new session: still no question.** So the lock
  is not the whole story. Two causes left, from the code: (a) the question is cut off: it
  is drawn in the strip's one line, which never wraps and hides what overflows, and while
  the board's session works the strip also shows what Claude is doing (a long command
  pushes the question past the right edge); (b) a continuation: a new session in the
  **same folder** as the board's, once that one does not run, is followed without a
  question, and `F` may have put an ended session on the board. Asked of the owner: was
  the board's session working; which folder; did the board move.
- **The order:** the hub lists running sessions newest first
  (`follow::live_sessions`, sorted by `started`, descending), and the strip draws them in
  that order. **Wanted:** like tabs: the oldest on the left, a new one added on the right.

## 23. Bug: a session followed before its log exists never shows anything

- **Seen:** a new `claude` in B after the first B session ended: the strip said it was
  working and when it finished, but no pane changed; picking it again did not help; it was
  not in Sessions (`s`) either. Resuming the first B session (`/resume` inside Claude
  Code) worked. `claude --resume` did not (not explained yet; to retry).
- **Likely cause:** Claude Code writes a session's log only once the conversation starts,
  but the board now subscribes to a session by its id as soon as it appears in `live`
  (FLW-5's continuation, Switch, a strip row, Sessions → Follow). The hub's locator
  resolves an id once (`Locator::explicit`, from `poll`'s `Target::Explicit` arm): with no
  `<id>.jsonl` yet it keeps the bare id as the path and never looks again, so the follower
  tails a file that does not exist. The status still works (it comes from Claude Code's
  status file by session id), which matches "working, but no pane reacts". Picking it
  again reuses the same hub entry (`session:<id>`), so it stays broken until the entry
  closes. Sessions lists the archive, which has nothing of a session whose log was never
  read: likely why the newest B did not show there.
- **Fix direction (not done):** an explicit target looks for its log again while the path
  does not exist; a test with a live session whose log appears a tick later.

## 24. Tabs: an ended session's row goes, so Stay cannot be come back to

- **Seen:** after `/exit` in B and **stay**, moving to A's row left no way back to B: its
  row was gone (rows are the running sessions only).
- **Wanted:** the rows behave like tabs: an ended session stays as a tab (marked ended)
  until closed with ×; moving to another tab keeps it, hidden; perhaps a + for a new one.
  With notes 10, 17 and 18 (windows, split views).

## 25. "Follow newest session" and "Follow all" are confusing; how to follow one

- **Seen:** `F` moved to the newest B session; the owner wanted another one and was not
  sure how, nor what "Follow all" does.
- **Today:** a strip row, or Sessions → Follow (a running session), follows a chosen one;
  "Follow all" (`f`) is about scrolling: every paused pane follows its newest entry again,
  nothing to do with sessions.
- **Wanted:** names that say so (e.g. "Resume scrolling in all panes" for `f`), and an
  obvious way to put a chosen session on the board (the tabs of note 24).
