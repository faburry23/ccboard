# Additions to the plan

**2026-11-28 23:53 -03.** Written after reading the reference project (`../claude_visual`:
`src/ccview/ui/pane.py`, `app.py`, `nav.py`, every pane, `keys.py`, `marks.py`, `hook.py`, the
iPad monitor's `static/*.js`, `NOTES.md`, `README.md`, `PLAN.md`, `docs/PANES.md`) to answer
the questions the engineer asked, and to fill in behaviour `PLAN.md` names without saying how.
Where the reference decides, this file says "reference". Where the owner decided in chat, it
says "owner". Where the plan deviates from the reference on purpose, it says so. Everything
here binds like `PLAN.md`; when the two disagree, this file wins and `PLAN.md` gets a
Decisions-log line.

**2026-11-29 00:10 -03, owner's answers to the open points:** notifications as in 2.2
(accepted); tiles follow the selection as in 1.4 (accepted); tasks live output as in
section 6 (accepted, with the limits written there); other devices (7.1) set aside for the
time being, no work on it. Nothing in this file is open any more.

---

## 1. Click, selection and zoom

### 1.1 What a click does (reference, confirmed by the owner)

A click never zooms. Zoom is `z` or a double-click on the pane's **title row**, nothing
else. The "tap a tile" wording in PLAN 3.2 and the "tap on a tile zooms" in 7.1 came from
the reference's iPad monitor (its tiles were not interactive); they are withdrawn. The
engineer's proposal of 2026-11-28 is accepted on all four points:

1. A click on an entry, in a **tile or a full view**, selects it. It never zooms.
2. Every other pane shows what it has for that selection (table in 1.3).
3. Tiles follow the selection too (1.4).
4. The finer jumps of the reference (1.3: answer → the commands before it, command → the
   note before it).

### 1.2 What a selection is (reference `nav.Jump`, PLAN Appendix B `select`)

A selection is `{turn, call?, file?}`; the reference calls it a jump `{turn, line, src}`.
The reference's `line` (the clicked entry's log line) is our `seq`; add it to the `select`
frame and to `Selection` as `seq?` so panes can find "the entry at or before the click".
The reference's `src` (which pane it was clicked in) decides the finer jumps; carry it as
`origin` (already in the frame).

How a selection is made (reference `Linked.on_click`, `TurnRule`, `app.jump_from`):
- **single click** on an entry: pause that pane, focus the entry, flash it for 1.5 s, then
  select `{turn, seq, call?, file?, origin: this pane}`;
- **`g`** on the focused entry: the same, from the keyboard;
- **double-click or Enter**: expand or collapse the entry (not a selection);
- a click on a **turn bar** ("turn 7 · prompt…") or a line in the turns pane: select the
  turn with no `seq` ("the start of the turn");
- **`[` / `]`**: previous / next turn from the current selection. With no selection yet,
  `[` goes to the last turn and `]` stays on the last turn (reference
  `action_step_turn`: `cur = current or (last + 1 if step < 0 else last)`), clamped to
  `1..turns`;
- **`B`**: the first bookmark after the selected turn, wrapping to the first bookmark;
  with no selection, the first bookmark. The selection carries the bookmark's `seq`.

A selection with a turn the session does not have shows the notice "turn N is not in this
session" (reference `_apply_jump`).

The selection is sent to the server and broadcast to the other clients (already so).

### 1.3 What each pane does with a selection made elsewhere (reference `goto`)

General rule (`EventPane.goto`): show the **last entry of that turn at or before `seq`**
that the pane accepts, scrolled into view and flashed for 1.5 s; with no `seq`, or when the
selection came from the turns pane, the **start of the turn** (its turn bar). If nothing of
that turn is on screen and the pane is a timeline pane, load the turn's history
(section 3) and try again. The pane pauses (section 4). The pane that made the selection
does not move.

