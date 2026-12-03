# Security

ccboard watches Claude Code by reading the files Claude Code already writes. This page
lists everything it reads, writes and listens on, and what it never does. `ccboard audit`
prints the same list with the real paths on your machine and the port in use.

## What it reads

| Path | What |
|---|---|
| `~/.claude/projects/<project>/<session-id>.jsonl` | the session log Claude Code writes |
| `~/.claude/projects/<project>/<session-id>/tool-results/*.txt` | large tool outputs Claude Code spilled to disk |
| `~/.claude/sessions/<pid>.json` | whether a Claude Code process is live and what it is doing |
| `<app dir>/sessions/<session-id>.json` | the hook's pointer files, about once a second: which log belongs to which session; then the log each one names, wherever the hook was told it is |
| `<app dir>/wake` | only its modification time: the hook touched it, so read the live status now |
| `<app dir>/debug-log.on` | at every start: only whether it exists |
| `~/.claude/settings.json` | the desktop app, at start and when you click its Help → … hook item: only whether ccboard's hook is registered, and where (`ccboard init` reads it before adding the hook) |
| `<app dir>/panes/<id>/` | your installed panes' files, served to the board under a strict Content-Security-Policy (step 8.1) |
| a settings file you name | only `ccboard config import <file>` or the settings screen's Import…: the file you pick, nothing else (`config export` writes only the file you name) |
| `<app dir>/rules.toml` | your own risk rules (step 6.1), when the file exists; read again when it changes |
| the session's project folder | only while a files pane is open: the list of its files (git's list, or a walk that skips hidden and build folders) and the text of the file you select, at most 512 KB; never a file outside the folder, also through a link |
| a background task's output file, as Claude Code named it in the log (or the archive's copy) | while that task is open in the tasks pane: its last 40 lines, read from its last 256 KB once a second; and, while recording is on, every 5 s when it grew, to copy it into the archive (only files whose name ends in `.output`) |

If `CLAUDE_CONFIG_DIR` is set, ccboard reads under that folder instead of `~/.claude`.

## What it writes

| Path | When | What |
|---|---|---|
| `~/.claude/settings.json` | only when you say yes to the app's Help → Install hook… (or Update hook…, Remove hook…) or run `ccboard init` and answer `y` | the hook registration (added, moved to this app, or taken out; your own hooks stay) |
| `<app dir>/ccboard.sqlite` | while the app or `ccboard serve` runs | your settings, layouts, notes and bookmarks; and, while recording is on, the index used for search and statistics |
| `<app dir>/archive/<session-id>.jsonl` and `<app dir>/archive/<session-id>/tool-results/` | while recording is on | copies of the session logs |
| `<app dir>/archive/<session-id>.meta.json` | while recording is on, after each copy | the session's id, folder, title, Claude Code version, times, turns, the original log's path and the archived size |
| `<app dir>/archive/<session-id>.lock` | while recording is on | an empty file one process holds locked, so only one records a session (`ccboard clean` removes one nobody holds) |
| `<app dir>/archive/<session-id>/tasks/` | while recording is on, every 5 s | copies of the background tasks' `.output` files the log names, when they grew |
| `<app dir>/sessions/<session-id>.json` | when the hook runs; the app removes one whose log is gone once it is a day old | which log belongs to the live session |
| `<app dir>/wake` | when the hook runs | touched so the board refreshes at once |
| `<app dir>/debug.log` | only when `CCBOARD_DEBUG=1`, or Help → Debug log is ticked | debug messages: ids, paths, counts and errors, never session content |
| `<app dir>/debug-log.on` | when you tick the app's Help → Debug log (removed when you untick it) | turns the debug log on at the next start |
| `<app dir>/server.json` | while a server runs | its port and process id, for `ccboard audit` |
| `<app dir>/panes/<id>/` and its `ccboard-install.json` | `ccboard panes install` or the board's install | a copy of the pane's folder, and the permissions you accepted for it |
| the file you name (or `ccboard-<time>-<id>.<format>` in the current folder) and `<that file>.redact.txt` | `ccboard export` | the export; with `--redact`, also the report of what was replaced (never the secrets) |
| `~/Library/Application Support/com.felipeburry.ccboard/.window-state.json` (macOS; the platform's config folder elsewhere) | desktop app, when it quits | the window's position and size |
| `~/Library/LaunchAgents/ccboard.plist` (macOS; the platform's equivalent elsewhere) | desktop app, only when you tick "Launch at login" (removed when you untick it) | starts the app when you log in |

`<app dir>` is `~/Library/Application Support/ccboard` on macOS, the platform's data
directory on Linux and Windows, or `$CCBOARD_DIR` when that is set. Nothing else is
written.

## What it deletes

- **Old archived sessions**, while recording is on: about two minutes after the app or
  `ccboard serve` starts and then once an hour, the archived sessions older than "Keep the
  archive (days)" (90 by default) are removed, then the oldest ones until the archive is
  under "Keep the archive (MB)" (2,000 by default), with their rows in the database. Set
  either to 0 for no limit. A session used in the last 24 hours, or one another ccboard
  is still recording, is never removed; your notes and bookmarks always stay. Only
  ccboard's own copies are removed, never Claude Code's logs. `ccboard clean
  --archive-days N --archive-max-mb N --dry-run` shows what would go.
- Its own temporary and lock files.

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
