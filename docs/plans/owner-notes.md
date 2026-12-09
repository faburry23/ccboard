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
  **Changed by the owner, 2026-12-09:** by age and size, not count (logs from weeks ago
  are useless; ten may be too few): 7 days and 50 MB, both in Settings and stated in the
  help ("an open policy builds trust"). Built that day with `ccboard debug on|off|send`,
  and the heartbeat (owner: go), once a minute while the log is on.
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
  (Steps 1 and 2 done 2026-12-09: `core::diag`; the commit from the binaries' build
  scripts; the app adds the web view and the hook, the hub the settings.)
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
  4. **Why, not only what** (the following part done 2026-12-08, first: the board's
     `log` frame, filtered by the hub to short plain facts, and the hub's "running
     sessions changed"; the notice part and connections are still to do): a line per following decision (start, lock put back, row,
     Follow, continuation, switch, the question answered: the board decides these, so it
     sends the server a small "log" frame, a new client frame for PROTOCOL.md); a line per
     notice decision (finding held, sent, carried by an approval, with the call id: the line
     note 6 lacked); connections opened and lost with their codes.
- **Never in it:** prompts, answers, commands, file names or contents, session titles,
  paths beyond `~`. Session ids, counts, sizes and times only; a test checks the log for
  content, as the real-logs survey checks its own output. Size: about 20 lines a start and
  60 short lines an hour.

## 21. Turning the debug log on should offer to restart (owner's idea)

- **Wanted:** Help → Debug log asks "Turn on the debug log? ccboard restarts to start
  it" and, on yes, restarts the app. Today it ticks and says "from the next start".
- **Built (2026-12-09):** ticking it asks (Restart now / Later); Restart now is Tauri's
  `request_restart`, a normal quit (server stopped, run marked clean, single-instance lock
  released) then a start. Turning it off only notifies. Left: the owner's check.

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
- **Found and fixed 2026-12-08 (a third cause, the real one):** the hub sends the running
  sessions right after its welcome, but the board reset its list in Shell's effect, which
  React runs after the connection's first frames: that first list was wiped, so the next
  one, with the new session in it, was taken as the baseline and nothing asked or
  switched, lock or not, at every start and reconnect. The reset now happens as the
  connection opens (`transport/connect.ts`), before any frame. A Strip test reproduces
  it (the list with the welcome kept; a session started after asks).
- **Decided by the owner, 2026-12-08:** a lock means "do not move me by yourself", not
  "do not tell me". A locked window: `ask` asks (Switch moves the lock to the new
  session); `switch` asks instead of moving; `stay` does nothing but the row. And the
  rows run oldest on the left, a new session added on the right. Built the same day,
  with a 🔒 on the locked session (the strip and its row; a click lets go: the owner had
  no way to see whether `F` had worked).
- **Still not asking after `F`, in the app with the welcome fix (2026-12-08):** a second
  cause the tests do not show; the following-decision lines in the debug log are next, to
  see what the board saw.
- **The order:** the hub lists running sessions newest first
  (`follow::live_sessions`, sorted by `started`, descending), and the strip draws them in
  that order. **Wanted:** like tabs: the oldest on the left, a new one added on the right.

## 24. Tabs: an ended session's row goes, so Stay cannot be come back to

- **Seen:** after `/exit` in B and **stay**, moving to A's row left no way back to B: its
  row was gone (rows are the running sessions only).
- **Wanted:** the rows behave like tabs: an ended session stays as a tab (marked ended)
  until closed with ×; moving to another tab keeps it, hidden; perhaps a + for a new one.
  With notes 10, 17 and 18 (windows, split views).
- **Built 2026-12-09:** ended tabs kept (not across a restart) until ×; a click shows the
  ended conversation; closing the one on the board shows the newest running session; a
  resume makes it live again; a `/clear` continuation leaves no tab. **Open:** what a +
  would do (open a session not running, as a tab? something else?): the owner's answer.

## 25. "Follow newest session" and "Follow all" are confusing; how to follow one

- **Seen:** `F` moved to the newest B session; the owner wanted another one and was not
  sure how, nor what "Follow all" does.