| pane | on a selection from another pane |
|---|---|
| commands | the last call at or before `seq` in that turn. From **messages**: only tool calls count (the command the answer or note talks about came before it), not notes. Highlights that call; the selected call itself if `call` names it. |
| messages | the last prompt, answer or note at or before `seq`. From **commands**: the progress note just before the command, revealed even while notes are hidden (`n` off); it stays revealed until the pane rebuilds. |
| turns | highlights that turn's line (`-current` stays until the next selection); scrolls to it. |
| diffs | the last change at or before `seq`; with `file`, every change of that file is highlighted and the last one scrolled to. A turn without file changes: the notice "no file changes in turn N" and no scroll. |
| files | selects the file the clicked entry was about (reference: `touches.by_seq[seq]`), so the preview and the history pane follow. No scroll otherwise. |
| recap | the turn's card. |
| timeline | the turn's bar. |
| errors, web, tests | the general rule (their entries are linked by `seq`). |
| tasks | the task the clicked line started or ended is scrolled to and flashed (shown even if `d`/`x` hide it); otherwise every task that was running during that turn is flashed. Never scrolls for a turn-only selection. |
| todos | flashes the items whose status last changed in that turn. Never scrolls. |
| questions, cost, context, git, system, notes, history, plot, games | ignore selections (the reference returns `True`: "always on screen"). History follows the **file** selection instead (reference `select_file`: the files pane publishes the path; history reloads). |

Reverse links the reference also has:
- files pane: `g` / Enter on a file selects its last change (`{turn: last_turn, seq:
  last_seq, file}`) in every other pane. **Owner (2026-11-28): a single click does this
  too**, and a double-click copies the full path (`Y` likewise, `y` copies `@path`).
- history pane: Enter on a row shows that change's diff **inline, under the list**, read
  from that session's archived log (reference `show_diff`; "the session's log is gone; only
  the index remembers this change" when it is not there). It is not a replay and not a
  jump: `nav` is per session.
- diffs pane: a click on a change selects `{turn, seq, call, file}`, so the files pane
  selects the file and commands highlights the call.

### 1.4 Tiles and the selection (new; owner accepted 2026-11-29)

- A tile shows its newest entries while following. While a selection is live (section 4:
  until the pane follows again), a tile shows the selected turn instead: commands shows
  that turn's commands, messages its prompt and answer, diffs its files, turns puts that
  turn in the middle, recap that card, timeline that bar; whole-state tiles (todos, cost,
  questions, context, git, system) do not change. The tile is marked "turn N · f for live".
- A click on an entry in a tile selects it, like in the full view (1.1).
- The reference's iPad tiles marked the current turn's entries with a `target` class; do
  the same (the highlight the full view uses).

### 1.5 Zoom (reference `Workspace.toggle_zoom`, `zoom_pane`)

- `z` zooms the **focused** pane; `z` or Escape comes back. Double-click on a title row
  zooms that pane. Nothing else zooms.
- Zoom hides the other branches of the tree; it does not rebuild anything, so scroll
  positions, expanded entries and filters survive in every pane, and the hidden panes keep
  receiving data.
- The zoomed pane keeps the focus. The reference showed a 2 s toast "zoomed · z shows
  every pane" / "every pane"; the strip's notice area does that here (section 6).

---

## 2. Notifications (step 4.2)

### 2.1 What the reference does

The reference has no desktop notifications and no click handling. It has:
- a **terminal bell when Claude stops working** (`--bell`, or `{"bell": true}` on a leaf;
  one bell per stop per process, however many panes ask), rung in `_tick` when the live
  state goes from `working` to anything else;
- a **risk bell**: once per call id when a *danger*-level command's permission prompt
  opens (the follower's `awaiting your approval` finding), whatever `--bell` says;
  `--no-risk-bell` / `{"risk_bell": false}` turns it off. It rings during a replay too
  (the finding is only made while a prompt is open);
- the iPad monitor's Web Push step (reference PLAN 3.5) was planned and **never built**;
- Claude Code's own `Notification` hook event (fires when Claude needs permission or
  input): the reference's hook only touches the wake file on it, so views re-read the
  status at once. Nothing is shown to the user by the hook.

So "clicking a notification opens the board on that session and turn" (PLAN 3.7) is this
plan's own requirement; there is nothing to port.

### 2.2 Decision (owner accepted 2026-11-29: option (a), refined)

- Use `tauri-plugin-notification` as the plan says. A click on a notification brings the
  app to the front (macOS does this for the app that posted it); the app also shows the
  window if it was hidden in the tray. No turn is passed, because the plugin cannot report
  clicks on desktop.
