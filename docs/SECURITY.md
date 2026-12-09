# Security

ccboard watches Claude Code by reading the files Claude Code already writes. This page
lists everything it reads, writes and listens on, and what it never does. `ccboard audit`
prints the same list with the real paths on your machine and the port in use.

<!-- generated from crates/core/src/footprint.rs (`ccboard audit` prints the same rows); edit it there, then: CCBOARD_UPDATE_EXPECTED=1 cargo test -p ccboard-core --test footprint -->
## What it reads

| Path | What |
|---|---|
| `~/.claude/projects/<project>/<session-id>.jsonl` | the session log Claude Code writes |
| `~/.claude/projects/<project>/<session-id>/tool-results/*.txt` | large tool outputs Claude Code spilled to disk |
| `~/.claude/sessions/<pid>.json` | whether a Claude Code process is live and what it is doing |
| `<app dir>/sessions/<session-id>.json` | the hook's pointer files, about once a second: which log belongs to which session; then the log each one names, wherever the hook was told it is |
| `<app dir>/wake` | only its modification time: the hook touched it, so read the live status now |
| `<app dir>/sessions/<session-id>.ended` | its modification time and the process ids in it: the hook saw that session end in one of those processes, so that process's run of it is not running |
| `<app dir>/debug-log.on` | at every start: only whether it exists |
| `<app dir>/debug-runs/<pid>.json` | while the debug log is on, at start: the marks of earlier runs, to say which ended without quitting |
| `<app dir>/debug-logs/` | while the debug log is on, at start: the files' names, times and sizes, to keep the newest within the limits; `ccboard debug send` copies them |
| `~/.claude/settings.json` | the desktop app, at start and when you click its Help → … hook item, and `ccboard init` before adding the hook: only whether ccboard's hook is registered, and where |
| `<app dir>/panes/<id>/` | your installed panes' files, served to the board under a strict Content-Security-Policy (step 8.1) |
| a settings file you name | only `ccboard config import <file>` or the settings screen's Import…: the file you pick, nothing else |
| `<app dir>/rules.toml` | your own risk rules (step 6.1), when the file exists; read again when it changes |
| the session's project folder | only while a files pane is open: the list of its files (git's list, or a walk that skips hidden and build folders) and the text of the file you select, at most 512 KB; never a file outside the folder, also through a link |
| a background task's output file, as Claude Code named it in the log (or the archive's copy) | while that task is open in the tasks pane: its last 40 lines, read from its last 256 KB once a second; and, while recording is on, every 5 s when it grew, to copy it into the archive (only files whose name ends in `.output`) |
| a previous version's folder under `~/.claude` | only when you run the import command for it and say yes: its archived sessions, notes, bookmarks, layouts and keys |

If `CLAUDE_CONFIG_DIR` is set, ccboard reads under that folder instead of `~/.claude`.

## What it writes

