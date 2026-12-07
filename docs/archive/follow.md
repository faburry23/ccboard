# Fix plan for following (owner's notes 12, 13 and 14 of 2026-12-05)

> **Archived 2026-12-07.** The plan for following (FLW-1 to FLW-5), all built: FLW-1 to
> FLW-3 in b0e4516, 8611b64, 78e598a; FLW-4 in 3fff016 to 824efcc; FLW-5 in e3e4c61 to the
> commit that moved this file. Kept for its history and for what each step's "Done when"
> asked: do not edit it. Where the build departed from it (the lock as a setting, not
> `localStorage`; FLW-5's defaults `ask` and `ask`), see [DECISIONS.md](../DECISIONS.md).
> Open work is tracked in [TODO.md](../../TODO.md).

Companion to `2026-12-05-owner-notes.md`. Notes 12 (ask before switching, lock a window), 13
(the bug: stuck on an ended session, Sessions replays a running one) and 14 (`/exit` finishes
the session) are one problem: who decides which session a window shows, and how ccboard
learns that a session runs or ended. This file is the plan; nothing in it is built yet.

## 1. What the code does today (read 2026-12-05 on `3c6d907`)

- The desktop window subscribes with `any: true` (`app/src/transport/live.ts`,
  `liveSubscribe`; `board_url` in `app/src-tauri/src/lib.rs`). Every client following `any`
  shares one hub entry (`hub.rs`, `key_of` → `"any"`); a switch greets all of them again
  (`switched`).
- `any` (`crates/core/src/follow/locator.rs`, `poll_any`, the FOL-1 rule): the first look
  takes the newest pointer unless a log was born after it and written after its session;
  after that only a pointer written or a log born after the pick takes over. It never asks
  whether a session still runs.
- A pointer's mtime is used as "when its session started" (`pointers()`: `started: t`;
  `read_pointers`: `written`). `poll_project` switches when a candidate's `started` is
  after the lock.
- The hook writes the pointer on `SessionStart` only (`crates/cli/src/hook.rs`, `record`);
  `Notification` and `Stop` touch `wake`. `SessionEnd` is not registered
  (`crates/core/src/hook_setup.rs`, `EVENTS`). `registered()` answers "installed" as soon as
  one of our events is found, so an install missing an event is never offered Update hook….
- Claude Code's live status files (`~/.claude/sessions/<pid>.json`: `sessionId`, `cwd`,
  `pid`, `startedAt`, `status`) are already read twice: by the locator per folder (`live()`,
  for `poll_project` only) and by `follow::live_sessions` (the hub's `live` frame to every
  client, once a second, when the list changes: `id`, `cwd`, `state`, `since`, `started`).
