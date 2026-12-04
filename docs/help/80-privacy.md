# Privacy

- **It reads** Claude Code's session logs and its live status files, the large outputs
  Claude Code spilled to disk, your project's files only while the files pane is open, and
  a background task's last lines only while you look at it.
- **It writes** only in its own data folder: a copy of each session (the archive), a
  database, its settings and your panes. Claude Code's `settings.json` only when you say
  yes to Help → Install hook… (or Update, or Remove) or run `ccboard init`: the hook's
  three entries, after showing the change and asking.
- **It deletes** old archived sessions past the limits you set, never Claude Code's own
  logs.
- **It listens** on `127.0.0.1` only, behind a random token, unless you add `--tailscale`.
- **It sends** nothing, except the webhook you set, which carries the state and never the
  session's content.
- **It never** sends input to Claude, runs `claude`, or reads your credentials. The one
  exception is yours to turn on: the hook can carry the open to-dos of the previous
  session into a new one ([the hook](10-start.md#the-hook-optional)).

`ccboard audit` prints the same list with the real paths on your machine.
