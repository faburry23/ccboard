# Changelog

## Unreleased

### Core and command line
- Reads Claude Code's session logs as they grow: prompts, answers, tool calls and their
  results, to-dos, background tasks, context, usage and cost; counts what it does not
  understand instead of failing.
- Finds the live session for a folder (hook pointer files, Claude Code's live status, the
  newest log) and Claude's state: working, your turn, needs approval, needs input.
- Watchers for dangerous commands, secrets in output and unverified claims; your own
  risk rules in `rules.toml`.
- An archive of every session and a SQLite index: search, statistics, file history,
  approvals, notes, bookmarks, layouts, settings; retention by age and size, applied once an
  hour; `reindex` rebuilds the index from the archive.
- Exports as Markdown, HTML, JSON and a review, with secrets redacted by default from the board and the HTTP API (`ccboard export --redact` on the command line).
- `ccboard`: `status`, `sessions`, `grep`, `stats`, `history`, `approvals`, `export`,
  `clean`, `reindex`, `query` (read-only SQL), `ps`, `hook`, `init`, `audit`,
  `import-ccview`, `panes`, `measure`, `serve`, `config` (settings and layouts to a
  file and back).
- `CCBOARD_DEBUG=1` writes a debug log in the data folder.

### Server and board
- A local server (token, origin check, optional Tailscale with a login gate) sends the
  session to the board over one WebSocket.
- The board: a strip with the state, a layout of panes you split, move, close and save
  (`Ctrl+p`, dividers, `Ctrl+Alt+arrows`), zoom, a selection every pane follows,
  following and pausing, filters, bookmarks, copy, history on demand, replays of archived
  sessions, settings with a keys editor, export, two themes.
- Panes: commands, messages, diffs, turns, to-dos, recap, errors, questions, files, cost,
  tests, tasks (with live output), web, git, timeline, context, system, notes, history,
  plot, a web page, and two games.
- Settings, layouts, notes and bookmarks are kept with recording off too.

### Desktop app (macOS)
- Menu bar icon in the state's colour; notifications for approval, a question, the end of
  a turn and a dangerous command or secret (state and pane name only, never the
  session's content); links and saving through the system; launch at login; a webhook.
- Help → Install hook… (Update…, Remove…) registers the `ccboard` command bundled in the
  app as Claude Code's hook, after asking; Help → Debug log turns the debug log on from
  the next start, and Help → Open debug log shows it.

### Your own panes
- Install a folder as a sandboxed pane (`ccboard panes install`), with the `@ccboard/pane-sdk`
  package, a dev loop (`ccboard pane dev`) and four examples.