- **Today:** a strip row, or Sessions → Follow (a running session), follows a chosen one;
  "Follow all" (`f`) is about scrolling: every paused pane follows its newest entry again,
  nothing to do with sessions.
- **Done (2026-12-09):** the panes' action renamed Catch up: key id `catch_up` (a saved
  `follow` change still applies), View → Catch up (every pane), the marker "catching up in
  N s", Settings → Catch up after, help "Catching up"; the pane prop `atLatest` (board,
  built-in panes, SDK 0.2.0). Unchanged: the `follow.*` settings, `follow=any`.
- **Wanted:** names that say so (e.g. "Resume scrolling in all panes" for `f`), and an
  obvious way to put a chosen session on the board (the tabs of note 24).

## 26. Someday: better notifications (owner, 2026-12-08)

- **Wanted, some day:** notifications that read better, with colours and a different sound
  per kind (an approval, a question, a finished turn, a dangerous command).
- **Seen with note 6's check (closed):** a dangerous command behind a prompt now gives
  "Claude needs your approval · Needs approval · a dangerous command (commands pane)"
  **before** the approval, then a second, plain "Claude needs your approval". The owner
  does not mind the duplicate; it belongs here, with the rest of the notifications' look.

## 27. Someday: a tour on first launch (owner, 2026-12-08)

- **Wanted:** the classic first-run tour: the board darkened except one part, a short
  text, a button to go on; it shows where things are.