- This loses nothing in practice: all four notifications (needs approval, a question,
  finished, a finding) are about the **newest** turn at the moment they fire, and the board
  shows the live session, so the board *is* on that session and turn. If the user opens
  the app much later, the newest turn has moved on; the recap pane, the errors pane and
  `B` (bookmarks) cover looking back. Write this in the Decisions log and change 3.7's
  sentence to "clicking a notification brings the board to the front on that session".
- Which window: the app follows the newest live session (`follow=any`, step 4.1), so
  "that session" is the one the notification was about unless another session started in
  between; then the strip's session rows (PLAN 3.2) let the user switch.
- Map the reference's bells onto the four settings (PLAN 12): `notify.finished` is the
  stop bell; `notify.approval` and `notify.finding` together are the risk bell
  (`notify.finding` fires for danger and secret findings as they happen, `notify.approval`
  when the prompt opens, risky or not; a risky prompt sends one notification, not two:
  the approval one with the finding's reason as its body); `notify.question` is new. The
  text is the state and the pane name, never session content (PLAN 3.7): a danger
  notification says "Needs approval · a dangerous command (commands pane)", not the
  command.
- Rate: one notification per event, never repeated for the same call id or question; none
  while the board window is visible and focused (the strip and the pane edge already
  pulse); none during replay.
- Options (b) (guess the turn from timing) and (c) (another library) are rejected: (b)
  guesses, (c) adds a dependency outside section 4 for no gain given the paragraph above.

---

## 3. History on demand (PLAN 3.3; reference `show_history` / `reattach`)

Open in TODO.md as "not yet built". The reference's exact behaviour:
- A selection whose turn has no entry on screen (it fell off the top of the kept entries)
  asks the server for that turn's events (`history {turn}`; the reference's
  `events_of_turn(turn, MAX_ITEMS)`: the events from that turn on, up to the pane's cap)
  and **rebuilds the pane from them**, oldest first, so the requested turn is at the top.
- The pane is then **detached**: live entries are not added; they wait. A bar at the top
  says "⟲ history from turn N (older than shown) · ▼ back to live: click here or press f"
  (the current `follow` key in the hint).
- `End`, `f`, or a click on the bar **reattaches**: the pane rebuilds from the newest
  entries (the reference takes the last `4 × MAX_ITEMS` events of the follower's history)
  and follows again.
- Only timeline panes (those with a list in log order: commands, messages, diffs, turns,
  errors, web, tests, recap, timeline) do this; whole-state panes never detach.
- While detached, `[` / `]` keep working: each step asks for that turn's history again.
- A pane shows "N older entries not shown ([ / ] bring any turn back; the export has
  everything)" at its top once entries fell off its cap (reference `_show_hidden`).

---

## 4. Following and pausing, the exact rules (reference `EventPane`, NOTES "Following")

PLAN 3.3 has the list; these are the details the reference settled:
- Following is an explicit state per pane, not read from the scroll position.
- **Pause** on: scrolling up (wheel, PageUp, Home, arrow up), clicking or focusing an
  entry, expanding, a selection arriving from another pane, a filter being set, `[`/`]`.
- **Follow again** on: `End` (the focused pane) or `f` (every paused pane), a click on the
  paused marker, 20 s without interaction (the follow-again setting; each interaction
  restarts the countdown), or when the user scrolls **down** to the bottom (`_resume_at_
  bottom`: scrolling down arms it; reaching the bottom follows). An **active filter keeps
  its pane paused** until Escape clears it: the countdown does not apply, and `f` skips
  filtered panes.
- The "── new ──" divider is inserted before the first entry that arrives while the pane
  is paused **or the window is in the background** (`app_blurred`: `document.
  visibilityState`/`blur` here); it is removed once the pane follows again and the
  divider has scrolled off the top. Not during replay.
- The paused marker text: "⏸ paused · following again in N s · click or press f" (the
  current key); with a filter: "⏸ paused · filter active, Esc".
- Entries that arrive while following: the pane sticks to the bottom; a result that makes
  an existing block taller also scrolls to the bottom.

---

## 5. Bookmarks (reference `marks.py`, `action_mark`)

- `b` bookmarks the **focused entry's** turn and `seq` (not only the turn), with a label:
  the entry's `copy_text` first line (the command, the prompt's first line, the path).
  With no focused entry: the selected turn, else the newest turn, no `seq`, no label.
  `b` on a bookmarked turn removes the bookmark. Toast: "bookmarked: turn N" /
  "bookmark removed: turn N".
