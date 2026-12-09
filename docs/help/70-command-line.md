# The command line

`ccboard` works without the board too. `ccboard <command> --help` says more about each.

- `status`: Claude's state in one line; the exit code is the state (0 working, 1 your
  turn, 2 needs approval, 3 needs input, 4 not running, 5 no session, 6 an error).
- `sessions`: the archived sessions.
- `grep`: search every archived session (commands, files, prompts, answers, notes).
- `stats`: per day and project: turns, cost, working and waiting time, failures, tests.
- `history`: the earlier sessions that changed a file.
- `approvals`: the commands you approved by hand, and the allow rules to paste.
- `export`: a session as Markdown, HTML, JSON or a review.
- `clean`: remove stale lock files, and old archived sessions when asked (`--dry-run`
  shows what would go).
- `serve`: serve the board on this machine (and, with `--tailscale`, your tailnet).
- `reindex`: rebuild the database from the archive.
- `query`: a read-only SQL query on the database.
- `ps`: the ccboard processes running on this machine.
- `hook`: what Claude Code runs on its events; `init` registers it (and asks first).
- `audit`: everything ccboard reads, writes and listens on, with the real paths.
- `panes`: install, list and remove your own panes; `pane dev` while you write one.
- `config`: `config export <file>` writes your settings and saved layouts to a file,
  `config import <file>` merges one back (it shows the changes and asks).
- `measure`: CPU and memory of every ccboard process and Claude Code for a while.
- `debug`: `debug on` / `debug off` turns the debug log on or off from the next start,
  `debug send` gathers it into a zip on the Desktop (Troubleshooting).

`ccboard --help` lists them all, including one that imports an earlier tool's archive.

## With only the desktop app

The command is inside the app. In Terminal, on macOS:
```
/Applications/ccboard.app/Contents/MacOS/ccboard serve
```
prints an address with its token: open it in a browser on this Mac. To open the board from
your other devices on your own tailnet (Tailscale installed and logged in here):
```
/Applications/ccboard.app/Contents/MacOS/ccboard serve --tailscale --allow you@example.com
```
`--allow` limits it to your Tailscale login; without it, anyone on your tailnet who has the
address can open it. It runs while the Terminal window is open; `Ctrl+C` stops it. The app's
own window keeps working meanwhile.