- Board: a strip row pins a session (`pinned`, a `subscribe` with `session: <id>`); the
  strip shows rows only while two or more sessions run, and its `back` effect drops the pin
  and subscribes `any` again as soon as the pinned session leaves the list or is the only one
  left (`app/src/shell/Strip.tsx`, `SessionRows`). The Sessions screen always opens a replay
  (`Screens.tsx`, `Sessions`' `open`). "Back to live" subscribes `any` (`ReplayBar`).
- Notifications come from the followed session only (`hub.rs`, `notifiers` by session id).

## 2. The design, and the alternative not taken

**The hub picks well; the window decides when to move.**

- The hub's `any` becomes "the session the user most likely means, now": the running session
  most recently active; an ended one only when none runs. It picks once and then stays
  (when Claude Code's live files exist; see FLW-3 for when they do not).
- Each window keeps its own follow state in the board: `auto` (no lock) or locked to a
  session id. Moving to another session is the window subscribing with `session: <id>`, as
  a strip row does today. The board already receives everything it needs to notice a new
  session or an ended one: the `live` frame. Two windows (note 10) are two clients with their
  own subscriptions, so nothing here is shared between windows.
- Two settings, read by the board (owner, 2026-12-05): "When a new session starts" and "When
  the session on the board ends", each switch / ask / stay; defaults **ask** and **switch**.
  `/clear` (same Claude Code process, a new session id) and a new session in the folder of
  the one that just ended are continuations, followed without asking.

**Not taken: a hub "offer" frame** (the hub's `any` notices a new session and sends `offer`
instead of switching; the board answers). The `any` entry is shared by every client
following `any`, so a per-window answer would need per-client state in the hub, a new frame
each way and a new entry key per policy. The board-side design needs one additive field in
the `live` frame (`pid`, FLW-2) and no new frame.

**Changes a decision on record.** The Decisions-log row "2026-12-02 · review FOL-1" says
`any` keeps switching after its pick (to a pointer written or a log born after it). With live
files, this plan makes `any` pick once and leaves the moving to the window. FLW-3 adds the
replacing line. The 4.1 row ("the newest live session") stays true, with "live" now meaning
"running".

## 3. The steps

One commit per step, subject `Follow: FLW-<n> <what>`, tests included, `make lint && make
test` green. Each step leaves the app working. 1 and 2 are the core; 3 fixes note 13's bug by
itself (a restart then opens on the running session); 4 and 5 are the board.

### FLW-1 · The hook: a pointer for a session started before it, `SessionEnd`, Update hook…
Files: `crates/cli/src/hook.rs`, `crates/core/src/hook_setup.rs`, `crates/cli/src/init.rs`,
`app/src-tauri/src/hook_menu.rs`, `docs/SECURITY.md`, `docs/LOG_FORMAT.md` (§9),
`crates/cli/tests/cli.rs`, the tests in `hook_setup.rs` and `hook_menu.rs`.
1. **On `Notification` and `Stop`**: as today, touch `wake`; then, when the payload names a
   session (`session_id`, `transcript_path`, `cwd`; Claude Code's hook docs list them as
   common to every event; the hook keeps working when they are absent) and **no pointer file
   exists** for it, write one with `"late": true`. Never rewrite an existing pointer: its
   mtime is read as the session's start (section 1), so a rewrite at every `Stop` would make
   every turn of another session look like a new session.
2. **`SessionEnd`** (Claude Code sends it on `/exit`, `/clear`, logout; its payload adds
   `reason`): write `<app dir>/sessions/<id>.ended` (the time, nothing else) and touch
   `wake`. The pointer is not touched. A subagent's (`agent_id`) is ignored, as in `record`.
   `SessionStart` for that id (a `resume`) removes the mark.
3. `EVENTS` gains `SessionEnd`; `snippet` registers it. `registered()` also says which of
   `EVENTS` have none of ours (`Hook { missing }`); `merge` already adds an event that has
   none of ours and skips the others (read 2026-12-05), so Update hook… needs no change
   there, only a test. `hook_menu`: an install with a missing event is labelled **Update hook…**,
   and the start-up check (`check_moved`) also says "ccboard's hook needs an update · Help →
   Update hook…" once. `ccboard init`: "registered, but without SessionEnd: add it? [y/N]".
4. Docs: SECURITY's write rows (the `.ended` file; the pointer also on `Notification` and
   `Stop` when missing); LOG_FORMAT §9 gets the `SessionEnd` input, marked "from Claude
   Code's docs, not yet seen in a real run" until the owner's check below.
- Tests: a `Stop` with a session and no pointer writes a `late` pointer; a second `Stop`
  leaves its mtime as set (`set_mtime` before, compared after); a `Stop` without fields
  writes nothing and exits 0; `SessionEnd` writes the mark and not the pointer; a subagent's
  `SessionEnd` writes nothing; `SessionStart` with `source: resume` removes the mark;
  `registered` on a three-event install reports `missing: ["SessionEnd"]`; `merge` then adds
  only `SessionEnd`, the user's own hooks untouched; the menu label for that install is
  Update hook….
- Done when: the tests pass; the hook still prints nothing and the timing test
  (`make bench`, `the_hook_answers_in_under_500_ms`) passes.

### FLW-2 · The core knows a session ended
Files: `crates/core/src/follow/{status,locator}.rs`, `crates/core/src/protocol/hub.rs`
(`live_sessions` call), `crates/core/src/protocol/frames.rs` (the `live` frame),
`app/src/store/types.ts`, `docs/PROTOCOL.md`, `crates/core/tests/{locator,status}.rs` (or
where `live_sessions` is tested).
1. `follow::live_sessions` takes the app dir too and leaves out a session with an `.ended`
   mark newer than its live file's `startedAt` (a pid reused after `/exit` cannot bring it
   back). The locator's `live()` does the same.