- `B`: section 1.2. The jump carries the bookmark's `seq`, so panes land on the entry.
- Shown: the turns pane stars the turn; the notes pane lists "★ turn N  label"; the
  Markdown export has a Bookmarks section (PLAN 1.9 has it).
- Store `seq` and `label` with the bookmark (the `bookmarks` table; the `marks` frames
  carry `[{turn, seq?, label?}]`, with plain turn numbers still accepted).

---

## 6. Small things the reference has and the plan does not name

- **Toasts.** The reference shows short notices (2–3 s): "copied command (3 lines)",
  "bookmarked: turn 4", "no file changes in turn 7", "turn 12 is not in this session",
  "zoomed · z shows every pane", "switched to session abcd1234", "N on screen · x shows
  everything", "click an entry first, then y copies it (Y: its output)", "exported to
  …", "progress notes shown/hidden". Add a notice area at the right end of the strip
  that shows one line for 3 s; `y` with nothing selected explains itself as above.
- **Copy feedback.** After `y`/`Y`: "copied <what> (<n> lines)".
- **`x` in commands** shows "✗ failures only · x shows everything" in the header while on.
- **Failed pane.** The reference marks a crashed pane's title "✗ failed" and stops feeding
  it until the next session; "failed · reload" (PLAN 9.2) is the same idea.
- **Session switch.** One session per process in the reference; a switch shows the toast
  and resets every pane. PLAN 3.2's "one row per session" strip is new; until the hub
  reports several sessions, the strip shows one.
- **Tasks live output** (TODO.md): the reference, on Enter, shows the **last 40 lines
  (from the last 256 KB) of the task's output file**, re-read once a second while
  expanded; when Claude Code deleted the file it falls back to the archive's copy
  ("(archived copy)") or says "output no longer available". Here: a `task_output {sub,
  task_id}` request answered by the server with the tail (same limits), asked once a
  second only while the task is expanded and the pane visible; the server reads the file
  Claude Code named in the log, or the archive's copy. **Owner accepted 2026-11-29** with
  these limits: only a path named by a `BackgroundStart` of the followed session, last
  256 KB and 40 lines, read only while expanded and visible, never exported or put in a
  notification. Add to section 11: "a background task's output file, named in the log,
  while its task is expanded in the tasks pane" (the archive already copies these files,
  step 1.8).
- **"Expand all / collapse all"**: an iPad control in the reference; the terminal expanded
  one block with Enter. **Owner, 2026-11-29: wanted here.** Commands and diffs have a button
  above the list that opens or closes every block; Enter and double-click still toggle one.
- **Replay header.** During a replay the header says "▶ replay 10×" / "⏸ replay paused ·
  space" / "replay done"; `space` pauses and resumes a replay (reference `replay_pause`
  key). Add `space` as a board key, active only during a replay, and the pause/resume
  frame it needs (`replay` with `speed: 0` as "pause" is not the same; add
  `replay_pause {sub, paused}`).
- **Keys the reference has that PLAN 3.4 does not list** and what to do:
  `g` sync (1.2: add as an entries-scope key, default `g`); `c` clear and `q` quit
  (dropped: PARITY.md); `ctrl+k` keys menu (the settings screen, `,`); `ctrl+p` pane menu
  and `ctrl+w` close pane (below; **the owner asked for them back on 2026-11-29**: an
  earlier version of this line dropped them without asking); `r`/`R` in the keys menu (the
  "default" buttons do this);
  `space` replay pause (above); `files_change` `g` and `copy_ref` `y` in the files pane
  (owner: click and `y`; keep `g` as the keyboard way).