- **As discussed:** 5 to 7 steps: the strip (Claude's state), a pane's title row (its
  menu), `Ctrl+p` (the pane menu), a strip row (following and locking a session), Sessions
  (`s`), Settings (`,`), Help (`?`). Once, on the first launch; skippable at every step;
  again from Help → Tour. No new library: the darkening is CSS around the element shown.
  A step whose part is not on screen (the user's own layout) is skipped; with no session
  yet, it starts with "run `claude` in a project". Before note 28: it helps testers now,
  and its texts would be among the first translated.

## 28. Someday: Spanish, and everything ready for other languages (owner, 2026-12-08)

- **Wanted:** the app in Spanish, built so another language is only its texts.
- **As discussed:** the texts live in four places, each needing a catalogue with keys: the
  board (React), the help pages (`docs/help/es/`, the same pages), the native menus and
  dialogs (`app/src-tauri`), the notifications (`crates/core`). A language setting
  (the system's by default) and a test that every key exists in every language. A library
  such as `react-i18next` would be a new dependency (a Decisions line); a small catalogue
  of our own would do.
- **When:** once the screens settle (around v1): the texts still change often, and
  translating now means translating twice. Meanwhile, sentences are not built from
  fragments (`"New session in " + project`), which do not translate.

## 30. The debug log fills with "another process records this session"

- **Seen (the owner's debug log, 2026-12-09):** `archive: another process records this
  session session=<id>` every 2 seconds for the session on the board.
- **Likely cause:** the app followed the same session twice, once through the hub's `any`
  and once by its id; each entry has a recorder, the second cannot take the archive's lock
  and logs it. The message says "another process" though it is the same one.
- **To check:** after the following fix (the board no longer asks for `any` after start),
  whether it still appears; then one recorder per session, or the message said once.
- **Confirmed by the owner's log (2026-12-09), harmless:** the lines start when the board
  subscribes a session by id that the hub's start-up `any` entry also follows, and stop
  30 s later, when that idle entry closes (e.g. 13:55:17 to 13:55:47). One recording; the
  message wrongly says "another process". Fix later: record from one entry only, or say it
  once.
- **The two fixes (explained to the owner, 2026-12-09):** at each start the log is read
  twice, and held twice in memory, for about 30 s; nothing is lost. (A) the hub sees it
  already follows that session's log and shares one follower between the two entries;
  (B) the board subscribes by id from the start, so the hub never picks one by itself.
  **Before working on it: ask the advisor which option is better** (owner, 2026-12-09).

## 31. The webhook never worked for the owner, and nothing tells a user how to use it

- **Seen (owner, 2026-12-09):** ntfy never delivered anything to the owner; the only way
  to use the webhook is to know it exists and type a URL in Settings.
- **Today:** Settings → Webhook URL; the server posts `{event, session, turn, state, kind}`
  as JSON for each notification event (`crates/serve/src/webhook.rs`; help
  50-notifications.md). No test button, no example, no message when a post fails (the
  debug log names the host only).
- **To find out first:** why ntfy got nothing. ntfy shows a JSON body as raw text, but it
  should still arrive; a wrong topic URL, the post failing (TLS, a proxy), or the events
  never firing (notifications off, quiet hours) are all possible. A "Send a test" button
  and its result (sent, or the error) would answer it, and stay useful afterwards.
- **Wanted:** decide to keep it or take it out; if kept, make it usable without knowing
  it: a test button, an example for ntfy (the topic URL, the app on the phone), a line in
  the menu or Settings that says what it is for, the help with the steps.
- **The owner's try (2026-12-09):** subscribed with ntfy: nothing arrived. With Tailscale
  (`ccboard serve --tailscale`, the board on the phone) it worked. **Proposed rework
  (owner):** Tailscale as the default, perhaps the only, way to get ccboard off the Mac;
  the ntfy webhook reworked or taken out. To design: what the phone gets (the board, or
  alerts too), and the help's steps.
- **Built (2026-12-09):** Settings → Send a test (frames `webhook_test` both ways; the
  server posts from a thread of the hub's, 5 s at most, and answers the status or the
  error with the host only), and the ntfy steps in help 50-notifications.md. Left: the
  owner tries it with ntfy; then keep it or take it out.

## 32. Someday: an opt-in update check (owner, 2026-12-09)

- **Not for v1:** the app checking GitHub by itself would break "it sends nothing you did
  not set up". For v1 the owner chose (2026-12-09) a Help item, "Check for updates…",
  that opens the releases page in the browser, so ccboard itself asks nothing; built
  2026-12-09 (Help → Check for updates…).
- **If wanted later:** a setting "Check for updates", off by default, and a "Check now":
  only then the app asks GitHub for the release list, and installs only updates signed
  with the owner's key (Tauri's updater; the private key and its password as GitHub
  secrets and a backup, never in the repository; the public key in the config). Signing
  on in the release workflow only, so building from source needs no key; a build from
  source does not check. SECURITY.md would list it under "What it sends".

## 33. The build of PR #25 (d1e9977): following still wrong in the app (2026-12-09)

- **Seen (owner, not yet worked on):**
  - Settings were `switch` and `ask`; the owner set both to `ask`.
  - The app opens on an **empty board**; Sessions → this session then shows it live.
  - **`F` does nothing**: no change, no notice, nothing visible.
  - The lock toggles 🔒 ↔ 🔓 when clicked, but a lock does not survive a restart: locked,
    quit, reopen: not on the locked session. Unlocked on the empty board, then this
    session picked and locked, quit, reopen: not following it either.
  - Several sessions started after this one (other folders) make staying on this one hard.
- **The debug log of that start** (only its first lines were sent): `commit="d1e9977"`
  (the right build); `settings at start … lock_saved=true last_saved=false`; the hub
  follows `11bd9009…` (this session) at start; `board: first list` with the board already
  on it; `board: lock restored id="11bd9009…"`. Then nothing more in what was sent: no
  `board:` line for `F` or the lock clicks.
- **To look at, from that:** whether the board's `log` lines stop after start (the
  rest of the log will say: if `F` and the clicks left no `board:` line, the keys or the
  frames did not reach the server); whether "empty board" is this session's size (a very
  long session can take a while to draw: 9.7); why a lock saved (`lock_saved=true`,
  restored) did not show as 🔒 or keep the board there after the restart.
- **Asked:** the whole debug log of the test once the owner is done.
- **The owner's full test (2026-12-09, same build), with its log:**
  - Pass: a new session asks (3), locked too (4); a tab click never locks (5); `F` goes to
    the newest, once it is **Shift+F** (lowercase `f` is the panes' "follow again": note
    25); a background end keeps its ENDED tab (7); `claude` again in the folder makes a
    new tab and does not take the board, which the owner likes (9); back to live returns
    to the right session (10); a restart reopens on the session shown last, locked or not
    (11, 12; the log has `lock restored` each time).
  - **Bug:** after **stay** on an ended tab, going back to it asks "This session ended ·
    go to … · stay" again (the log: `ended: stay` three times for one session). Stay should
    be remembered for that session. Fixed 2026-12-09 (`stayed` in the store).
  - **Question for the owner:** locked on A, a click on B's tab lets the lock go, so A is
    🔓 on return. That is the rule built (a pick lets the lock go); the owner expected the
    lock to stay with A. Alternative: the lock stays on its session while you look at
    others, shown again on return, and still only stops automatic moves.
  - **Decided by the owner, 2026-12-09:** the lock stays with its session (looking at
    another tab does not let it go; the advisor agreed). What a lock stops is decided by
    the session **on the board**: on an unlocked session the window still moves by itself
    (`switch` on a new session, the end's `switch`), even while another tab is locked
    (owner: yes). **Open:** one lock per window (locking B unlocks A) or one per tab
    (both stay locked); suggested: one per tab. Not built yet.
  - **Superseded the same day: what the owner meant by a lock** (note 12 read as "freeze
    the window"; the owner meant "the tab I keep watching"). With both settings on `ask`
    the window never moves by itself anyway, so the 🔓/🔒 toggle duplicates the settings
    and goes. In its place, a **pinned tab** (📌, one per window; the advisor agreed):
    another tab, Sessions → Follow or Switch show that session, and after **N seconds
    with no click, key or scroll on the board** the window returns to the pinned one
    (owner: 1a). **N = 60 s** by default (owner: perhaps 90; a zoomed pane is read without
    scrolling), a setting next to "Follow again after", reusing that idle mechanism.
    **`F` unpins** (owner: yes). The pinned session ending keeps its ENDED tab and the
    return still goes there; a continuation moves the pin; a restart opens on the pinned
    session while it runs, else on the last shown. Built 2026-12-09 (a pin whose session no
    longer runs is forgotten at a restart); Home (note 35) after the owner's test of it.
  - **Kept as built for the owner's test (2026-12-09):** a pinned window follows the
    settings like any other (with `switch` it moves to a new session, then comes back
    after N s), not "the pin blocks the move"; to revisit after the test if wanted.
  - **Next, after the test (decided, not built): a countdown and its pop-up.** While the
    board shows another tab and the return is on, the strip says "📌 back to <pinned> in
    45 s", counting down and back to N on a click, key or scroll; hidden in a replay or
    with a screen open. A click opens a pop-up under the strip: a checkbox "Come back to
    the pinned tab" (off: no return at all; the pin still marks the tab, opens it at a
    restart and moves with a continuation), the seconds, and "Go back now". While open,
    the countdown freezes and nothing returns; Escape or a click outside closes it. Two
    settings, `follow.return` (on) and `follow.return_seconds` (60), also in Settings,
    where the return is turned back on (owner: a). The strip reads the same deadline the
    return fires on. Cost measured with `make measure`, with and without, for the owner.
    Built 2026-12-09 at the owner's word. `make measure` does not see the web view (where
    the count runs), so the cost was timed in the board's tests instead: about 0.03 ms of
    work a tick, no memory growth over an hour of ticks.
  - **Still open:** the empty board at some starts (the hub already on the session and the
    lock restored, yet nothing shown until Sessions → Follow).
    **Worked around 2026-12-09:** in the log, the empty starts were those where the hub's
    pick was already the session and the board did not subscribe again; every start that
    followed by id (`why="restore"`) showed it. The board now follows its session by id
    at every start (the last shown while it runs, else the hub's pick: `why="start"`), at
    the cost of one more load. A hub test shows the pick does send the session and its
    events, so the cause is not confirmed; `board: shows session=… loading=… events=…`
    in the debug log says what the board held if it ever happens again.
  - Step 13 (the resume) not run: resuming this very session from another process would
    have two Claude processes writing one log; to be done with a throwaway session.

## 34. `claude --resume` leaves empty ENDED tabs; two resumes of one session look like one

- **Seen (owner, 2026-12-09, step 13 with a throwaway session):** the same session resumed
  in two Terminals (`claude --resume 10c6b110-…` twice, the same id) showed as one tab,
  its conversation the two runs mixed; and closed sessions "popped up" as ENDED tabs.
- **Read in the log:**
  - Two processes on one session id write **one log** (Claude Code's doing): ccboard
    shows that log as it is, and lists running sessions by id, so one tab for two
    processes. Idea: say so on the tab (×2).
  - Each `claude --resume` first runs under a **temporary session id** (the picker), for a
    few seconds, then switches to the picked one: `added e360add9 … same_folder=true` at
    14:15:22, gone at 14:15:25; the same for `680d02f4` and `03a580f9`. ccboard took each
    as a new session (asked) and then as one that ended (an ENDED tab).
- **Fix direction (owner to decide):** (b) a session that ends without ever having a log
  (no prompt: the picker, or `claude` opened and closed) is not asked about and leaves no
  tab; the hub knows whether its log exists and can say so in the `live` frame; and (a)
  a session whose process goes on under another id is a continuation for any tab, not
  only the board's (the `/clear` rule), where the pids allow it.
- **Decided by the owner, 2026-12-09:** (b) and (a), as suggested. Built the same day: the
  hub's `live` frame says `has_log`; a session is asked about and gets its tab once it has
  a log; one that never had one leaves no ENDED tab; the same-folder continuation needs a
  log, the same-process one does not, and a process going on under another id leaves no
  ENDED tab for any tab. `F` and "go to" pass over a session without a log.

## 35. A "Home" tab: every session at a glance, and tabs opened from the board (owner, 2026-12-09)

- **Wanted (owner):** a Home tab with the information of every session open, from which a
  tab for a given session can be opened in the board itself, not through the menu; and
  the question whether a new, empty tab can be opened today to follow a session or replay
  an old one (it cannot: see below).
- **Today:** the rows are the running sessions and the ENDED ones kept; there is no empty
  tab and no `+`; following a session that is not a row goes through Sessions (`s`), and a
  replay takes over the board instead of opening a tab.
- **To discuss** before the pinned tab (note 33) is built: what Home shows, how a tab is
  opened from it, whether a replay is a tab, and how Home and the pin relate.
- **Decided by the owner, 2026-12-09 (not built):**
  - **Home (🏠)** is the first tab, always there, not a session: cards for the running
    sessions (a first version, to adjust once the owner sees it: project, state in its
    colour with how long, turn, cost, a session waiting for you highlighted); the ones
    ended today (Open, Replay); a search to open an older one. **+** goes to Home.
  - **Tabs:** a running session gets its tab by itself (a setting "New sessions: open a
    tab / Home only" only if someone asks); **× on a running tab hides it** until opened
    again from Home; **a replay is a tab** (▶) instead of taking the board over.
  - **Copy resume command** on an ENDED tab and Home's ended cards: copies
    `cd "<the session's folder>" && claude --resume <id>`, which works from any Terminal
    (`--resume` finds a session only in its own folder). Within the promise: the folder
    and the id are already stored and shown (archive, index, pointers; the Sessions
    screen); this only puts them in the clipboard on a click, as `y` does. ccboard never
    runs `claude`.
  - **The pin (note 33):** with nothing pinned, the window stays where it is; Home cannot
    be pinned.
  - **The menu-bar dot with several sessions** (today it shows one, the most recently
    active followed): by default **the most urgent**, in the owner's order: orange (needs
    approval or input) > green (your turn: one finished) > blue (working) > grey; as an
    option in Settings, **one slice per session** (up to 3; more: the most urgent colour
    and a number), the icon drawn by the app instead of its five PNGs.

## 36. `serve` and Tailscale from the desktop app (owner, 2026-12-09; noted only)

- **Asked:** can someone who installed the `.dmg` run `serve`, or share the board on
  Tailscale, without the command line?
- **Today:** the app runs its own server on `127.0.0.1` (a random port, a token) for its
  own window only; no menu item opens the board in a browser or shares it. The command is
  inside the app, so from a Terminal:
  `/Applications/ccboard.app/Contents/MacOS/ccboard serve` (add `--tailscale` for the
  devices of one's own tailnet); nothing in the app or its help says so.
- **Idea, not decided:** a Settings or menu item, "Open in browser" and "Share on my
  tailnet" (with the address to open and who may), and a help line on the command inside
  the app. Mind SECURITY.md: sharing on the tailnet is a choice the user makes, like the
  webhook.
- **Done (2026-12-09):** the help line (help 70-command-line.md, "With only the desktop
  app"). The menu items stay an idea.

## 37. The build of PR #26 (d3a3c77): the owner's test (2026-12-09)

- **Pass:** Help → Debug log → Restart now came back; Later keeps the app open; one file
  per run, the header, heartbeat lines each minute (rss 48-64 MB after start); Settings →
  Keep debug logs; `ccboard debug send` made the zip. The pin: the countdown, back to A
  after it, a click resets it, `F` to the newest and unpins, a restart keeps the pin and
  both tabs. Stay is not asked again; `claude --resume` without a choice leaves no tab, a
  resume with a prompt reconnects with its history; no empty board over restarts. Check
  for updates opens the releases page. Catch up: `f`, the setting and the help section.
  The help's `serve` section is there (not run yet).
- **Noted, not built:**
  - Turning the debug log off showed no notification: closed, it was delivered (in
    Notification Center); the Mac did not show the banner.
  - The log's times are UTC (`…Z`): closed, kept (owner and advisor, 2026-12-09). Claude
    Code's logs and the log files' names are UTC too, a tester's zip from another zone
    stays unambiguous, and the gaps between lines are what is read. Local time would be
    `tracing-subscriber`'s `local-time` feature, with its caveat on Unix.
  - **To do:** the zip from `debug send` holds macOS `._` files: `ditto -c -k
    --keepParent` keeps resource forks and extended attributes; add `--norsrc` (it implies
    `--noextattr` and `--noacl`) in `crates/cli/src/debug.rs`.
  - `debug send` wanted in the menu (Help → "Gather debug logs…"), not only the command.
    (The owner said "the export command"; File → Export… already exists, so this reading
    is to confirm.)
  - The countdown restarts on a click, a key or the wheel, not on moving the mouse: as
    built; the owner's call (2026-12-09): a move does not count. Closed.
  - A paused pane showed no "catching up in N s" marker: closed, it was a tile (tiles show
    none by design, SPEC 3.3); the strip said it was paused.
  - The webhook (31): the owner's never worked, tried with Tailscale, not ntfy; to rework
    rather than test as built.
  - The new session right after start: not tested yet.
  - The debug log at start still says "another follower records this session" (note 30:
    the restore follows by id while the hub's pick follows the same session).

## 38. Catching up selects the last turn; scrolling moves the turns highlight (owner, 2026-12-09)

- **Wanted:** when a pane catches up (to the end), the last turn is selected, so the
  turns pane highlights it. And scrolling a pane such as messages moves the turns pane's
  highlight to the turn on screen, not only a click.
- **Mind:** a selection arriving pauses the other panes (SPEC 3.3); a selection that
  follows the scroll must not pause them, or every scroll would pause the board.
- **The strip's count (owner, 2026-12-09):** "1 pane paused", "2 panes paused", "5 panes
  paused" reads as if panes pause together and the number were off. They pause one by
  one (SPEC 3.3): scrolling up pauses that pane, a selection pauses the list panes that
  show it, a filter its own pane; so every number is real, but none helps: `f` catches up
  all of them, and a visible pane shows its own marker. Proposed (advisor), not decided:
  drop the number ("⏸ paused · f", a click catches up all), and help 10-start
  "Catching up" says pausing is per pane. Board-wide pausing (one scroll pauses all) would
  be a SPEC 3.3 change, larger, not proposed.
- **Decided (owner, with the advisor, 2026-12-09; not built, "soon"): the linked board.**
  The board has one place in time: scroll messages and the other panes follow to that
  turn; reading back pauses the whole board; catch up brings every pane back together.
  The strip says "⏸ paused · f to catch up" (the key is the current one, as today), no
  count. The trade-off: no reading old messages while another pane streams live.
- **What a paused board still does (explained to the owner, 2026-12-09):** pausing only
  changes what a list pane scrolls to.
  - New entries are added at the bottom of every list as they come, paused or not; the
    pane does not jump to them. Scrolling down or `f` finds them under "── new ──".
  - Notifications come from the server, which knows nothing of the board's scroll:
    approval, question, finished, task ended, idle, and findings (a dangerous command, a
    secret, also in quiet hours) all still notify; the strip's state and the menu-bar icon
    stay live. Errors do not notify by themselves (today or after), except the loop
    detector's finding.
  - The panes of one current state never pause (`timeline: false` in their manifest:
    agents, tasks, system, todos, context, cost, questions, approvals, git, files, notes,
    history, plot). Only the reading lists move together to the turn read: messages,
    commands, diffs, errors, turns, timeline, recap, tests, web.
  - So the cost: with messages scrolled back to turn 12, commands and diffs show turn 12
    too instead of the newest; everything else, every alert included, goes on.
- **To decide when it is built:**
  - the shared place is a turn (perhaps turn and entry): scrolling inside one long turn
    moves nothing else, crossing into another turn does;
  - only the pane scrolled sets it; the others follow and send nothing back (no loop
    messages → turns → messages);
  - tiles stay at the latest;
  - one "── new ──" divider point and one countdown, for the board; the panes' own
    markers kept or dropped;
  - a filter does not pause the board; a filtered pane goes to its nearest match;
  - scrolling the driving pane to the bottom catches up the board;
  - SDK: `selection` comes more often, `atLatest` is the board's.
- **Steps:** (1) a scroll sets the shared turn (VirtualList's `onTop` already reports the
  top row): this is the turns highlight following the scroll; (2) the paused state moves
  from each leaf (`useFollowState`, `useUi.paused`) to the board, one timer; (3) the strip
  text, the count dropped; (4) SPEC 3.3 rewritten (it says "kept the same": the owner's
  decision and a Decisions line in that commit), help "Catching up" rewritten.

## 39. Save debug logs… from the menu (owner, 2026-12-09)

- **Wanted:** what `ccboard debug send` does, from the app's Help menu, with a save dialog
  to pick where the zip goes (the command keeps the Desktop). The owner first called it
  "the export command"; confirmed to mean this.
- **How (to do):** the app gathers the same files as `crates/cli/src/debug.rs`'s `gather`
  (the debug logs, the run marks, the legacy `debug.log`), zips them (`ditto --norsrc` on
  macOS, note 37) and saves through the dialog (the Shell's `save_file`). SECURITY.md's
  row for the zip names the place chosen. Gathering moves to the core or a shared crate so
  the command and the app do the same.

## 40. macOS asks for access to the user's files at each new install (owner, 2026-12-09)

- **Seen:** each time the app is deleted and installed again, macOS asks to let it reach
  the user's files. Granted, it works.
- **Why (as far as known):** macOS guards Desktop, Documents, Downloads and removable
  drives per app. ccboard reads the session's project folder (git, the files pane), and
  the owner's projects are under the Desktop. The app is not signed with a Developer ID
  (DECISIONS: no Apple signing for v1), so each build is a new app to macOS and the
  answer is not kept across installs. An app cannot grant itself the access.
- **Possible, not decided:** an `NSDesktopFolderUsageDescription` (and Documents,
  Downloads) in the app's Info.plist, so the question says why ("to show the project's
  files and git"); a help line; a menu item that opens System Settings → Privacy →
  Files and Folders. Signing would keep the answer across updates (backlog, with 32).
- **Linux and Windows:** no such question for the user's folders (a sandboxed Flatpak or
  Snap would be different; ccboard ships neither).
- **As explained to the owner (2026-12-09), for the discussion later:** it cannot be
  automated, and on the Mac it will ask at each install of a new build; once granted it
  works. What is possible: the reason in the question (one line in the app's config), a
  help line, perhaps a menu item opening System Settings → Privacy → Files and Folders;
  signing would keep the answer across updates. To discuss with the owner before any work.

