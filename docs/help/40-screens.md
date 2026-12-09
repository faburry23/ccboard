# Screens

## Settings

{key:settings}: theme (system, dark, light), density, the fonts for text and for code (the
bundled ones, the system's, or any font installed on your Mac by its name), how long a
paused pane waits before
catching up, what the window does when a new session starts or the one on the board
ends (switch, ask, stay: [which session](10-start.md)), which notifications you get ([notifications](50-notifications.md)), a
webhook, launch at login (off unless you turn it on; desktop app only; it acts at once and the tray's item follows), recording (it acts at once, the tray's Recording follows, and
`ccboard serve` starts with it), how long the archive is kept (days and MB, 0 for no
limit), and the keys.

### Settings and layouts as a file

Settings → Export… saves your settings and saved layouts as one file
(`ccboard-settings.json`); Import… on another machine, or after a fresh start, merges it
back: each setting replaced, each layout by name. Your own panes' settings and the games'
best scores stay where they are. From a terminal: `ccboard config export <file>` and
`ccboard config import <file>` (it shows what will change and asks first).

## Open in editor

Settings → Open in editor picks your editor; then {key:open_editor} on a file (files pane),
a change (diffs pane) or a file edit (commands pane) opens it at the right line. What each
needs:

- **VS Code**: nothing; it registers `vscode://` when installed.
- **Cursor** and **Zed**: nothing; they register `cursor://` and `zed://`.
- **JetBrains** IDEs: JetBrains Toolbox, which handles `jetbrains://`; the project must be
  open under the same folder name.
- **custom**: your own address with `{path}`, `{line}` and `{project}`; only these
  editors' schemes are opened.

In a browser tab the browser asks once whether it may open the editor.

## Sessions and replay

{key:sessions}: every session ccboard recorded, newest first, with a search box. A session
still running (marked ●) opens live: **Follow** keeps the window on it, as a strip row
does. **Replay** shows any session again on the board at a speed you choose; {key:replay_pause} pauses and resumes; the
bar's "back to live" returns to the live session.

## The day view

At the top of the sessions screen: a year of squares, one per day in your local time,
Monday at the top and this week last. The colour says how much happened that day: working
time by default, or cost, turns or the test pass rate (the "colour by" menu). Hover a
square for the day's sessions, working time and cost; click it to show only that day's
sessions in the table, and click it again (or "every day") for all of them.

## Search

{key:search}: search every session ccboard recorded: your prompts, the commands, the files,
Claude's answers and your notes. Type words (or a regular expression) and pick a kind if
you want only one. A search with any of `. ^ $ * + ? { } [ ] \ | ( )` in it is a regular
expression when it is a valid one, so `main.rs` also finds `mainXrs`; put `\` before such
a character to search for it as itself (`main\.rs`). Text that is no valid regular
expression, or that repeats a repetition (`C++`, `a**`), is searched as typed. Enter or a click on a hit opens that session as a replay with the hit's
turn selected, so every pane shows it; the replay bar's "back to live" returns. `y` on a
hit copies its line; "more" shows the next fifty.

**The prompt library** is this screen with the kind "prompts" and no words: your newest
prompts first, from every session, ready to copy.

## Export

{key:export}: the session as Markdown, HTML, JSON or a review, with secrets redacted
(on by default) and full outputs if you want them. With a turn selected, "Only turn N"
(ticked) exports just that turn: its prompt, commands, diffs and answer, in a file named
`<session>-turn-<N>`. The desktop app asks where to save; a
browser tab downloads the file.

## The menu bar (desktop app)

ccboard (About, Settings…, Quit), File (Export…, Sessions…, Search…, Close Window), Edit, View (Zoom
pane, Pane menu…, Layouts with Saved layouts…, Catch up (every pane), Follow newest session, Copy board as text, Theme, Density), Window and Help (ccboard Help,
Keys, Open data folder, Open debug log, Debug log (from the next start), Install hook…,
Check for updates…). Every item does what its key does. Check for updates… opens the
releases page in your browser, where the newest version is; ccboard itself never asks
the internet.

## The menu bar icon (desktop app)

The icon's colour is Claude's state. Its menu starts with a glance at the newest live
session: the state, for how long, the project folder, the turn ("WORKING · 1m20s · demo
· turn 14"), and on a second line what Claude waits for ("Question open · 3 options",
"Approval needed"). The icon's tooltip says the same. Never a command or a question's
text. Below: Open board, Sessions…, Recording, Launch at login, Quit.
