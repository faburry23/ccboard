# Getting started

ccboard shows what Claude Code is doing in the current session, as a board of panes
you arrange yourself. It reads the session log Claude Code already writes and never sends
anything back to Claude.

## The strip

The line at the top says Claude's state in a word you can read from across the room:
**WORKING**, **YOUR TURN**, **NEEDS APPROVAL**, **NEEDS INPUT** or **NOT RUNNING** (no
session running), with how long it has been so. Next to it: the project, the turn, and the panes you paused.

While a Claude Code session runs that is not the one on the board, a row below lists each
running session: its state, how long a working one has worked, and its project. The one on
the board says so; click another to put it on the board instead (see "Which session the board shows" below).

## Panes, tiles and full views

Each pane shows one thing: commands, diffs, cost, to-dos, and so on
([the panes](20-panes.md)). A small pane that holds a state (cost, git, system, a game)
shows a short **tile**; a list pane shows its full view at any size. The focused pane has
a ring; {key:focus_left} {key:focus_right} {key:focus_up} {key:focus_down} move the focus,
and a click in a pane focuses it. At an edge of the board the focus goes on to the next
pane in reading order, around the board, so one arrow held down visits every pane.

A state pane shows what fits, most important first, and more as it grows: zoomed, the cost
pane shows every table and the system pane's sparklines fill the board. When something is
left out, the pane's title row ends with "…": a bigger pane shows more.

## Zoom

{key:zoom} zooms the focused pane to fill the board, and again brings every pane back. A
double-click on a pane's title row does the same. While zoomed, the panes are numbered in
reading order (top left to bottom right): {key:focus_right} and {key:focus_down} zoom the
next one, {key:focus_left} and {key:focus_up} the previous, around from the last to the
first; the numbered list in the title row jumps to any of them.

Text size: in the desktop app Cmd+ and Cmd- scale the whole board and Cmd+0 resets it; the
size is kept in Settings ("Text size", with − and + for a browser tab, which otherwise has
its own zoom). Settings has a compact density as well, and the fonts.

## Selection

A click on an entry selects it, and every pane lands on its part of it: the command, its
diff, the turn, the message. {key:prev_turn} and {key:next_turn} move the selection a turn
back or forward; {key:next_entry} and {key:prev_entry} (the plain arrows) move it one entry
at a time within the focused pane (the next command, the next change), keeping it in view; {key:sync} is the keyboard's click:
it sends the entry the focused pane is on to the other panes, exactly (a click does the
same with the mouse). A turn the pane has nothing of lands on the last entry before it.

## Catching up

