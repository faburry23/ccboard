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
  plot, agents, approvals, a web page, and two games.
- Settings, layouts, notes and bookmarks are kept with recording off too.

### Desktop app (macOS)
- Menu bar icon in the state's colour; notifications for approval, a question, the end of
  a turn and a dangerous command or secret (state and pane name only, never the
  session's content); links and saving through the system; launch at login; a webhook.
- Help → Install hook… (Update…, Remove…) registers the `ccboard` command bundled in the
  app as Claude Code's hook, after asking; Help → Debug log turns the debug log on from
  the next start, and Help → Open debug log shows it.

### Phase 9: attention, looking back, seeing the work
- A menu bar in the app (the screens, layouts, theme, density, help) and a help screen.
- Attention: a reminder after N idle minutes with the window hidden, a notice when a
  background task ends, quiet hours with one summary after, a loop detector (a command
  that fails again and again, a file edited over and over with nothing run, tests that
  never pass), and a quick glance in the tray's menu.
- Looking back: a search screen over prompts, commands, files, answers and notes (the
  prompt library), the approvals pane with the rules to add, a day view in the sessions
  screen, and exporting one turn.
- Seeing the work: the agents pane, opening a changed file in your editor at its line,
  side-by-side diffs (`v`), and copying the whole board as text (`Ctrl+y`).
- Health: what the parser could not read, by shape (never values); `ccboard config` for
  settings and layouts.
- The hook from the app (Help → Install hook…), a lighter first page for long sessions,
  panes that show what fits their size, and find in a pane (marks, a counter, `Enter` and
  `Shift+Enter` to step).
- Several running sessions as rows in the strip, a click follows one; ↑ and ↓ select the
  next and previous entry; `c` clears what errors and tasks show, `d` shows it again.
- Following: a strip row locks the window onto its session, which stays on the board
  when it ends and comes back after a restart while it runs; rows show whenever a running
  session is not the one on the board; `F` (View → Follow newest session) lets go. When
  the session on the board ends, the strip says so and offers the one running now. In
  Sessions, a running session opens live (Follow); Replay is there for every row. Two
  settings, When a new session starts and When the session on the board ends (switch, ask
  or stay; both ask), and `/clear` or `claude` again in the same folder are followed at once.
- Install hook… from a copy of the app outside Applications asks first (Install anyway or
  Cancel): the hook would point into a folder that can change.
- A line of code such as `tokens: bool,` is no longer reported (or redacted) as a secret;
  `API_TOKEN=…` and the like still are.
- Closing a resumed copy of a session no longer hides the original, still running in
  another terminal.
- The panes' "Follow all" is now **Catch up** (View → Catch up (every pane), `f`; the
  marker says "catching up in N s"), so "follow" means only which session the board
  shows. A changed key for it is kept. Your own panes: `props.following` is now
  `props.atLatest` (`@ccboard/pane-sdk` 0.2.0).
- The help says how to run `ccboard serve` (and `--tailscale`) from the command inside the
  desktop app.
- Help → Check for updates… opens the releases page in the browser (ccboard asks nothing
  itself).
- Turning on Help → Debug log offers to restart ccboard now, so the log starts at once.
- Settings → Webhook URL has a Send a test button: it posts a test message to the address
  typed and says how it went ("sent (200)", or the error); the help has the ntfy steps.
- The debug log has a heartbeat once a minute (windows, sessions followed, memory, how far
  each session's log is read).
- The debug log keeps one file per run, deleting runs older than 7 days and beyond 50 MB
  (Settings → Keep debug logs); `ccboard debug on | off | send` turns it on and gathers it
  into a zip on the Desktop when the app does not open.
- The debug log starts with the build (version and commit) and the machine, records a
  crash's backtrace, and says when an earlier run ended without quitting.
- The debug log says why the window followed a session, asked, or let go, and lists the
  running sessions as they change (ids and yes/no only).
- The app no longer opens on an empty board at some starts.
- `claude --resume` no longer leaves empty ENDED tabs behind, and a session is asked about
  and gets its tab once it has a first prompt.
- "Stay" on an ended session is remembered: going back to its tab no longer asks again.
- A session that ends keeps its tab, marked ENDED, until you close it with ×, so its
  conversation stays a click away.
- A pinned tab (📌): look at another session, and after a minute without touching the
  board the window comes back to the pinned one; the strip counts down, and a click on the
  count opens its options (on or off, the seconds, Go back now). `F` shows the newest running session and
  unpins; back to live returns to where you were; a restart reopens on the pinned session
  (or the one shown last). The rows run oldest on the left.
- A new session in another folder now asks (or switches, as set) also right after the app
  starts or reconnects; the first list of running sessions was being lost.
- A new Claude Code session followed before its first prompt (by a strip row, Follow,
  Switch, or after `/clear`) now fills the board once it starts, instead of staying empty.
- A background agent launched without `run_in_background` (newer Claude Code) shows as
  running in the agents pane until it ends, not as done at once.
- A tool the API runs itself (the advisor) shows in messages as "used advisor", and no
  longer counts as an unknown log shape.
- The Web page pane is turned off (YouTube no longer plays embedded, and a site does not
  fit a pane); a layout that has it shows a notice there.
- A tester kit (`make tester`): the app with a guide, for someone trying it on their Mac.

### Your own panes
- Install a folder as a sandboxed pane (`ccboard panes install`), with the `@ccboard/pane-sdk`
  package, a dev loop (`ccboard pane dev`) and four examples.