| Path | When | What |
|---|---|---|
| `~/.claude/settings.json` | only when you say yes to the app's Help → Install hook… (or Update hook…, Remove hook…) or run `ccboard init` and answer `y` | the hook registration (added, moved to this app, or taken out; your own hooks and settings stay, in their order; a link to the file stays a link, and the file keeps its permissions) |
| `~/.claude/.settings.json.<pid>.tmp` | for a moment, while settings.json is written | the new file before it replaces the old one; removed if the write fails |
| `<app dir>/ccboard.sqlite` | while the app or `ccboard serve` runs; also the hook (to copy notes into a new session) and the commands that search or list (`sessions`, `grep`…), which bring the index up to date | your settings, layouts, notes and bookmarks; and, while recording is on, the index used for search and statistics |
| `<app dir>/archive/<session-id>.jsonl` and `<app dir>/archive/<session-id>/tool-results/` | while recording is on | copies of the session logs |
| `<app dir>/archive/<session-id>.meta.json` | while recording is on, after each copy | the session's id, folder, title, Claude Code version, times, turns, the original log's path and the archived size |
| `<app dir>/archive/<session-id>.lock` | while recording is on | an empty file one process holds locked, so only one records a session (`ccboard clean` removes one nobody holds) |
| `<app dir>/archive/<session-id>/tasks/` | while recording is on, every 5 s | copies of the background tasks' `.output` files the log names, when they grew |
| `<app dir>/sessions/<session-id>.json` | when the hook runs at a session's start, or at its next turn when it has none (a session started before the hook; never rewritten then); the app removes one whose log is gone once it is a day old | which log belongs to the live session |
| `<app dir>/sessions/<session-id>.ended` | when the hook runs at a session's end (`/exit`, `/clear`, logout); removed when that session resumes, with its pointer, or once it is a week old | the time the session ended, and the ids of the processes above the hook (numbers only; one is the Claude Code process that ended) |
| `<app dir>/wake` | when the hook runs | touched so the board refreshes at once |
| `<app dir>/debug-logs/<start time>-<pid>.log` (the app, `serve`) and `<app dir>/debug-logs/commands.log` (the other commands) | only when `CCBOARD_DEBUG=1`, or Help → Debug log is ticked (or `ccboard debug on`); at each start, runs older than 7 days and then the oldest beyond 50 MB are deleted (Settings → Keep debug logs), never the current one; `commands.log` keeps its last 1 MB | debug messages: ids, paths, counts and errors, never session content; at start the build's version and commit and the machine (system, processor, cores, memory); a crash's panic and backtrace |
| `<app dir>/debug-runs/<pid>.json` | the desktop app and `ccboard serve`, while the debug log is on: at start, removed at a clean quit; an earlier run's is removed once reported | this run's process id, start time, version, commit and command |
| `<app dir>/debug-log.on` | when you tick the app's Help → Debug log, or run `ccboard debug on` (removed when you untick it, or `ccboard debug off`) | turns the debug log on at the next start |
| `~/Desktop/ccboard-debug-<time>.zip` (a folder elsewhere than macOS) | only `ccboard debug send` | a copy of the debug logs and the run marks, to send with a report; never the archive nor anything under `~/.claude` |
| `<app dir>/server.json` | while a server runs (removed when it stops) | its port and process id, for `ccboard audit` |
| `<app dir>/panes/<id>/` and its `ccboard-install.json` | `ccboard panes install` or the board's install | a copy of the pane's folder, and the permissions you accepted for it |
| the file you name (or `ccboard-<time>-<id>.<format>` in the current folder) and `<that file>.redact.txt` | `ccboard export` | the export; with `--redact`, also the report of what was replaced (never the secrets) |
| a file you name | `ccboard config export <file>` or the settings screen's Export…; `ccboard measure --log <file>` | your settings and layouts; or CPU and memory samples (numbers only) |
| `~/Library/Application Support/com.felipeburry.ccboard/.window-state.json` (macOS; the platform's config folder elsewhere) | desktop app, when it quits | the window's position and size |
| `~/Library/WebKit/com.felipeburry.ccboard/` (macOS) | desktop app, by the system's web view | the system web view's own caches; the board keeps only the server's token for the open window there (session storage, gone when the window closes) |
| `~/Library/LaunchAgents/ccboard.plist` (macOS; the platform's equivalent elsewhere) | desktop app, only while "Launch at login" is on (off unless you turn it on; removed when you turn it off) | starts the app when you log in |

`<app dir>` is `~/Library/Application Support/ccboard` on macOS, the platform's data
directory on Linux and Windows, `$CCBOARD_DIR` when that is set, or, with no home
folder at all, the system's temp folder (never Claude Code's). Nothing else is written.

## What it deletes

| Path | When | What |
|---|---|---|
| `<app dir>/archive/<session-id>…` (old archived sessions) and their rows in the database | while recording is on: about two minutes after the app or `ccboard serve` starts, then once an hour; or `ccboard clean --archive-days N --archive-max-mb N` | ccboard's own copies past "Keep the archive" (90 days and 2,000 MB by default; 0 for no limit), oldest first; never Claude Code's logs, never one used in the last 24 hours or being recorded, never your notes and bookmarks |
| `<app dir>/panes/<id>/` | `ccboard panes remove <id>` or the board's remove | an installed pane |
| its own temporary and lock files | when they are done with | nothing of yours |
<!-- end of the generated part -->

## What it listens on

- `127.0.0.1` on a random free port: the local server the board connects to. Every
  WebSocket connection must present a random token created at start. Requests whose
  `Origin` does not match their `Host` are refused. Two paths need no token: `/api/health`
  (the version) and `/panes/<id>/…`, your installed panes' own files, served with
  `Access-Control-Allow-Origin: *` because a sandboxed pane loads its scripts from an opaque
  origin. Nothing from a session is ever served there: a pane gets the session only through
  the board, inside its sandbox.
- With `--tailscale` only: `tailscale serve` on top of the local server, so devices on
  your own tailnet can open the board. Requests must carry a Tailscale login, and
  `--allow LOGIN` limits which logins are accepted.

## What it sends

- Only when you set a webhook URL in the settings (`webhook_url`): the server posts
  `{"event", "session", "turn", "state", "kind"}` to it for the notification events
  (approval, question, finished, finding, idle, task). Nothing else of the session; the session field
  is the session's id. The posts come from the server (`ccboard-serve`), never from the
  core.
- Only when you click Settings → Send a test: one post of
  `{"event":"test","session":"","turn":0,"state":"test","kind":null}` to the address in
  the box.

## What never happens

- ccboard never sends input to Claude Code, never runs `claude`, and never controls it.
- It never reads `~/.claude/.credentials*`, any keychain, or any environment variable
  ending in `_API_KEY`.
- The core library contains no network code. CI fails if it ever depends on an HTTP or
  WebSocket library.
- Git commands are read-only: `status`, `log`, `diff`, `rev-parse`, `branch`, `show`,
  `ls-files`, run so that git does not refresh its index, and with `core.fsmonitor` and
  `core.hooksPath` turned off, so a repository's own config never makes ccboard run a
  program it names.
- Notifications and webhooks carry the state (for example "needs approval") and the pane
  name, never the content of the session.
- Exports from the board and the HTTP API redact secrets by default; `ccboard export`, which writes a file on this machine, redacts with `--redact` (docs/EXPORT.md).