While Claude works each pane stays at the latest entry. Scroll up and the pane pauses; the
strip says how many are paused. {key:catch_up} catches up everywhere (View → Catch up
(every pane)), `End` in the focused pane. After a while without a key or a scroll the
panes catch up by themselves (Settings → Catch up after). "Follow" is the word for the
session the board shows ([which session](#which-session-the-board-shows)).

## Which session the board shows

At start the window shows the session it showed last, while that one still runs; else the
running one most recently active. A click on a strip row, or **Follow** in Sessions
({key:sessions}), puts that session on the board. A session gets its row once you typed its
first prompt (so `claude --resume`'s list of sessions leaves nothing behind). The rows run
oldest on the left, a new
session added on the right. When a session ends its row stays, marked **ENDED**, until you
close it with **×**: a click on it shows its conversation; closing the one on the board
puts the newest running session there. After a replay, "back to live" returns to the
session you were on.

**The pinned tab** is the session you keep watching. **📌** before the project's name pins
the session on the board (its tab shows 📌 too); click it again to unpin. Look at another
tab, and after a minute with no click, key or scroll on the board (Settings → Back to the
pinned tab after), the window comes back to the pinned one; not during a replay, nor while
a screen or the pane menu is open. Meanwhile the strip counts down, "📌 back to <project>
in 45 s", starting again at each click, key or scroll; a click on it opens a small window
under the strip: **Come back to the pinned tab** (untick it and the window never comes
back by itself; tick it again in Settings), the seconds, and **Go back now**. One tab is pinned at a time; pinning another moves it.
At the next start the app opens on the pinned session while it still runs. Closing the
pinned tab with × unpins. {key:follow_newest} (View → Follow newest session in the desktop
app) puts the running session started last on the board, and unpins. Whether the window
moves by itself on a new session or an end is the two settings below, pinned or not.

Two settings say what the window does by itself (Settings, each **switch**, **ask** or
**stay**; both **ask** unless you change them):

- **When a new session starts** (in another folder, while the window shows one): *ask* puts
  "New session in <project> · Switch · Stay" in the strip, and Switch shows it;
  *switch* moves the window there; *stay* leaves only its row. A locked window is never
  moved by itself: it asks, also where *switch* would have moved it.
- **When the session on the board ends** while another runs: *ask* says "This session
  ended · go to <project> · stay" (the running session most recently active); *switch* moves there and the strip says "<old> ended, now <new>" for a moment;
  *stay* keeps the ended conversation on the board, to read and scroll, with "This session
  ended". Once you answered **stay** for a session, its tab says ENDED and it is not asked
  again. With nothing else running, every setting stays.

A session that carries on the one on the board is followed at once, whatever the settings:
after `/clear` (the same Claude Code, a new session), or `claude` started again in the same
folder after `/exit`. A lock moves with it.

## Find in a pane

{key:filter} opens the filter box in the focused pane: only the entries with the text stay,
and every place the text appears in them is marked. A long entry that is folded shows the
first line with a match in place of its last line, after "…", and its first line says how
many matches it has ("· 3 matches"); {key:expand} opens it. `Escape` clears the filter and
the marks.

The box counts the matches ("12 matches", then "3 of 12"). `Enter` in the box goes to the
next one and `Shift+Enter` to the previous, as the ↓ and ↑ beside it do; with the focus in
the pane, {key:find_next} and {key:find_prev} do the same. The list scrolls to it, a folded
entry opens on it, and it is the entry {key:sync}, {key:expand} and {key:copy} act on. In
commands, diffs, messages, errors and turns; the other panes count only.

## The pane menu

{key:pane_menu}, or a right-click on a pane's title, opens the pane menu: add a pane on a
side, change what a pane shows, move it, close it ({key:close_pane}), zoom, and save, load
or reset layouts. Drag a divider, or use {key:resize_left} {key:resize_right}
{key:resize_up} {key:resize_down}, to resize.

## Layouts

The layout you leave is kept as `last` and comes back next time. The menu's Load layout
lists the presets (one, two, four, eight, twelve, default) and the layouts you saved; saving
under a name already taken asks a second time before replacing it. The
desktop app's View menu has the presets too.

## Copy and bookmarks

{key:copy} copies the selected entry, {key:copy_more} its output or diff. {key:mark}
bookmarks the selected turn with a label, {key:next_mark} jumps to the next bookmark.

{key:copy_board} (and View → Copy board as text in the desktop app) copies the whole board
as plain text, ready to paste in a chat: the state, what Claude waits for, the last five
commands, the files changed, the tests, the cost and the findings. 40 lines at most.

## The hook (optional)

The board works without it: it finds the newest session by itself and reads Claude Code's
live status. The hook adds two things: a new session shows on the board at once, and the
open to-dos of the previous session can be carried into a new one (after `/clear`), which
is the one thing ccboard ever hands to Claude. In the desktop app, Help → Install hook…
shows what Claude Code will run, asks, then asks about the to-dos; the same item says
Update hook… when the hook points to another copy of the app, and Remove hook… once it is
in. Run from outside Applications (a build folder, Downloads), it first says the hook would
point into a folder that can change, and offers Install anyway or Cancel: move ccboard to
Applications and install from there. From a terminal, `ccboard init` does the same. Nothing asks you about it otherwise.

## Help

{key:help} opens this help; the filter box above hides what does not match.