2. `LiveSession` gains `pid` (the board's `/clear` test in FLW-5: same process, new id).
   Additive in the frame; PROTOCOL.md's `live` row.
3. The status of the followed session: with an `.ended` mark, `NotRunning`, never inferred
   from the log (today an exited session whose last event is an answer shows "your turn"
   forever, note 14).
4. `pointers()`: a `late` pointer's `started` is its log's birth (`times`), not the
   pointer's mtime, so a late pointer never looks like a session starting now
   (`poll_project` would switch to it).
5. The hourly sweep removes an `.ended` mark with its pointer, and any mark a week old.
- Tests (times set with `with_clock` / `with_birth` / `set_mtime`; a live pid is
  `std::process::id()` as in `locator.rs` today): an ended mark hides a session from
  `live_sessions` and from `poll_project` while its pid is alive; a mark older than the live
  file's `startedAt` does not; a late pointer written after the lock does not make
  `poll_project` switch; the followed session's status with a mark is `not_running`, not
  inferred; the `live` frame carries `pid`.
- Done when: the tests pass; the strip and the tray show an `/exit`ed session as ended
  within a second (owner check).

### FLW-3 · `any` follows a running session (note 13's bug)
Files: `crates/core/src/follow/locator.rs` (`poll_any`), `crates/cli/src/status.rs` (uses
`Target::Any`), `crates/core/tests/locator.rs`, `crates/cli/tests/cli.rs`, `docs/DECISIONS.md`.
1. **Running sessions**: the live files with a live pid and no ended mark (FLW-2), any
   folder. Each one's log: its pointer's `transcript_path` when there is one, else
   `project_dir(cwd)` joined with `<id>.jsonl`, as `live()` does today.
2. **The first pick**: the running session most recently active (its log's mtime or its
   status `since`, whichever is later). None running: today's FOL-1 first pick, skipping
   logs with an ended mark when any other exists.
3. **After the pick**, when Claude Code writes live files (the folder exists and was seen
   with at least one file): `any` stays on its session. Moving is the window's job (FLW-4,
   FLW-5). When it never saw a live file (an older Claude Code, a system without them):
   today's FOL-1 rule, unchanged, so those users keep switching to new sessions.
4. `ccboard status --any` picks the same way (one look).
5. Decisions log: the line replacing FOL-1's "after that" for the live-files case.
- Tests (all times explicit):
  - the owner's case: a hooked session's pointer, ended (mark, dead pid), written later than
    a running session's log was born; the running one, without a pointer, writing: `any`
    picks the running one; **a fresh locator (a restart) picks it too**;
  - two running sessions: the more recently active wins, whatever their pointers say;
  - after the pick, a new running session does not move `any`; with no live files ever
    seen, the FOL-1 tests that exist today still pass unchanged;
  - a pid alive but an ended mark (pid reuse): not running;
  - none running: the newest log, an ended one only when it is the only kind;
  - `ccboard status --any` names the running session in the owner's case.
- Done when: the tests pass, and the owner's restart (note 13) opens on the session they
  are working in.

### FLW-4 · The window's lock (note 12's item 3, note 13's Sessions and back-to-live)
Files: `app/src/store/store.ts`, `app/src/shell/{Strip,Screens,Search,Shell}.tsx`,
`app/src/transport/live.ts`, `app/src/shell/shell.css`, their tests, `docs/help/` (the
following section).
1. `pinned` becomes the window's **lock**: set by a strip row, by the Sessions screen on a
   running session, by FLW-5's "switch". It is kept when its session ends. It is cleared
   only by the user ("follow newest", a new menu item next to Follow all; or picking
   another session). It is saved (built as the setting `follow.lock`, not `localStorage`:
   Decisions log, FLW-4a; per window once note 10 exists), and at
   start the window reopens on it **only while that session runs**; an ended one is
   forgotten and `any` picks (owner, 2026-12-05).
2. Strip: the `back` effect goes (an intended behaviour change: the test "the pinned
   session is gone: … the board follows live again" in `Strip.test.tsx` changes with it).
   Rows show whenever a running session is not the one on the board (today: only with two
   or more running).
3. **Ended banner**: when the session on the board was running and leaves `live`: "This
   session ended · go to <project> (the most recently active running one) · stay". With no
   other running: "This session ended" only. FLW-5's `on_session_end` decides whether the
   banner asks or the window moves by itself.
4. Sessions screen: a session that is in `live` gets **Follow** as its first action (a live
   `subscribe` with `session: <id>`, locks); **Replay** stays for every row.
5. "Back to live" (`ReplayBar`, and wherever `liveSubscribe()` ends a replay): to the lock
   when there is one (even ended: the banner says so), else `any`. `liveSubscribe` takes the
   lock as an argument; the three callers pass it.
- Tests: a lock survives its session leaving `live`, and the banner shows; "go to" subscribes
  the named session and locks it; Sessions → Follow on a running row sends a live
  `subscribe` (no `replay`), Replay on it sends `replay`; back to live after a replay
  subscribes the lock; with no lock, `any`; the strip shows a row for one running session
  that is not on the board.
- Done when: the tests pass; the owner's note 13 sequence (pick this session in Sessions,
  another session ends, back to live) stays on this session.

