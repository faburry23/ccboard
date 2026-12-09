# Troubleshooting

## No session found

The board follows the newest Claude Code session in its folder (the desktop app: the
newest anywhere). Start `claude` in a project. To have ccboard know at once which
session is live, install its hook: in the desktop app, Help → Install hook…; with the
command line, `ccboard init`.

## A "log format" entry in errors

Claude Code wrote lines ccboard does not understand, probably after an update. The rest of
the board still works; the entry counts the lines by kind. "shapes" shows what those lines
look like: their keys and the type of each value, never the values themselves. "copy for
docs/LOG_FORMAT.md" copies them as a ready block to paste into a bug report or the log
format notes.

## Refused: open the address the server printed

The board needs the token in its address. Open the exact address `ccboard serve`
printed, or the desktop app.

## Which port?

`ccboard audit` prints the port in use. `ccboard ps` lists the running ccboard processes.

## The debug log

In the desktop app: Help → Debug log (from the next start); it asks to restart ccboard,
since the log starts with the app: **Restart now** (or Later: from the next start). Help → Open debug log shows this run's file; untick the item to stop writing it from
the next start. From a terminal, `CCBOARD_DEBUG=1` in the environment does the same for that
run. The logs are in `debug-logs` in the data folder (on macOS `~/Library/Application
Support/ccboard/debug-logs`): one file per run of the app or `ccboard serve`, and
`commands.log` for the other commands. They hold ids, paths, counts and errors, never your
session's content, so they are safe to send with a problem report.

**What is kept:** at each start, runs older than **7 days** are deleted, and then the oldest
until the folder is under **50 MB**; the run that is starting is never deleted.
`commands.log` keeps its last 1 MB. Change both in Settings → Keep debug logs. An active
day writes well under 1 MB. Once a minute a `heartbeat` line says what the app holds: the
windows connected, the sessions followed, its memory, and for each session its log's size,
how much of it is not read yet, and the events held.

**When the app does not even open:** in Terminal, turn the log on, open the app (or try
to), then gather the logs:
```
/Applications/ccboard.app/Contents/MacOS/ccboard debug on
open /Applications/ccboard.app
/Applications/ccboard.app/Contents/MacOS/ccboard debug send
```
The last line puts `ccboard-debug-<time>.zip` on your Desktop: send that file.
`… ccboard debug off` turns the log off again. Each start begins with the version and the
build's commit, and the machine (system, processor, memory); a crash leaves its panic and
backtrace; and a run that never quit (a crash, a kill, the Mac shut down) is named at the
next start: "an earlier run ended without quitting". Lines starting `board:` say why the window
did what it did: the running sessions it saw, whether a new one counted as a continuation
(same process, same folder: yes or no, never the folder), whether it asked, switched or
stayed, the pin put back or let go (`F`).

## Testing ccboard for someone else

`make tester` builds a zip with the app, a TESTER.md that says how to open an unsigned
app and what to send back, `ccboard-debug.command` (opens the app with the debug log on
for that run) and `ccboard-measure.command` (CPU and memory samples of ccboard and Claude
Code every 30 s into a CSV on the Desktop: numbers only).

## The board freezes with a web page open

A web page costs what a browser tab costs; a video on a small Mac can push the system
into memory pressure, and everything slows. Close the page (✕ in its bar) or hide the
pane: its memory is freed.