- **The pane menu** (reference `ctrl+p`, `palette.py`, `app.py` `pick_*`, `workspace.py`):
  a list over the board, filtered by typing, arrows and Enter, Escape back then close.
  First step, the actions: **Add pane…** (then the side: left, right, up, down; then the
  view, each with a one-line description; the focused pane is halved and the new pane
  takes the chosen side and the focus), **Change pane to…** (the views except the one
  shown; the pane keeps its place, its options start fresh), **Move pane…** (left, right,
  up, down: swap with the neighbour on that side, the focus goes with the pane; "no pane
  left of this one" when there is none), **Close pane** (`ctrl+w`), **Zoom pane** (`z`),
  **Save layout as…** (a name: letters, digits, `-` and `_`; "layout saved as <name>"),
  **Load layout…** (the saved layouts, then the presets), **Reset layout** (the default
  preset), **Keys…** (the keys editor). After any change the first pane is focused unless
  the action names one; zoom is left.
- **Close pane** (reference `ctrl+w`): the focused pane goes and its neighbour takes the
  room. The reference asks "Close the last pane? That quits ccview"; the board has nothing
  to quit, so the last pane stays and a notice says `ctrl+p` changes it. Note for a browser
  tab on Windows and Linux: `Ctrl+w` closes the tab before the page sees it; the keys
  editor can move the action to another key.
- **Resize keys** (reference `ctrl+alt+arrows`, 5 % steps) are not built: PLAN 3.4 rule 5
  reserves arrows with any modifier, and dividers are dragged. Open for the owner.
- **Click on the header while paused** follows every pane again (reference). The strip's
  paused indicator should do the same: show "⏸ N panes paused · f" in the strip while any
  pane is paused; a click there is `f`.
- **Reserved keys** in the reference also include arrows without modifiers and `Tab`;
  PLAN 3.4 rule 5 covers them.

---

## 7. Leftovers of the iPad monitor in this plan

The owner removed the iPad and Apple Watch work from the plan. What is left:
- `PLAN.md` has no "iPad" or "watch" wording; 1.1 excludes mobile apps and watches.
- **3.2 "tap a tile"** and **7.1 "tap on a tile zooms, swipe from the left edge goes
  back, long-press copies", "added to a phone or tablet home screen", "works on a phone
  and a tablet"** are the iPad monitor's gestures and its home-screen app, carried over
  under another name. Section 1.1 above withdraws tap-to-zoom. **Owner, 2026-11-29: other
  devices are set aside for the time being.** 7.1 stays in the plan unticked and nothing is
  built for it; when it is taken up again, keep "the board opens in a browser on another
  device on the tailnet" and drop the home-screen app, the gestures and the phone/tablet
  "done when".
- `docs/LOG_FORMAT.md` line 311 still says "the iPad monitor a note in the title" (copied
  from the reference's notes). Change to "the context pane a line under environment" only.

---

## 8. Already decided in chat on 2026-11-28 (for the record)

- Layouts: `size` is the first child's share (PLAN 9.3). Nothing is imported from the
  previous tool; no conversion.
- The files pane may read the project folder (list and preview, inside the folder only,
  512 KB, 20,000 files).
- Colours: the nearest shades that reach 4.5:1 (Appendix C updated).
- `ccboard query --params` stays as it is; a short id needs `LIKE ? || '%'`.
- A session may be named by the start of its id wherever a command takes one.
- Files pane: click = select the file's last change everywhere; double-click or `Y` =
  copy the full path; `y` = copy `@path`.

---

## 9. Owner decisions of 2026-11-29, evening (after using the built app)

The owner ran the desktop app on a live session and asked for these. Each item says
what to build, where, how to test it, and when it is done. One commit per item, in this
order. Where this section disagrees with an earlier section, this section wins.

### 9.1 List panes show their list at any size (no tile for them)

**Why.** In a 4 × 3 layout every leaf is about 330 × 240 px, below every pane's tile
threshold, so the owner saw only tiles: three lines, no scrolling, no keys (`n` in
messages did nothing, commands could not be scrolled, a turn could not be picked in
turns). The reference had no tiles: every pane was its list at any size. Tiles came from
PLAN 3.2 and Appendix D, not from the owner.

**Decision (owner: "option 1").** Two kinds of pane:
- **List panes** show their **full view at every size**: `commands`, `diffs`, `messages`,
  `turns`, `errors`, `tests`, `web`, `recap`, `timeline`, `tasks`, `todos`, `files`,
  `history`. Their tile components go away (delete the `Tile` code and the tile tests of
  these panes; nothing else may import them). Their keys, scrolling, filter, following and
  the turn bars work in a small leaf exactly as in a large one, because it is the same view.
- **State panes keep their glance tile** below the threshold: `cost`, `context`, `system`,
  `git`, `questions`, `notes`. Nothing changes for them.

**How.**
- `PaneManifest` gets `tile?: false` ("this pane has no tile"). `modeFor()` in
  `shell/PaneFrame.tsx` returns `"full"` for such a pane whatever the size. `definePane`
  accepts a module without `Tile` when the manifest says `tile: false`.
- Keep `tileThreshold` in the manifest of the state panes only; remove it from the list
  panes (or leave it unused: either is fine, but do not leave a `Tile` export behind).
- `lib/tileTurn.tsx` (`tileTurn`, `TileMark`) is used only by list-pane tiles; delete it
  when nothing imports it. Section 1.4 ("tiles follow the selection") then applies to the
  state panes only, which are not timeline panes, so in practice to nothing; leave 1.4 as
  history.
- The title row, counters, edge colour, paused marker and unread dot do not change.
- Type size: the full view's body size (13 px; compact 12 px). The 16 px tile size stays
  for the state panes' tiles.
- The strip, the layout presets and the thresholds in PLAN Appendix D's "tile" column: amend
  PLAN 3.2's "Tile or full view" paragraph ("list panes always show their list; state panes
  show a tile when small") and mark the list panes' tile cells "none (full view at any
  size)". One Decisions-log line.

**Tests.** Every list pane's test that rendered the tile (`showPane(x, TILE)`) now expects
the full view at `TILE` size (the same assertions as its full-view test for the first
entries), and a pane key works at `TILE` size (`paneAction("notes_toggle")` in messages,
`paneAction("failures_only")` in commands). `linking.test.tsx` "tiles follow the
selection" is rewritten for a state pane or dropped. `make lint && make test` green.

**Done when.** In the `twelve` preset in a 1300 × 750 window (Chrome or the app) the
commands pane scrolls, `n` toggles notes in messages after a click in it, and a turn can be
clicked in the turns pane without zooming.

### 9.2 History on demand in the slice panes: accept the 5,000 limit, say so

**Decision (owner accepted the suggestion).** No new frame. The slices (`calls`, `diffs`,
`findings`…) keep the newest 5,000 entries (`MAX_ENTRIES` in `crates/core/src/state`), and
the list panes show all of them, so a jump lands on any turn inside that window. Only a
session with more than 5,000 commands, or 5,000 file changes, loses its oldest. Messages
keeps the real history on demand it already has (section 3), because the event ring is
much smaller.

**How.**
- The core already knows when a slice drops entries: `Keyed::push` returns the dropped
  keys and the slice emits `removed` deltas. Add a `dropped: u64` counter to each capped
  list slice's snapshot (the number of entries ever dropped since the session started; a
  `removed` delta also carries the new total). The board stores it with the slice.
- A list pane whose slice has `dropped > 0` shows one line at the top, like messages:
  "N older entries not shown (the export has everything)".
- A jump (`[`, `]`, `B`, a click elsewhere) to a turn older than the pane's oldest entry
  shows the notice "turn N is older than this pane keeps (the export has everything)" and
  the pane stays where it is (it does not scroll to the top).
- `docs/PROTOCOL.md`: the field in the slice snapshot and in `removed`. One Decisions-log
  line with the number 5,000 and the reason.

**Tests.** A core test that pushes `MAX_ENTRIES + 3` calls and reads `dropped == 3` in
the snapshot and in the last delta; a board test that feeds a snapshot with `dropped: 3`
and sees the line; a jump to a too-old turn shows the notice. Keep the existing
`MAX_ENTRIES`; do not lower it for the test (build the entries in a loop).

**Done when.** Tests green; the line appears only when something was dropped.

### 9.3 Keyboard resize: `Ctrl+Alt+arrows`, 5 % a step

**Decision (owner: yes).** Port the reference's `action_resize` (`app.py`) and
`resize()` (`workspace.py`), adapted to this tree, where `size` is the **first** child's
share (PLAN 9.3; the reference's was the second's).

**How.**
- Four fixed board keys (not reassignable, shown in the keys editor like `Alt+arrows`):
  `resize_left` `Ctrl+Alt+ArrowLeft`, `resize_right` `Ctrl+Alt+ArrowRight`, `resize_up`
  `Ctrl+Alt+ArrowUp`, `resize_down` `Ctrl+Alt+ArrowDown`. PLAN 3.4 rule 5 already reserves
  arrows with modifiers, so no clash rule changes; add the four rows to the 3.4 table.
- `layout/tree.ts`: `resizeLeaf(tree, path, axis: "right" | "down", delta): LayoutNode`.
  Walk up from the leaf to the nearest ancestor split whose `split` equals `axis`. If the
  leaf is under that split's `first`, the first share grows by `delta`; if under `second`,
  it shrinks by `delta` (so the focused pane grows). Clamp to 0.1–0.9. No such split: return
  the tree unchanged.
- Right and Down grow the focused pane (`delta = +0.05`); Left and Up shrink it
  (`delta = −0.05`). `axis` is `"right"` for Left/Right, `"down"` for Up/Down.
- The change goes through `useUi.setState({ tree })` like a divider drag, so `last` is
  saved by the existing 500 ms effect. Zoomed: ignore the key (nothing to resize).
- A notice is not needed; the pane visibly moves.

**Tests.** `tree.test.ts`: on `PRESETS.two` (commands | diffs, size 0.5), `resizeLeaf(t,
"f", "right", 0.05)` gives 0.55 and `resizeLeaf(t, "s", "right", 0.05)` gives 0.45; the
clamp at 0.9; a leaf with no split on that axis returns the same tree. A Shell test:
`Ctrl+Alt+ArrowRight` with `f` focused changes the root size.

**Done when.** Holding `Ctrl+Alt+→` widens the focused pane in 5 % steps and the new
layout is still there after a reload.

### 9.4 Right-click on a pane's title row opens the pane menu for that pane

**Decision (owner: yes).** The reference was a terminal and had no mouse way to the menu;
on the desktop nothing tells the user `Ctrl+p` exists.

**How.** `shell/PaneFrame.tsx`: the `<header className="pane-title">` gets
`onContextMenu`: `preventDefault()` (no browser menu), focus that leaf
(`useUi.setState({ focused: path })`, passed from `Leaf` like `onFocus`), then open the
menu (`useUi.setState({ menu: true })`). The menu then acts on that pane. Nothing else
changes: no new button, no "⋯". Add to the menu's first-step placeholder: "Pane menu
(type to filter · Ctrl+p · right-click a title)". PARITY.md `ctrl+p` row: "also a
right-click on a pane's title".

**Tests.** `PaneMenu.test.tsx`: `fireEvent.contextMenu` on the second pane's title opens
the dialog and `useUi.getState().focused` is that pane's path; "Change pane to…" then
changes that pane, not the first.

**Done when.** A right-click on any pane title opens the menu for that pane; the browser's
own context menu does not appear.

### 9.5 Unverified claims do not notify

**Decision (owner: no).** The claims watcher's findings ("Claude says the tests pass but
no test ran") stay in the errors pane and colour the pane edge; no system notification,
no `notify.claim` setting. PLAN 3.7's list becomes "a finding (danger, secret)"; section
2.2 above already says so. Remove the open question from TODO.md. One Decisions-log line
("claims are frequent and not urgent; a banner each time would drown the useful ones").
No code change beyond the PLAN wording: `protocol/notify.rs` already sends none.

### 9.6 Presets stay rows-first; how to get per-column dividers

**Decision (owner: leave the presets as they are).** A divider belongs to one split and
spans it; in the rows-first presets the horizontal divider spans the whole row. The owner
got the layout wanted by closing panes and building outwards from the middle pane with
the pane menu (Add pane left/right makes columns; Add pane up/down inside a column makes
a divider that spans that column only). Write this in `docs/PARITY.md` under the layout
row and in the pane menu's "Add pane…" help: "left/right make a column; up/down split
inside it". No code change.