### FLW-5 · The two settings: a new session starts, the session on the board ends (notes 12, 14)
Files: `app/src/shell/{Strip,Screens}.tsx` (the question, the banner, the Settings rows),
`app/src/store/store.ts`, `crates/core/src/store/settings.rs` (or wherever setting keys are
listed), the help, tests.
1. Two settings in Settings, next to "follow again after", each `switch` | `ask` | `stay`
   (owner, 2026-12-05: every behaviour offered, the user picks):
   - `on_new_session`, default **`ask`**: another session starts while this window shows
     one.
   - `on_session_end`, default **`ask`** (owner, 2026-12-07, note 19; `switch` until then):
     the session this window shows ends while another runs.
2. **Continuations, followed at once whatever the settings, the lock moving with them:**
   a new id with the **same `pid`** as the session on the board, whose id left `live` at
   the same time (`/clear`, a resume); and a new session **in the same folder** as the one
   on the board, starting after that one ended (`/exit`, then `claude` again there).
3. **A new session** (an id that appears in `live` after the window got its session, not a
   continuation), `on_new_session`:
   - `switch`: the window subscribes it (no lock set: it is still `auto`);
   - `ask`: "New session in <project> · Switch · Stay" in the strip's notice place, until
     answered or that session ends (one at a time; a second new session replaces the
     question); Switch locks onto it;
   - `stay`: nothing; its strip row is there.
   With a lock, nothing: the user chose this session (the row is there).
4. **The session on the board ends** and another runs, `on_session_end`:
   - `switch`: the window moves to the most recently active running one (auto; a lock
     moves with it, saying so in the strip for a few seconds: "<old> ended, now <new>");
   - `ask`: FLW-4's banner, "This session ended · go to <project> · stay";
   - `stay`: the ended session stays, with a quiet "ended" in the strip; no question. Its
     conversation stays on the board, readable and scrollable as a replay is (note 19).
   With none running: every setting stays, "This session ended".
- Tests (the store and `live` frames pushed by hand, no timers): each value of each
  setting; both continuations are followed under `stay` and with a lock; Stay clears the
  question and later new sessions still ask; a lock suppresses the new-session question but
  not the end setting; the defaults are `ask` and `ask` (2026-12-07) with no setting saved.
- Done when: the tests pass; with the defaults, the owner's note 12 sequence (a new session
  in another folder) asks and Stay keeps the board where it was, and an `/exit` of the
  session on the board moves the window to the other running one.

## 4. Not in this plan

- **"Open it in a new window"** as an answer: the owner (2026-12-07, note 18) wants it in
  the question from the start, not added later. FLW-5 designs the question with the three
  answers; the third works once note 10 (more than one window) is built, and is not shown
  before.
- **Notifications for sessions not on the board**: still only the followed session notifies
  (`notifiers`). With a window that stays, a waiting Claude elsewhere shows in the strip and
  the tray, not as a notification. A note of its own if the owner wants it.
- Browser tabs following a folder (`ccboard serve`, no `follow=any`): `poll_project` keeps
  switching to a new session in its folder by itself, FLW-5's same-folder rule as the hub
  does it; FLW-2 only stops it preferring an ended one. FLW-5's settings apply to windows
  following `any`. Two sessions run in parallel in one folder still take turns, as today; a
  lock (its strip row) stops that.

## 5. The owner's answers (2026-12-05)

1. A lock is saved, and the window reopens on it only while its session runs (FLW-4).
2. Both behaviours are settings with all three values: a new session `ask` by default, the
   session on the board ending `switch` by default; a same-folder restart and `/clear` are
   followed without asking (FLW-5).
3. Browser tabs following a folder keep switching by themselves inside it (section 4).
4. (2026-12-07, notes 18 and 19, after the `dev` build) The session on the board ending
   defaults to `ask`, and `stay` keeps the ended conversation readable; the new-session
   question is designed with "new window" as its third answer (note 10). Rows in the strip
   stay as they are.

## 6. Owner checks after FLW-1 to FLW-3

- Help → Update hook… is offered once, and after it `~/.claude/settings.json` lists
  `SessionEnd` with the other three.
- In a session started before the update: after its next turn, the app's data folder has
  its pointer (`sessions/<id>.json` with `"late": true`); `/exit` in a session leaves
  `sessions/<id>.ended`.
- Quit and reopen the app while working in a session another session (ended) outlived in
  the pointers: the app opens on the one you work in.
- Paste one `SessionEnd` input into LOG_FORMAT §9 if it differs from the docs (the hook can
  be pointed at `tee` for one run; or tell me and I add a debug line).
