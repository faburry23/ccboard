# ccboard — the plan

A desktop monitor for Claude Code sessions, built with Rust and Tauri.
Written 2026-11-26 by the lead. Rewritten the same day for clarity.

This document is the complete specification. It is written for an engineer who
codes well but has not seen this project before. Read it top to bottom once
before writing any code. Then work the phases in section 14 in order.

The previous product, `ccview` (Python, Textual), was the **reference**: this one was
rebuilt from it with a different user interface and a different language, reusing its
knowledge (the log format, the parsing rules, the watchers, the tests and the fixtures).
Paths written as `ref:` (for example `ref:src/ccview/parser.py`) name files of that
project. It is no longer available (removed 2026-12-07): those paths are provenance only.
What was needed from it is here: `docs/LOG_FORMAT.md`, `tests/fixtures/` and the code.

The working name of the new product is `ccboard`. The owner may rename it later.

---

## 1. What we are building

A window that shows what Claude Code is doing, live, in many small panes at once.
Think of a factory control room: every instrument is visible all the time, and you can
zoom into one of them when you need detail.

- It runs on a second monitor while the user works with Claude Code in a terminal or
  an IDE.
- It **reads** the session log file that Claude Code writes. It never writes to Claude,
  never sends keystrokes, never calls any API, never touches credentials.
- It must be **light**: open all day, 0 % CPU when nothing happens, small memory.
- It must be **nice**: real colours, two themes, readable from a distance, smooth.
- It must work on macOS first, and build for Linux and Windows from the same code.
- The same user interface also opens in a browser tab, on the same machine or on
  another device on the user's private network. No special code for any device.

### 1.1 What we are NOT building
Do not build any of these, even if they look useful or easy:

- Anything that sends input to Claude Code or controls it.
- A terminal emulator inside the app. The user keeps their own terminal.
- Electron. We use Tauri.
- Native user interfaces per operating system. One web user interface for all.
- Support for other coding agents. Only Claude Code.
- Mobile apps, app stores, watches, accounts, servers for other people, team features.
- A plugin marketplace or a plugin store. User panes (phase 8) load from a local folder only.

If a step seems to need one of these, stop and ask the owner.

---

## 2. Words used in this document

| Word | Meaning |
|---|---|
| **Session** | One Claude Code conversation. One `.jsonl` log file. One session id. |
| **Log line** | One line of the `.jsonl` file. One JSON object. |
| **Event** | One parsed fact from the log: a prompt, a tool call, a result, a to-do update... (Appendix A). |
| **Turn** | One user prompt and everything Claude does until the next user prompt. Turns are numbered from 1. |
| **Adapter** | The code that turns log lines into events. There is one adapter: Claude Code. |
| **Derived state** | Structures built from the events: the list of turns, of files touched, of tests run, the cost... |
| **Follower** | For one session: finds the log, reads new lines as they appear, runs the adapter, updates derived state. |
| **Hub** | Holds followers and sends their output to connected clients. |
| **Frame** | One JSON message between the hub and a client (Appendix B). |
| **Board** | The user interface: the window with the panes. A web page. |
| **Pane** | One module of the board that shows one kind of information (commands, diffs, cost...). |
| **Tile** | The small rendering of a pane: a few lines, no scrolling. |
| **Full view** | The large rendering of a pane: everything, with scrolling and controls. |
| **Leaf** | One rectangle of the layout that holds one pane. |
| **Layout** | The tree of splits and leaves. Saved by name. |
| **Strip** | The bar across the top of the board that shows the session's state. |
| **Selection** | The turn (or tool call, or file) the user clicked. Every pane highlights it. |
| **Following** | A pane that scrolls to the newest entry by itself. |
| **Paused** | A pane that stopped following because the user is looking at something. |
| **Passive pane** | A pane that only redraws when new data arrives. |
| **Active pane** | A pane that has its own loop (a game, an animated chart, a web page). |
| **Finding** | Something a watcher noticed: a dangerous command, a secret in an output, an unverified claim. |
| **Live status** | What Claude Code is doing right now: working, your turn, needs approval, needs input, not running. |
| **Hook** | A small command Claude Code runs on events (session start, notification, stop). Ours tells the app which session is live. |
| **Pointer file** | A file our hook writes with the path of the live session's log. |
| **Wake file** | A file our hook touches so the follower re-reads immediately. |
| **Skipped** | Counters of log lines or blocks the adapter did not understand. Shown to the user. |

---

## 3. How the user experiences it

### 3.1 First run
1. The user installs the app and opens it. A tray (menu bar) icon appears. A window
   opens with the board, empty, and one sentence: "No Claude Code session found in a
   project yet. Run `ccboard init` to install the hook, or start Claude Code."
2. The user runs `ccboard init` in a terminal. It shows the JSON snippet to add to
   `~/.claude/settings.json`, asks "Add it now? [y/N]", and adds it on `y`.
3. The user starts `claude` in a project folder. Within one second the strip shows the
   project and the state, and the panes start filling.

### 3.2 The board

```
┌─────────────────────────────────────────────────────────────────────────────┐
│ ◐ WORKING · 1m20s · $ uv run pytest -q           claude_visual · turn 14    │  ← strip
├───────────────────────┬─────────────────────────┬───────────────────────────┤
│▌commands        3 ✗   │▌diffs           2 files │▌todos            4/9      │
│ ...                   │ ...                     │ ...                       │  ← panes
│                       │                         │                           │
├───────────────────────┼─────────────────────────┼───────────────────────────┤
│▌messages              │▌tests          12 ✓ 1 ✗ │▌cost        $4.21 · 62 %  │
│ ...                   │ ...                     │ ...                       │
└───────────────────────┴─────────────────────────┴───────────────────────────┘
```

- **The strip** (top, full width, large type): a state icon and word in the state's
  colour, how long in that state, what Claude is doing right now (the running
  command, the file being edited, or "thinking"), the project name, the turn number.
  With several sessions running, one row per session; clicking a row switches the
  board to that session.
- **The panes** fill the rest in a fixed layout of splits. Each pane has a frame: a
  3 px coloured edge on the left and a title row with the pane's name and its own
  counters. The edge is neutral when quiet, accent-coloured when something arrived in
  the last 5 s, red when the pane holds a danger finding or something that needs the
  user. An alarm (a finding, an approval prompt) pulses the edge three times. Nothing
  ever moves or rearranges by itself.
- **Tile or full view.** List panes always show their list (their full view, at any
  size; additions.md 9.1). State panes (cost, context, system, git, questions, notes)
  show a tile when their leaf is small (below the pane's declared threshold) and their
  full view when it is large. The user does not choose; the size does.
- **Zoom.** Press `z` or double-click a title row: that pane fills the board as a full
  view. A click never zooms: it selects (additions.md section 1). Press `Esc` or `z`: back, with the board exactly as it was. The
  other panes kept updating while zoomed.
- **Selection.** Click an entry (a command, a turn, a file) in any pane: every other
  pane highlights what it has for that turn and scrolls to it if it is in full view.
  `[` and `]` move the selection one turn back or forward in every pane.
- **Idle looks idle.** When Claude is not working, nothing animates, no spinner, no
  timer. The strip says "YOUR TURN" or "NOT RUNNING" and stays still.

### 3.3 Inside a full view
These behaviours come from the reference and must be kept the same:

- **Following.** The pane scrolls to the newest entry while Claude works. It pauses
  when the user scrolls up, clicks, expands an entry, filters, or when a selection
  arrives from another pane. A "paused" marker appears at the bottom: "⏸ paused ·
  following again in 20 s · click or press f". It follows again after 20 s without
  interaction, on `End` or `f`, on a click on the marker, or when scrolled to the
  bottom. Entries that arrive while paused start under a thin "── new ──" divider.
- **History.** A list pane shows what its slice keeps, the newest 5,000 entries
  (additions 9.2; the board's first page holds the newest 2,000 events, 9.7b). Selecting
  an older turn asks the
  hub for that turn's events and rebuilds the pane from there, with a marker
  "⟲ history from turn N · End for live".
- **Filter.** `/` opens a text box in the pane. Only entries containing the text stay
  visible. `Esc` clears it. Every occurrence of the text is marked in the entries that
  stay, the box counts them ("3 of 12"), and `Enter` / `Shift+Enter` in the box (or the
  box's ↓ ↑ buttons, or `Ctrl+g` / `Ctrl+Shift+g` in the pane) step through them,
  expanding a collapsed entry when the match is inside it (step 9.9).
- **Expand.** `Enter` or double-click on an entry shows all of it (full output, full
  diff, full prompt). Again collapses.
- **Copy.** `y` copies the entry's main text (the command, the path, the prompt).
  `Y` copies its output or diff.
- **Bookmarks.** `b` bookmarks the selected turn (again removes it). `B` selects the
  next bookmarked turn. Bookmarks show in the turns pane and in exports.

### 3.4 Keys
Every key has an id, a default, a description and a scope. The settings screen lists
them, lets the user change one by pressing the new key, refuses clashes and says why,
and every hint in the interface shows the current key. Defaults:

| id | key | what | scope |
|---|---|---|---|
| `zoom` | `z` | zoom the focused pane / back | board |
| `back` | `Escape` | leave zoom, clear filter, close dialogs | board (fixed, not changeable) |
| `prev_turn` / `next_turn` | `[` / `]` | move the selection one turn | board |
| `follow` | `f` | follow again in every paused pane | board |
| `filter` | `/` | filter box in the focused pane | board |
| `copy` / `copy_more` | `y` / `Y` | copy the entry / its output or diff | board |
| `mark` / `next_mark` | `b` / `B` | bookmark / next bookmark | board |
| `export` | `e` | export dialog | board |
| `settings` | `,` | settings screen | board |
| `sessions` | `s` | sessions screen | board |
| `pane_menu` | `Ctrl+p` | pane menu: add, change, move, close, zoom, layouts (additions.md 6) | board |
| `close_pane` | `Ctrl+w` | close the focused pane (additions.md 6) | board |
| `focus_left/right/up/down` | `Alt+arrows` | move focus between panes | board (fixed) |
| `resize_left/right/up/down` | `Ctrl+Alt+arrows` | the focused pane shrinks (left, up) or grows (right, down) by 5 % (additions.md 9.3) | board (fixed) |
| `expand` | `Enter` | expand or collapse the entry | entries |
| `select` | `click` | select the entry | entries (fixed) |
| `toggle_done` | `d` | todos, tasks: show finished items | pane |
| `failures_only` | `x` | commands, tasks: only failures | pane |
| `notes_toggle` | `n` | messages: show progress notes | pane |
| `files_touched` | `t` | files: touched only | pane |
| `files_view` | `v` | files: file or its changes | pane |
| `files_history` | `h` | files: the file's versions | pane |
| `new_entry` | `Ctrl+n` | notes: new timestamped entry | pane |
| `help` | `?` | the help screen (phase 9) | board |
| `search` | `S` | the search screen (phase 9) | board |
| `copy_board` | `Ctrl+y` | copy the board as text (phase 9) | board |
| `open_editor` | `Ctrl+o` | files, diffs: open the file in your editor (phase 9) | entries |
| `diff_side` | `v` | diffs: side by side or unified (phase 9) | pane |
| `find_next` / `find_prev` | `Ctrl+g` / `Ctrl+Shift+g` | commands, diffs, messages, errors, turns: the next / previous match of the filter (step 9.9) | pane |

Clash rules (port from `ref:src/ccview/keys.py` and `ref:tests/test_keys.py`, with the
fixes the review of 2026-11-26 asked for):
1. Two actions with the same scope may not share a key.
2. A board-scope key may not equal a pane-scope or entries-scope key (the pane's would
   hide the board's while that pane has focus).
3. An entries-scope key may not equal a pane-scope key (an entry has focus almost
   always, so the pane's key would be unreachable).
4. Exception to 1–3: two actions that are both still at their defaults may overlap.
5. Fixed keys (`Escape`, `Tab`, arrows with any modifier, `Home`, `End`, `PageUp`,
   `PageDown`, `Ctrl+c`, `Ctrl+q`, `Cmd+q`, `Cmd+w`) cannot be assigned.

### 3.5 Active panes: games, charts, web pages
- A **passive** pane (every information pane) may stay visible all day. It does no work
  between data updates.
- An **active** pane runs its loop only while it is **visible and zoomed or focused**.
  As a tile it shows a static card (the game's name and high score, and "Claude is
  working, play while you wait" when the state is working). When hidden, unfocused,
  zoomed away, or when the window is minimised, its loop **stops**. When Claude's
  state changes to needs-approval or needs-input, an active pane stops and shows the
  state in large type; the strip pulses.
- Games: the runner (port of `ref:src/ccview/ui/play.py`) and snake. Keys reach the game
  only while it has focus.
- A **web pane** shows a web page (documentation, a video) inside the app. It is an
  active pane: unloaded when hidden. It never receives session data.

### 3.6 Other screens
- **Settings** (`,`): theme (system, dark, light), density (comfortable, compact),
  follow-again seconds (20), notifications on/off per event, launch at login, recording
  on/off, archive retention (days, MB), keys, the Tailscale option (phase 7).
- **Sessions** (`s`): a table of archived sessions (date, project, title, turns, cost,
  size) with a search box. Opening one shows it on the board, read-only, replayed at
  a chosen speed. A "back to live" button returns to the live session.
- **Export** (`e`): format (Markdown, HTML, JSON, review), redact secrets (on), full
  outputs (off). Saves through the system dialog. In a browser tab it downloads. Phase 9:
  "only turn N" when a turn is selected.
- **Help** (`?`, phase 9): the documentation inside the board, from `docs/help/`, with a
  table of contents and a filter box; every key shown with its current binding.
- **Search** (`S`, phase 9): full-text search over every archived session; a hit opens
  that session as a replay positioned at the hit's turn. With an empty query it lists the
  newest entries of one kind (the prompt library is "prompts" with no query).
- **The day view** (phase 9): at the top of the sessions screen, a year of squares, one
  per day, coloured by working time (or cost, turns, test pass rate); a click filters the
  table to that day.
- **The menu bar** (phase 9, desktop app): ccboard (About, Settings…, Quit), File
  (Export…, Sessions…, Close Window), Edit (the system's), View (Zoom pane, Pane menu…,
  Layouts, Follow all, Theme, Density), Window (the system's), Help (ccboard Help, Keys,
  Open data folder, Open debug log, Install hook… — step 9.6, optional). Every item does
  what the key does.

### 3.7 Tray and notifications (desktop app only)
- The tray icon shows the state with one of five icons: working, your turn, needs
  approval, needs input, not running. Its menu: Open board, Sessions, Recording on/off,
  Launch at login, Quit.
- Closing the window keeps the app in the tray. Clicking the icon reopens the window.
- Notifications (each one can be turned off): Claude needs your approval; Claude asks
  a question; Claude finished (your turn); a finding (danger, secret). Unverified claims do
  not notify (additions.md 9.5): they stay in the errors pane and colour its edge.
  The text is the state and the pane name, **never the content** of the session.
  Clicking a notification brings the board to the front on that session (additions.md 2.2).

---

## 4. Technology (final)

| Part | Choice | Version | Why, in one line |
|---|---|---|---|
| Core, server, CLI, app shell | Rust | current stable | Safe parsing of untrusted text all day; one build for three platforms; same language as Tauri. |
| Desktop shell | Tauri | 2.x | Uses the system webview: 10–15 MB installed, 40–80 MB open. |
| Board | React + TypeScript + Vite | React 18, TS 5, Vite 6 | Best-known web stack; least room for mistakes. |
| Board state | Zustand | 5 | Small, simple store. |
| Long lists | `@tanstack/react-virtual` | 3 | Renders only visible rows. |
| Markdown | `react-markdown` | 9 | Safe by default (no raw HTML). |
| Code colours | `highlight.js` | 11 | Commands and file previews. Not built: plain text (Decisions log, 2026-12-04). |
| Charts | uPlot | 1.6 | Tiny, built for live time series. |
| Database | SQLite via `rusqlite` features `bundled`, `fts5` | 0.4x | One file, full-text search. |
| File watching | `notify` | 7 | 0 % CPU when nothing changes. |
| HTTP + WebSocket | `axum`, `tokio`, `tower-http` | current | Serves the board and the frames. |
| Diffs | `similar` | 2 | Unified diffs. |
| Shell splitting | `shlex` | 1 | The risk watcher splits commands like the reference. |
| Processes | `sysinfo` | 0.3x | The `ps` command, the system pane. |
| CLI parsing | `clap` | 4 | |
| Logging | `tracing`, `tracing-subscriber` | | To a file when `CCBOARD_DEBUG=1`. |
| JSON | `serde`, `serde_json` | | |
| Errors | `thiserror` (library), `anyhow` (binaries) | | |
| Paths | `directories` | | The app directory per OS. |
| Local time | `chrono` | 0.4, default features | Phase 9 only: the machine's own UTC offset for the day heatmap and the quiet hours. No time-zone database (`chrono-tz` is not allowed); every use takes the offset or the time as a parameter so tests never read the machine's zone. |
| Static files | `rust-embed` | | The built board inside the binary. |
| Allocator (the two programs only) | `mimalloc` | 0.1 | Gives freed memory back and fragments less: 150 MB less RSS after a big session is opened (Decisions log, 2026-12-03 · 9.7). The core, a library, names no allocator. |
| Tests (Rust) | `cargo test`, `insta`, `assert_cmd` | | |
| Tests (board) | `vitest`, `@testing-library/react` | | |
| Lint | `cargo clippy -D warnings`, `cargo fmt`, `eslint`, `prettier` | | |
| Node, pnpm | Node 22, pnpm 9 | | |

**Rule:** no other library without a line in the Decisions log (section 18) saying why.
**Rule:** the `ccboard-core` crate must have **no network library** in its dependency
tree. CI checks this (step 0.2).

### 4.1 One way for the board to talk to the core
There is exactly **one** transport: a WebSocket to a local HTTP server. This is true
in the desktop app and in a browser tab. The desktop app starts the server inside its
own process on `127.0.0.1` on a random free port and opens its window on that URL.
`ccboard serve` starts the same server from the terminal and prints the URL. So the
board is the same page everywhere, and anything that works in the window works in
Chrome, where it is easy to debug. There is no Tauri IPC in the board.

Native actions the board needs (show a notification, open a URL in the system browser,
save a file) go as frames to the server, which calls a `Shell` trait. The desktop app
implements `Shell` with Tauri plugins; `ccboard serve` implements it with no-ops (and
a browser download for saving).

---

## 5. Repository layout

```
ccboard/
  Cargo.toml  Cargo.lock      Rust workspace
  rust-toolchain.toml         the Rust channel and components
  deny.toml                   cargo deny: the core's network ban
  crates/
    core/                     ccboard-core (library). No network code.
      src/model.rs            events (Appendix A)
      src/adapter/            the Adapter trait and Skipped counters; claude/, the Claude Code adapter
      src/state/              derived state (one file per structure)
      src/follow/             locator.rs, tailer.rs, status.rs, wake.rs, watch.rs, follower.rs
      src/watch/              risk.rs, secrets.rs, claims.rs, loops.rs, rules.rs (rules.toml), shell.rs
      src/store/              db.rs (schema), archive.rs, index.rs, search.rs, notes.rs, layouts.rs,
                              settings.rs, config.rs (the settings file), query.rs, change.rs
      src/export/             markdown.rs, html.rs, json.rs, review.rs, redact.rs, transcript.rs
      src/protocol/           frames.rs, hub.rs, requests.rs, notify.rs, system.rs
      src/shell.rs            the Shell trait
      src/hook_setup.rs       the hook's entry in Claude Code's settings.json (init, the app)
      src/footprint.rs        the one table of what ccboard reads, writes and sends (section 11)
      src/paths.rs, project.rs, panes.rs, taskout.rs
                              folders and paths; the project's files; user panes; task output
    serve/                    ccboard-serve (library): axum server, token, Tailscale identity,
                              webhook; board/ is the placeholder page embedded without app/dist
    cli/                      ccboard (binary): every command; hook.rs is the hook itself
  app/
    src-tauri/                the Tauri app: starts the server, tray, menu bar, window,
                              notifications, Shell impl
    src/                      the board (React)
      main.tsx, App.tsx
      store/                  Zustand stores (board and ui), frame handling
      transport/              WebSocket client with reconnect, history requests
      layout/                 tree.ts (the model), Board.tsx (splits, leaves, dividers, zoom)
      shell/                  Shell, Strip, PaneFrame, PaneMenu, Screens (settings with the keys
                              editor, sessions, export), Search, Help, DayView, hash
      panes/<name>/           index.tsx and <name>.test.tsx (commands: manifest.ts, Tile.tsx,
                              Full.tsx); registry.ts, definePane.ts, types.ts
      userPanes/              installed panes in their sandboxed iframes
      lib/                    virtual list, keys, theme, find, fit, jump, follow, formatting
      test/                   helpers the tests share
  sdk/pane-sdk/               @ccboard/pane-sdk: TypeScript types and helpers for user panes (phase 8)
  examples/panes/             example user panes, e.g. letter-count (phase 8)
  docs/
    SCHEMA.md                 the SQLite tables and columns, generated from the code (step 1.11)
    LOG_FORMAT.md             copied from ref:NOTES.md §1–10 and "Drift detection"; maintained here
    PANES.md                  how to write a pane (section 9 + an example)
    USER_PANES.md             how to write and install your own pane (phase 8)
    PROTOCOL.md               Appendix B, kept current
    SECURITY.md               what is read, what is written, what listens, what never happens
    EXPORT.md                 the export formats
    MEASURE.md                budgets and measured numbers (section 15)
    PARITY.md                 the reference's panes and keys, and what is here
    help/                     the help screen's pages (bundled into the board)
    review/                   the trace review of 2026-12-02 and its fix plan
  scripts/                    check-links.mjs (lint), tray-icons.py, tester/ (the tester kit)
  tests/fixtures/             copied from ref:tests/fixtures (scrubbed), new ones added here
  .github/workflows/          ci.yml, bench.yml (pull requests to main), release.yml (tags)
  Makefile                    dev, test, lint, fmt, build, measure, bench, examples, tester
  PLAN.md                     this file
  additions.md                the owner's answers; binds like this file and wins
  CLAUDE.md                   notes for Claude Code sessions here
  TODO.md                     open work, short
  review.md, issues.md        the lead's review; problems seen in use, until confirmed gone
  CHANGELOG.md  LICENSE  README.md
```

---

## 6. How data flows, step by step

1. Claude Code appends a line to `~/.claude/projects/<encoded-project>/<session-id>.jsonl`.
2. The **tailer** gets a file-system notification (or, if watching fails, polls every
   1 s), reads from its saved byte offset to the end, and splits complete lines. A
   partial last line waits for the next read.
3. The **adapter** turns each line into zero or more **events**. What it does not
   understand is counted in **Skipped**, never crashes.
4. The **watchers** look at the new events and may add **Finding** events.
5. The **derived state** applies the events: a new tool call goes into `calls`, a file
   edit into `files`, a `cost-state` line into `cost`, and so on.
6. The **recorder** appends the raw lines to `archive/<session-id>.jsonl` and the
   **indexer** writes rows to SQLite.
7. The **hub** sends to every subscribed client: an `events` frame with the new events,
   and `state` frames with what changed in the derived state.
8. The **board** receives the frames, updates the store, and the panes that use those
   slices re-render. A pane that is following scrolls to the bottom.

Example: the line
`{"type":"assistant","message":{"content":[{"type":"tool_use","id":"toolu_1","name":"Bash","input":{"command":"uv run pytest -q"}}]},...}`
becomes a `ToolCall{id:"toolu_1", name:"Bash", summary:"$ uv run pytest -q"}` event;
`calls` gets a new running call; the commands pane shows it with a running marker; the
strip's "doing" text becomes `$ uv run pytest -q`; the risk watcher finds nothing.
When the matching `tool_result` line arrives, a `ToolResult` event closes the call with
its duration and status, and the tests state detects a pytest run and records its
counts.

**Replay.** When a follower starts on a log that already has content, it reads it all
first and marks those batches `replay: true`. The board skips animations during replay
and the panes only render the final state once replay ends.

---

## 7. The core (Rust)

### 7.1 Adapter
```rust
pub trait Adapter {
    fn feed(&mut self, line: &[u8]) -> Vec<Event>;   // one log line in, events out
    fn skipped(&self) -> &Skipped;
    fn meta(&self) -> &SessionMeta;
}
```
The Claude Code adapter follows `docs/LOG_FORMAT.md` exactly. Port it from
`ref:src/ccview/parser.py` one part at a time, with the tests from
`ref:tests/test_parser.py`. Rules:
- Lenient at runtime: an unknown line type, block type or shape adds to `Skipped`
  (kinds: `line:<type>`, `block:<type>`, `orphan-result`, `second-result`, `bad-json`,
  `adapter-error`), and parsing continues.
- Strict in tests: `CCBOARD_REAL_LOGS=1 cargo test -p ccboard-core --test real_logs`
  parses every log under `~/.claude/projects` and fails if any `Skipped` count is
  non-zero. It prints counts only, **never log content**.
- A turn starts at each real user prompt (not meta, not a tool result, not a slash
  command, not a compaction summary). Queued prompts (typed while Claude works) are
  prompts too.

### 7.2 Follower
`Locator` finds the session for a project folder, in this order: a pointer file whose
`cwd` is the folder or a parent of it; a live Claude process in `~/.claude/sessions/*.json`
whose `cwd` matches and whose pid is alive; the newest `.jsonl` in the project's log
folder. `--session <id or path>` overrides. Port from `ref:src/ccview/locator.py` and
`ref:NOTES.md` "Decisions". `Tailer` as in section 6, port from `ref:src/ccview/tailer.py`,
including detection of a replaced or truncated file. `LiveStatus` reads
`~/.claude/sessions/<pid>.json` (`ref:src/ccview/status.py`); when that file is absent
or unreadable, infer: a tool call without result → `working`; the last event is an
answer (`AssistantText.final`) → `your_turn`; an open AskUserQuestion → `needs_input`;
no process → `not_running`. The wake file's mtime change triggers an immediate read.
`Follower` ties these together and emits `Batch{events, replay, status, state_deltas}`.

### 7.3 Derived state
One struct per slice, each with `fn apply(&mut self, e: &Event) -> Vec<Delta>` and
`fn snapshot(&self) -> Snapshot`:

| slice | holds | port from |
|---|---|---|
| `turns` | number, prompt, start, end, duration, counts of commands, edits, errors | `ref:src/ccview/turnstats.py`, `ref:src/ccview/ui/turns.py` |
| `calls` | tool calls paired with results: status, duration, risk level, summary | `ref:src/ccview/summary.py`, `ref:src/ccview/ui/commands.py` |
| `files` | touched files: kind (created, edited N, changed by command N, read), version history with +/− and `userModified` | `ref:src/ccview/versions.py`, `ref:src/ccview/files.py`, `ref:src/ccview/ui/files.py` |
| `diffs` | unified diff per edit, computed as soon as the call appears | `ref:src/ccview/diffs.py` |
| `tests` | test runs found in commands: tool, passed, failed, failing names, trend | `ref:src/ccview/testruns.py` |
| `todos` | the to-do list from both mechanisms | `ref:NOTES.md` §7, `ref:src/ccview/ui/todos.py` |
| `cost` | totals, per model, context size, estimate since the last `cost-state`, compaction forecast | `ref:src/ccview/costs.py`, `ref:src/ccview/ui/cost.py` |
| `context` | model, modes, MCP servers, skills, instructions, agents | `ref:src/ccview/ui/context.py` |
| `questions` | open AskUserQuestion, permission prompt, dialog; past answers | `ref:src/ccview/ui/questions.py` |
| `background` | background tasks and monitors | `ref:src/ccview/ui/tasks.py` |
| `errors` | everything that needed the user, by kind; plus the drift entry from Skipped | `ref:src/ccview/ui/errors.py` |
| `web` | WebFetch and WebSearch calls | `ref:src/ccview/ui/web.py` |
| `git` | branch, uncommitted files, commits this session (read-only `git` commands) | `ref:src/ccview/ui/git.py` |
| `timing` | per turn: thinking time, tool time by kind, gap | `ref:src/ccview/timing.py` |
| `findings` | all findings | `ref:src/ccview/watch/` |

The reference pane files tell you what each slice must contain: everything the pane
shows must be in the slice, because the board computes nothing from raw events.

### 7.4 Watchers
Pure functions `fn feed(&mut self, events: &[Event]) -> Vec<Finding>`. Port the rule
tables **verbatim** from `ref:src/ccview/watch/risk.py` (`RULES`, `RAW_RULES`),
`secrets.py`, `claims.py`, with their tests `ref:tests/test_risk.py`,
`ref:tests/test_secrets_watch.py`, `ref:tests/test_claims.py`. A secret finding never
contains the secret.

### 7.5 Store
One SQLite file, WAL mode, one writer (the follower's recorder thread). Tables:
`sessions`, `turns`, `prompts` (text), `answers` (text), `calls` (command, status,
duration, output head and tail), `files`, `file_versions`, `tests`, `findings`,
`notes`, `bookmarks`, `layouts`, `settings`, plus FTS5 tables `fts_prompts`,
`fts_answers`, `fts_commands`, `fts_paths`, `fts_notes`. The text tables exist so
that user scripts and user panes can answer questions with SQL (step 1.11, phase 8).
`docs/SCHEMA.md` documents every table and column and is generated from the code. Queries: search, sessions list, stats
(per day and project: turns, cost, working vs waiting time, failures, tests), history
(sessions that touched a file), approvals (commands approved by hand and the allow
rules to paste). Port behaviour from `ref:src/ccview/index.py`, `grep.py`, `stats.py`,
`history.py`, `approvals.py`, `marks.py`, `sessions.py`, `recorder.py`, `clean.py`.
The archive `.jsonl` is the source of truth: `ccboard reindex` rebuilds the database.

### 7.6 Exporters
Markdown, HTML, JSON, review. Redaction on by default for anything that leaves the
machine. Port from `ref:src/ccview/export/*.py`. Review format: per file changed, the
net diff from before the first change to after the last, with the note Claude wrote
before each change, then the commands that mattered and the open to-dos
(`ref:src/ccview/export/review.py`).

### 7.7 Shell trait
```rust
pub trait Shell: Send + Sync {
    fn notify(&self, title: &str, body: &str, session: &str, turn: u32);
    fn open_url(&self, url: &str);
    fn set_tray(&self, info: &TrayInfo); // state, since, folder, turn, what it waits for (9.2c)
    fn save_file(&self, suggested_name: &str, content: &[u8]) -> io::Result<Option<PathBuf>>;
    fn page(&self, id: &str, op: PageOp) {}  // a web page pane's webview (4.3)
    fn alert(&self, alert: &Alert) {}        // the webhook (6.2)
    fn recording(&self, on: bool) {}         // recording switched from the board (3.6)
}
```
`NoopShell` for `ccboard serve` and tests. `TauriShell` in the app. The trait as built is
in crates/core/src/shell.rs (review DOC-14).

### 7.8 Hook
`ccboard hook` reads JSON from stdin (`ref:NOTES.md` §9). On `SessionStart`: write
`<app dir>/sessions/<session-id>.json` with `transcript_path`, `cwd`, `time`. On
`Notification` and `Stop`: touch `<app dir>/wake`. Always exit 0. Print nothing.
Finish in under 50 ms. Opt-in `--carry-over`: on `SessionStart`, print the previous
session's open to-dos to stdout (this is the only thing that is ever printed; Claude
Code adds stdout to the model's context). Port from `ref:src/ccview/hook.py`.
Registration for `~/.claude/settings.json`:
```json
{"hooks": {
  "SessionStart": [{"hooks": [{"type": "command", "command": "ccboard hook", "timeout": 5}]}],
  "Notification": [{"hooks": [{"type": "command", "command": "ccboard hook", "timeout": 5}]}],
  "Stop":         [{"hooks": [{"type": "command", "command": "ccboard hook", "timeout": 5}]}]
}}
```

---

## 8. The protocol

JSON frames over one WebSocket (Appendix B has every frame). The flow:

1. Client connects to `ws://127.0.0.1:<port>/ws` and sends
   `{"type":"hello","v":1,"token":"<token>","client":"board"}`.
2. Server answers `{"type":"welcome","v":1,"server":{"version":"0.1.0"}}` or closes
   with code 4403 (bad token).
3. Client sends `{"type":"subscribe","sub":"main","project":null,"history":"all"}`.
   `project: null` means "the session the locator picks for the server's folder";
   a path means that project; `"any": true` means the newest live session anywhere.
4. Server sends `session` (which session), then `snapshot` frames (history in chunks
   under 1 MB, `more: true` until the last), then live `events`, `state`, `status`
   frames as things happen.
5. Client sends `select` when the user clicks; server broadcasts it to every other
   client on that session.
6. Client sends `ping` every 20 s; server closes a connection silent for 60 s. Client
   reconnects with backoff (1, 2, 4, 8, 15 s) and shows "last update N s ago".

Rules: unknown frame types and unknown fields are ignored by both sides. Every frame
carries `sub` when it belongs to a subscription. Events on the wire are Appendix A
with a `kind` field equal to the variant name.

---

## 9. The board (React)

### 9.1 Structure
- `transport/ws.ts`: connect, hello, reconnect, `send(frame)`, `onFrame(cb)`.
- `store/`: one Zustand store with slices mirroring the derived state, plus `events`
  (bounded ring buffer of 5,000), `status`, `session`, `selection`, `layout`,
  `settings`, `keys`, `ui` (zoomed pane, focused pane, filters per pane).
  `store/apply.ts` applies each frame type to the store. No pane touches the transport.
- `layout/`: the tree model (section 9.3), `Split` and `Leaf` components, draggable
  dividers (8 px hit area, min leaf 120×80 px), zoom.
- `shell/`: `Strip`, `PaneFrame` (edge, title, counters, tile/full switch, error
  boundary), `Settings`, `Sessions`, `Export`, `KeysEditor`.
- `panes/<name>/`: `manifest.ts`, `Tile.tsx`, `Full.tsx`, a test.
- `lib/`: `VirtualList` (wraps `@tanstack/react-virtual`, keeps the scroll anchored to
  the bottom while following), `keys.ts` (registry, clash rules, hints), `theme.ts`,
  `format.ts` (durations, sizes, money).

### 9.2 Pane contract
```ts
export interface PaneManifest {
  id: string;                      // "commands"
  title: string;                   // "Commands"
  kind: "passive" | "active";
  slices: SliceName[];             // which store slices the pane reads, e.g. ["calls", "status"]
  tileThreshold?: { w: number; h: number }; // state panes: show the tile when the leaf is smaller (CSS px)
  tile?: false;                    // list panes: no tile, the full view at any size (additions 9.1)
}

export interface PaneProps {
  mode: "tile" | "full";
  visible: boolean;                // false when hidden, zoomed away, or the window is hidden
  focused: boolean;
  selection: Selection | null;
  select(sel: Selection): void;
  copy(text: string): void;
  requestHistory(turn: number): Promise<Event[]>;
  filter: string;                  // current filter text for this pane ("" when none)
  following: boolean; pause(): void; follow(): void;
}
```
Rules for a pane:
- It reads data **only** from the store slices listed in its manifest, with the
  store's hooks. It never imports the transport. It never uses `fetch`,
  `localStorage`, or any browser API that reaches outside the page.
- Everything a pane shows must already be in a slice. If something is missing, add it
  to the slice in Rust (and to the frames), not to the pane.
- An active pane starts its loop in an effect that depends on
  `visible && (focused || mode === "full" && zoomed)` and stops it in the cleanup.
- Per-entry state (expanded, selected) lives in a `Map` keyed by the event's `seq`.
- Every key the pane handles is declared in its manifest so the board can detect
  clashes and show hints with the current key.
- A pane that throws is caught by `PaneFrame`'s error boundary: the frame shows
  "failed · reload" and the other panes keep running. The error goes to the browser's
  console (Decisions log, review B.1).
- A pane has a test that renders its tile (a list pane: its full view at tile size) and its full view from a fixture and checks
  the key facts (counts, first line, status glyph).
- User panes (phase 8) get the same `PaneProps` through a bridge into a sandboxed
  iframe, plus `query(sql, params)` for read-only SQL. Built-in panes never need
  `query`: their data is in the slices.

### 9.3 Layout format
The reference's format, unchanged, so the owner's saved layouts keep working:
```json
{"split": "right", "size": 0.6,
 "first": {"view": "commands"},
 "second": {"split": "down", "size": 0.5,
            "first": {"view": "diffs"},
            "second": {"view": "todos", "args": {}}}}
```
`split` is `right` (first on the left) or `down` (first on top); `size` is the first
child's share. Leaves name a pane with `view`. Unknown views render an empty frame
titled "unknown pane: X". Layouts are stored by the core (`layouts` table) and fetched
through frames; `last` is saved on every change. Presets ship: `one`, `two`, `four`,
`eight`, `twelve`, `default` (commands, diffs, todos, messages, tests, cost).

### 9.4 Theme
CSS custom properties on `:root`, overridden under `[data-theme="light"]` (Appendix C).
Follow the system setting unless the user chose one. Respect `prefers-reduced-motion`.
Bundle two fonts with licences that allow it: a monospace (JetBrains Mono) and a sans
(Inter). Three sizes: body 13 px, tile 16 px, strip 28 px; compact density scales body
to 12 px and paddings by 0.75.

---

## 10. The desktop app (Tauri)

What `app/src-tauri` does, and nothing more:
1. Start the server from `ccboard-serve` in a thread on `127.0.0.1:0`, with a random
   32-byte token. Keep the port and token.
2. Open the main window on `http://127.0.0.1:<port>/?token=<token>`. The page moves
   the token to `sessionStorage` and strips it from the URL.
3. Create the tray icon and menu (section 3.7). Update the icon when the server reports
   a state change (through `Shell::set_tray`).
4. Implement `Shell`: notifications with `tauri-plugin-notification`, open URL with
   `tauri-plugin-opener`, save file with `tauri-plugin-dialog`.
5. Remember window position and size (`tauri-plugin-window-state`), one instance only
   (`tauri-plugin-single-instance`), launch at login (`tauri-plugin-autostart`, off by
   default).
6. Web panes: a child webview positioned over the leaf (Tauri 2 multi-webview, feature
   `unstable`). If the spike in step 4.3 shows it is not usable, use a separate
   always-on-top window instead and write that in the Decisions log.
7. Updater (`tauri-plugin-updater`) against GitHub releases (step 4.4).

---

## 11. Files the app reads and writes

One table lists everything ccboard reads, writes, deletes, listens on and sends:
`crates/core/src/footprint.rs`. `docs/SECURITY.md`'s tables are generated from it (a test
fails when they are stale), and `ccboard audit` prints the same rows with the real paths
and the port in use (review SYS-24 = DOC-4, FOL-13 = DOC-5: three lists had drifted). A
step that reads or writes something new adds its row there, never only here.

`<app dir>` is `directories::ProjectDirs::from("", "", "ccboard").data_dir()`
(macOS: `~/Library/Application Support/ccboard`), `$CCBOARD_DIR` when set, or the
system's temp folder when there is no home folder (never Claude Code's; review FOL-10).
The core never reads `~/.claude/.credentials*`, any keychain, or any environment variable
ending in `_API_KEY`, and never runs `claude`. Git commands are read-only: `status`,
`log`, `diff`, `rev-parse`, `branch`, `show`, `ls-files`.

---

## 12. Settings and defaults

| setting | default | notes |
|---|---|---|
| `theme` | `system` | `dark`, `light` |
| `density` | `comfortable` | `compact` |
| `follow_again_seconds` | 20 | |
| `notify.approval`, `notify.question`, `notify.finished`, `notify.finding` | on, on, on, on | |
| `launch_at_login` | off | desktop only |
| `recording` | on | the archive and index |
| `archive_days`, `archive_max_mb` | 90, 2000 | retention |
| `keys` | section 3.4 | only changed keys are stored |
| `webhook_url` | empty | phase 6, state only |
| `tailscale` | off | phase 7 |
| `notify.idle_minutes` | 0 (off) | phase 9: "Claude is waiting for you" after N minutes with the window hidden |
| `notify.task` | on | phase 9: a background task finished or failed |
| `notify.quiet_from`, `notify.quiet_to` | empty (off) | phase 9: local `HH:MM`; notifications held between them, one summary after |
| `editor_url` | empty (off) | phase 9: `vscode://file/{path}:{line}` and the like; only the schemes listed in step 9.4 |
| `font_sans`, `font_mono` | empty (the bundled Inter, JetBrains Mono) | CSS font-family lists; a bare name is quoted and the bundled font follows it |
| `ui_scale` | 1 | the board's text size (Cmd+ and Cmd- in the app) |
| `games.<game>.best` | none | the game panes' best scores |
| `ack:<pane>:<session>` | none | the entries cleared in errors and tasks; not in the settings file; removed with the session by retention |
| `pane:<id>` | none | a user pane's own settings, 64 KB at most; not in the settings file |

---

## 13. Rules for working

1. **One step = one commit.** The subject starts with the step id:
   `1.3 Adapter: tool results paired to calls`. The body says what was done, what the
   tests cover, measured numbers if the step asked for them, and anything left out
   and why. Before committing, run from the repository root:
   ```
   make lint && make test
   ```
   Both must exit 0. When the adapter changed, also run
   `CCBOARD_REAL_LOGS=1 cargo test -p ccboard-core --test real_logs`.
2. **Tick the step's box** in `PLAN.md` in the same commit. Keep `TODO.md` current.
3. **Do not redesign.** Sections 3 to 12 and the appendices are final. If a step does
   not say how to do something, do the simplest thing that passes the step's "Done
   when" list, and add one line to the Decisions log (section 18): date, step, what
   you chose, why. If you think a decision is wrong, finish the step as written, then
   say so in the commit body and in `TODO.md`.
4. **Port, do not invent.** Where a behaviour was ported from the reference, the code
   and its tests are now the reference: keep them, extend them, do not reinvent them.
5. **Stop and ask the owner** when: a "Done when" item cannot be met after a real try;
   a real log differs from `docs/LOG_FORMAT.md`; a test fails sometimes (flaky); a spike
   fails; or you need something only the owner has (an account, a device, a name).
   Report the exact command and the exact error. Do not skip ahead.
6. **Never open real logs or the archive.** Do not read files under
   `~/.claude/projects`, `~/.claude/ccview`, or the app directory's `archive/`. They
   are large, they contain secrets, and nothing in this plan needs their content. Use
   `tests/fixtures/` for every example. When the owner reports a parsing problem, ask
   for the shape (keys and types), never the content. **Never copy real log content**
   into tests, fixtures, docs, this file or commits.
   Logs contain command output, so they contain secrets. Fixtures are made up,
   following the shapes in `docs/LOG_FORMAT.md`. When a real log shows a new shape,
   describe the shape in `docs/LOG_FORMAT.md` and write a made-up fixture for it.
7. **No fixed sleeps in tests.** Wait for a condition with a timeout. Rust: a helper
   `wait_until(|| cond, Duration::from_secs(5))`. TypeScript: `vi.waitFor`.
8. **Keep the read-only promise** (section 11). CI checks the dependency tree. You
   check the rest: nothing writes under `~/.claude` except `init` with permission;
   nothing runs `claude`; git is read-only.
9. **Measure when a step says so** with `make measure`, and write the numbers in
   `docs/MEASURE.md` with date and commit. A step over budget is not done.
10. **Spikes have a time limit and a question.** Answer the question in the Decisions
    log, delete the code unless told to keep it, stop at the limit.
11. **Write for strangers.** README, PANES.md and SECURITY.md are for people who never
    saw the reference. Do not mention `ccview` in them.
12. **Small, boring code.** No clever abstractions. Functions under 50 lines. Name
    things what they are. Comments say why, not what.
13. **Help is part of the step.** From step 9.1 on, a step that changes what the user
    sees or presses updates `docs/help/` in the same commit, and its "Done when" is not met
    until the help screen shows it. Keys in help are written `{key:<id>}`, never as the
    letter: the screen renders the user's current binding.

---

## 14. Phases and steps

Each step: **Do**, **Files**, **Look at** (reference), **Test**, **Done when**.
Sizes: S = under half a day, M = one or two days, L = three to five days.

### Phase 0 — scaffold

- [x] **0.1 Repository and workspace** (S)
  **Do:** create the repository (owner decides where). Cargo workspace with `crates/core`,
  `crates/serve`, `crates/cli`; `pnpm create tauri-app` in `app/` with React and
  TypeScript; `Makefile` with `dev`, `test`, `lint`, `fmt`, `build`, `measure`,
  `clean`; `deny.toml` banning `reqwest`, `hyper`, `ureq`, `tungstenite`, `axum` in
  `ccboard-core`; copy this file as `PLAN.md`; create `TODO.md`, `CHANGELOG.md`,
  `LICENSE` (MIT), a one-paragraph `README.md`.
  **Done when:** `make lint test` passes on the empty project; `pnpm -C app tauri dev`
  opens a window titled "ccboard".
- [x] **0.2 CI** (S)
  **Do:** `.github/workflows/ci.yml` on push and pull request: matrix `ubuntu-latest`,
  `macos-latest`, `windows-latest`; steps: Rust toolchain, Node 22 + pnpm 9 with cache,
  Linux Tauri system packages (`libwebkit2gtk-4.1-dev`, `libayatana-appindicator3-dev`,
  `librsvg2-dev`), `cargo deny check bans`, `make lint`, `make test`, and this check:
  `cargo tree -p ccboard-core -e normal | grep -E "reqwest|hyper|axum|ureq|tungstenite" && exit 1 || true`.
  `release.yml` on tags `v*` with `tauri-apps/tauri-action` building `.dmg`,
  `.AppImage`, `.deb`, `.msi`; signing steps run only when the secrets exist.
  **Done when:** a push is green on three OSes; a test tag produces four artefacts.
- [x] **0.3 Docs and fixtures** (S)
  **Do:** `docs/LOG_FORMAT.md` and `tests/fixtures/*.jsonl` were already copied by the
  lead when the repository was created; check they are there and do not change them.
  Write `docs/SECURITY.md` from section 11; `docs/MEASURE.md` from
  section 15 without numbers; `docs/PROTOCOL.md` from Appendix B; `docs/PANES.md` from
  section 9.2.
  **Done when:** the files exist and `make lint` runs a markdown link check that passes.

### Phase 1 — the core, usable from the terminal

- [x] **1.1 Event model** (S)
  **Do:** `crates/core/src/model.rs`: Appendix A as Rust enums and structs with serde.
  **Look at:** `ref:src/ccview/model.py`.
  **Test:** serde round trip for every variant; unknown fields ignored.
  **Done when:** tests pass; `cargo doc` shows every field documented in one line.
- [x] **1.2 Adapter, part 1: envelope, assistant lines, prompts** (M)
  **Do:** `adapter/claude/`: envelope fields; `assistant` lines, one block per line
  (`text`, non-empty `thinking`, `tool_use` with the one-line `summary`); `user` lines
  that are prompts, meta text, slash commands, compaction summaries; queued prompts
  from `attachment` lines; `system` subtypes `turn_duration` and `compact_boundary`;
  `cost-state`; title lines; turn numbering; `Skipped`.
  **Look at:** `docs/LOG_FORMAT.md` §2–4, §8; `ref:src/ccview/parser.py`;
  `ref:src/ccview/summary.py`; `ref:tests/test_parser.py`.
  **Test:** port the parser tests that cover these parts.
  **Done when:** ported tests pass; `Skipped` is zero on every fixture for these parts.
- [x] **1.3 Adapter, part 2: tool results** (M)
  **Do:** pair `tool_result` to its call by `tool_use_id`; `is_error` rules (absent =
  false; `returnCodeInterpretation` = benign); error kind by content prefix;
  `toolUseResult` as object, list or string; keep the `DATA_KEYS` subset in
  `ToolResult.data`; a second result for one call becomes `Notice{kind:"interrupted"}`
  when it is an interruption, else `Skipped("second-result")`; duration from
  timestamps; spilled outputs referenced by path, not read; AskUserQuestion answers.
  **Look at:** `docs/LOG_FORMAT.md` §5–6; `ref:src/ccview/parser.py`.
  **Test:** port the remaining parser tests.
  **Done when:** all ported parser tests pass.
- [x] **1.4 Adapter, part 3: to-dos, background tasks, context, usage** (M)
  **Do:** `TodoUpdate` from both mechanisms; `BackgroundStart`/`BackgroundEvent`;
  `ContextInfo`; `Usage`; `Compaction`.
  **Look at:** `docs/LOG_FORMAT.md` §7; `ref:tests/fixtures/tasks.jsonl`,
  `todowrite.jsonl`; `ref:src/ccview/parser.py`.
  **Test:** port the tests; add `tests/real_logs.rs` behind `CCBOARD_REAL_LOGS=1`.
  **Done when:** `CCBOARD_REAL_LOGS=1 cargo test -p ccboard-core --test real_logs`
  reports zero skipped on every local log, printing counts only.
- [x] **1.5 Follower** (M)
  **Do:** `follow/`: `locator.rs`, `tailer.rs` (notify + 1 s fallback; replaced and
  truncated file detection), `status.rs` (file plus inference rules of 7.2), `wake.rs`,
  `follower.rs` emitting batches with `replay`.
  **Look at:** `ref:src/ccview/locator.py`, `tailer.py`, `status.py`,
  `core/follower.py`; `ref:NOTES.md` "Decisions".
  **Test:** temp directory as `CLAUDE_CONFIG_DIR`; a growing log; a replaced file; a
  `/clear` (new file and pointer); a session without a hook; status inference cases.
  **Done when:** tests pass; replay of a 220 MB, 30k-line log (generate it from
  fixtures in the test) completes in under 2 s on the owner's Mac; a follower on a
  quiet log shows 0.0 % CPU over 60 s with `make measure`.
- [x] **1.6 Derived state** (L)
  **Do:** `state/`: every slice of section 7.3 with `apply` and `snapshot`.
  **Look at:** the "port from" column of 7.3. Read each reference pane file fully:
  what it shows is what the slice must hold.
  **Test:** one test file per slice, driven by fixtures; `insta` snapshots of
  `snapshot()`. Copy the counts the reference's tests assert for `mixed.jsonl`.
  **Done when:** every slice has tests; counts match the reference.
- [x] **1.7 Watchers** (M)
  **Do:** `watch/risk.rs`, `secrets.rs`, `claims.rs`; the follower runs them on every
  batch and appends `Finding` events.
  **Look at:** `ref:src/ccview/watch/*.py` and the three test files.
  **Test:** port every test case.
  **Done when:** ported tests pass, including quoted text not being a command.
- [x] **1.8 Store** (L)
  **Do:** `store/`: schema of 7.5 with migrations (a `schema_version` table), the
  recorder, the indexer, FTS, search, sessions, stats, history, approvals, notes,
  bookmarks, layouts, settings, retention, `reindex`.
  **Look at:** the files listed in 7.5.
  **Test:** temp directory; search finds a prompt, a command, a path; stats on a
  fixture; retention removes only what it should; `reindex` rebuilds the same rows.
  **Done when:** tests pass; search over 100 archived fixture sessions answers in
  under 100 ms.
- [x] **1.9 Exporters** (M)
  **Do:** `export/`: markdown, html, json, review, redact.
  **Look at:** `ref:src/ccview/export/*.py` and their tests.
  **Test:** port; expected outputs for fixtures under `tests/expected/`.
  **Done when:** outputs match the reference's for the same fixtures (whitespace
  differences allowed; document them).
- [x] **1.10 CLI** (M)
  **Do:** `crates/cli`: `status [--short]` (exit codes as the reference), `sessions`,
  `grep`, `stats`, `history`, `approvals`, `export`, `clean`, `reindex`, `ps`,
  `hook [--carry-over]`, `init`, `audit`, `import-ccview` (copies the reference's
  `~/.claude/ccview/archive`, layouts, notes, bookmarks, `keys.json`; asks first).
  **Look at:** `ref:src/ccview/cli.py`, `statuscmd.py`, `ps.py`, `clean.py`,
  `hook.py`.
  **Test:** `assert_cmd` for every command on fixtures; the hook runs in under 50 ms
  and prints nothing.
  **Done when:** `ccboard status --short` prints the real state on the owner's
  machine; `ccboard grep <word>` finds it in the owner's imported archive.
- [x] **1.11 Read-only SQL and the schema document** (M)
  **Do:** `ccboard query "<sql>" [--limit N] [--json] [--params a,b]`: opens the
  database **read-only** (`?mode=ro`), refuses any statement that is not read-only
  (rusqlite `Statement::readonly()`), wraps the query as `SELECT * FROM (<sql>) LIMIT
  N` with N = 50 by default and 1000 at most, stops a query after 5 s (SQLite progress
  handler), prints a table or JSON. The same function is exposed in core as
  `store::query_readonly(sql, params, limit)` for phase 8. Generate `docs/SCHEMA.md`
  from the schema (table, column, type, one-line meaning taken from a `COMMENT`
  map in `db.rs`) with a test that fails when the document is stale.
  **Test:** a `SELECT` works and is limited; an `UPDATE` is refused; a `SELECT` with a
  recursive CTE that never ends is stopped at 5 s; the schema document matches.
  **Done when:** this works on the owner's imported archive:
  ```
  ccboard query "SELECT turn, LENGTH(text) - LENGTH(REPLACE(text,'a','')) AS a_count FROM answers WHERE session_id = ? ORDER BY turn" --params <id>
  ```

### Phase 2 — protocol and server

- [x] **2.1 Frames** (S)
  **Do:** `protocol/frames.rs`: Appendix B as serde types.
  **Test:** round trip; unknown types and fields ignored.
  **Done when:** tests pass; `docs/PROTOCOL.md` matches the code.
- [x] **2.2 Hub** (M)
  **Do:** `protocol/hub.rs`: one follower per followed session, reference-counted by
  subscriptions, closed 30 s after the last leaves; snapshot in chunks under 1 MB; one
  bounded queue per client (a client 1,000 frames behind is disconnected, the hub never
  blocks); deltas; `select` broadcast; `history` on demand with cached turn offsets;
  `status` on change and every 5 s; `system` samples once per second only while a
  client asked.
  **Look at:** `ref:src/ccview/monitor/hub.py`.
  **Test:** two fake clients; the slow one is dropped, the fast one gets every frame; a
  session switch sends `session{switched:true}`; a subscription to a project with no
  session gets `none`, then `session` when one appears.
  **Done when:** tests pass.
- [x] **2.3 Server** (M)
  **Do:** `crates/serve`: axum; `GET /` serves the built board (embedded) with
  `Cache-Control: no-store`; `GET /api/health` without token; `/ws` requires the token
  in `hello`; `Origin` must match the `Host` when present; `--tailscale` runs
  `tailscale serve` in the foreground, reads `Tailscale-User-Login`, supports
  `--allow LOGIN`, and refuses a proxied request (`X-Forwarded-For` present) that has
  no login header. The CLI gets `ccboard serve [--port N] [--tailscale] [--allow LOGIN]`.
  **Look at:** `ref:src/ccview/monitor/server.py`, `ref:src/ccview/tailscale.py` and
  their tests; `ref:PLAN.md` §8.2 "Access, as built".
  **Test:** port the security tests (bad token 4403, bad origin refused, proxied without
  login refused); health works without token.
  **Done when:** `ccboard serve` prints `http://127.0.0.1:<port>/?token=...` and a
  browser shows a placeholder page from the embedded assets; `ccboard audit` lists the port.

### Phase 3 — the board

- [x] **3.1 Transport and store** (M)
  **Do:** `transport/ws.ts` (token from URL to `sessionStorage`, hello, subscribe,
  reconnect with backoff, "last update N s ago"); Zustand store with every slice and
  `store/apply.ts`; a `FakeTransport` that replays a frames fixture for tests
  (generate `tests/fixtures/frames/mixed.json` from `mixed.jsonl` with a small Rust
  test helper in `crates/cli`, `ccboard dump-frames <log>`).
  **Test:** apply every frame type; reconnect after a closed socket.
  **Done when:** a page shows the raw status and event count from a live session.
- [x] **3.2 Layout and shell** (L)
  **Do:** layout tree (9.3), `Split`, `Leaf`, dividers, presets, `last` saving; `Strip`;
  `PaneFrame` with edge colour rules, title, counters, unread dot, tile/full switch by
  threshold, error boundary; zoom and back; focus model (one focused pane, visible
  ring, `Alt+arrows`); the key registry with clash rules (3.4) and the hints helper;
  theme tokens (Appendix C) and system theme detection; density.
  **Look at:** `ref:src/ccview/ui/workspace.py`, `ref:src/ccview/layout.py` (format),
  `ref:src/ccview/keys.py`, `ref:tests/test_keys.py`.
  **Test:** layout load/save round trip including the owner's example above;
  threshold switch; zoom and back restores the tree; selection broadcast to panes;
  every clash-rule case; the error boundary isolates a throwing pane.
  **Done when:** with `FakeTransport`, the shell shows the strip and empty frames in
  the `default` layout; Chrome's task manager shows 0 % CPU once the fixture stops.
- [x] **3.3 Pane framework and the first pane** (M)
  **Do:** `definePane`, `PaneProps`, visibility propagation (leaf hidden, zoomed away,
  `document.visibilityState`), following and paused state, the "new" divider, the
  "paused" marker, filter box, expand, copy, history request, `VirtualList`. Build
  **commands** as the first pane, tile and full (Appendix D).
  **Look at:** `ref:src/ccview/ui/pane.py`, `ref:src/ccview/ui/commands.py`,
  `ref:docs/PANES.md`.
  **Test:** following pauses on scroll and resumes on `End`; the divider appears and
  goes; filter hides non-matching entries; an active test pane's loop stops when
  `visible` turns false; commands tile and full from the fixture.
  **Done when:** tests pass; `docs/PANES.md` has a twenty-line example pane.
- [x] **3.4 Panes, set one** (L)
  **Do:** in this order: **questions**, **messages**, **diffs**, **turns**, **todos**,
  **recap**, **errors**. Each: `manifest.ts`, `Tile.tsx`, `Full.tsx`, a test.
  **Look at:** Appendix D for the tile; the reference pane file for the full view.
  **Done when:** each pane's test renders tile and full from a fixture and checks the
  key facts; `make lint test` green after each pane (one commit per pane is allowed
  inside this step; name them `3.4 Pane: diffs`).
- [x] **3.5 Panes, set two** (L)
  **Do:** **files**, **cost** (instruments on canvas: context gauge with forecast,
  tokens per turn sparkline), **tests** (trend sparkline), **tasks**, **web**, **git**,
  **timeline**, **context**, **system**, **notes** (editor, autosave through
  `notes_set`, timestamped entries, bookmarks listed), **history**.
  **Done when:** as 3.4.
- [x] **3.6 Settings, sessions, export screens** (M)
  **Do:** section 3.6 screens; the keys editor inside settings.
  **Look at:** `ref:src/ccview/ui/keysmenu.py`, `ref:src/ccview/sessions.py`.
  **Test:** changing a key updates a hint; a refused clash shows its reason; the
  sessions table filters; export produces a download in the browser.
  **Done when:** tests pass; an archived fixture session replays at 10× on the board.
- [ ] **3.7 Parity check and first measurement** (S)
  **Do:** go through `ref:README.md` "Single views" and "Keys" tables; every row has a
  pane or a key, or a Decisions-log line saying why not. Run the `twelve` layout in
  Chrome on a live session for 10 minutes with `make measure`.
  **Done when:** `docs/MEASURE.md` has the numbers and they meet section 15, or the
  step stays open.

### Phase 4 — the desktop app

- [x] **4.1 Window, server, tray** (M)
  **Do:** section 10 items 1, 2, 3, 5.
  **Test:** a Rust unit test for the token and URL building; manual checks listed in
  the commit body.
  **Done when:** the app opens the board from its own server; closing the window keeps
  the tray; the tray icon changes within 1 s of Claude's state changing.
- [x] **4.2 Shell: notifications, open URL, save** (S)
  **Do:** `TauriShell`; the four notifications with their settings; clicking one brings
  the board to the front on that session (additions.md 2.2).
  **Test:** the payload builder never includes session content (unit test); manual run.
  **Done when:** all four notifications work on the owner's Mac.
- [ ] **4.3 Web panes** (M; **spike first**, 2 hours: "Can a child webview be placed
  over a leaf's rectangle and follow resizes on macOS with Tauri 2's `unstable`
  feature?")
  **Do:** on yes, the web pane is a child webview shown and hidden with its leaf. On
  no, an always-on-top window the pane opens and closes; Decisions-log line. URL
  field, back, reload, open in system browser.
  **Done when:** a YouTube page plays (an embed address opens as its watch page, review B.15d); hiding the pane frees its memory (check in
  Activity Monitor and note the numbers).
- [ ] **4.4 Release build and updater** (M)
  **Do:** `release.yml` builds the `.dmg` on a tag. The owner provides release
  secrets later; until then the build is unsigned and the README says how to open it
  the first time. Updater configured against GitHub releases.
  **Done when:** a tag builds a `.dmg` that opens on the owner's Mac.
- [ ] **4.5 All-day measurement** (S)
  **Do:** eight hours open on the owner's side monitor on a working day, `make measure`
  sampling every 30 s.
  **Done when:** numbers in `docs/MEASURE.md` meet section 15 and memory grew less
  than 20 % over the day. If it grew more, find the leak before ticking.

### Phase 5 — active panes

- [ ] **5.1 Games** (M)
  **Do:** `panes/games/runner` (port of `ref:src/ccview/ui/play.py`: space jumps,
  obstacles, score, pause with the state message when Claude stops working, any key
  resumes, high score through `settings`), then `panes/games/snake`. Canvas,
  `requestAnimationFrame`, keyboard and touch.
  **Test:** the loop stops when `visible` is false (reuse 3.3's test); high score
  persists.
  **Done when:** 60 fps on the owner's Mac; keys never leave the pane.
- [x] **5.2 Plot pane** (S)
  **Do:** `panes/plot`: pick a series (tokens per turn, cost per turn, duration per
  turn, context size) from the `turns` and `cost` slices; uPlot; live.
  **Done when:** picking a series renders and updates on a new turn.

### Phase 6 — alerts

- [x] **6.1 User rules** (M)
  **Do:** `<app dir>/rules.toml`: extra risk rules (`name`, `level`, `pattern` regex
  on the raw command, or `command` + `flags`), read by the risk watcher at start and on
  change. Invalid files produce one errors-pane entry and a CLI warning, never a crash.
  **Test:** a user rule flags a command the built-in rules do not; a malformed file
  produces one error entry.
- [x] **6.2 Webhook** (S)
  **Do:** in `ccboard-serve` (not core): when `webhook_url` is set, POST
  `{"event":"approval|question|finished|finding","session":"<id>","turn":N,"state":"...","kind":"..."}`
  for the same four events as notifications. State only, never content.
  **Test:** a fake endpoint receives the JSON; a payload test proves no content field.

### Phase 7 — other devices and other systems

- [ ] **7.1 Browser on another device** (M)
  **Do:** `ccboard serve --tailscale` (2.3) end to end; a web app manifest and icons so
  the page can be added to a phone or tablet home screen; touch: tap selects, tap on a
  tile zooms, swipe from the left edge goes back, long-press copies. Note in README:
  some browsers deliver notifications only to an installed page over HTTPS.
  **Done when:** the board works on a phone and a tablet over the owner's tailnet, and
  the login gate refuses another login with 403.
- [ ] **7.2 Linux** (M)
  **Do:** AppImage and `.deb` from CI; tray via libayatana; fix WebKitGTK quirks
  (fonts, scrollbars); document that video in web panes depends on the system's
  codecs.
  **Done when:** the board works on a live session in an Ubuntu VM; screenshot in `docs/`.
- [ ] **7.3 Windows** (M)
  **Do:** `.msi` from CI; WebView2 bootstrapper; paths under `%APPDATA%`;
  `CLAUDE_CONFIG_DIR` honoured; `sysinfo` for `ps`.
  **Done when:** core tests pass on Windows in CI; a manual run on a Windows machine or
  VM is noted in the commit.

### Phase 8 — user panes and the SDK

Users add their own panes without touching the app. A user pane is a folder; the app
loads it in a sandbox; the pane talks to the board through a small, documented API.
Example to build along the way: a pane that counts the letter `a` in Claude's answers.

- [x] **8.1 Pane package and sandbox** (L)
  **Do:** a user pane is a folder with `manifest.json` (same fields as `PaneManifest`
  in 9.2, plus `"entry": "index.html"`, `"version"`, `"permissions": {"query": bool,
  "network": [allowed origins]}`) and static files. `ccboard panes install <folder>`
  copies it to `<app dir>/panes/<id>/`; `ccboard panes list` and `remove <id>`. The
  server serves installed panes under `/panes/<id>/` with a strict
  `Content-Security-Policy` (no network unless the manifest lists origins and the user
  accepted them at install). The board renders a user pane in an `<iframe sandbox=
  "allow-scripts">` (no `allow-same-origin`), one for the tile and one for the full
  view, or one iframe told its `mode`. A bridge over `postMessage` delivers
  `PaneProps` (as data; functions become messages) and these calls from the pane:
  `select(sel)`, `copy(text)`, `requestHistory(turn)`, `query(sql, params)` (only when
  `permissions.query` is true; goes to `store::query_readonly` with the 1.11 limits),
  `settings.get(key)` / `settings.set(key, value)` (scoped to the pane's id, 64 KB
  total). Slices arrive as snapshots then deltas, the same as built-in panes. A user
  pane that throws or stops answering pings shows "failed · reload" in its frame.
  **Test:** a test pane receives its slices; a `fetch` to a non-allowed origin is
  blocked by CSP; `query` is refused without the permission; settings are scoped.
  **Done when:** an installed test pane shows live data in tile and full mode.
- [ ] **8.2 The SDK and the dev loop** (M)
  **Do:** `sdk/pane-sdk/`: an npm package `@ccboard/pane-sdk` with the TypeScript types
  of 9.2 and Appendix A, a `connect()` that performs the bridge handshake and returns
  typed `props` as a subscribable object, `onSlice(name, cb)`, `onEvents(cb)`,
  `query()`, `settings`, and a `render(tile, full)` helper for plain DOM or React. A
  `ccboard pane dev <folder>` command serves the folder with hot reload and opens the
  board with that pane in a `one` layout. `docs/USER_PANES.md`: a tutorial that builds
  the letter counter in under one hundred lines, plus the API reference.
  **Test:** the SDK's own tests against a fake bridge; the tutorial's code compiles and
  runs in the test.
  **Done when:** the owner builds a pane from the tutorial without reading the app's
  code.
- [x] **8.3 Example panes** (S)
  **Do:** `examples/panes/letter-count` (tile: the total; full: a per-turn bar chart;
  uses `onEvents` for `AssistantText` and, as a second variant, `query` with the SQL of
  1.11), `examples/panes/clock` (an active pane: shows the lifecycle), and the plot pane
  of 5.2 rebuilt as a user pane to prove the API is complete.
  **Done when:** all three install with `ccboard panes install` and work.

### Phase 9 — the owner's features (added 2026-11-30)

After using the built app the owner asked for these. They come after the review's section
B (`review.md`), in this order. Each step is one commit, or one commit per lettered part
named `9.2b Attention: background task finished`. Rule 13 applies to every part: the help
screen shows it before the box is ticked. Nothing here sends anything to Claude Code or
reads anything new (section 11 stays as it is, except where a step says so).

- [x] **9.1 Menu bar and help screen** (M)
  **Do (menu):** `app/src-tauri/src/menu.rs`: a `tauri::menu::Menu` set on the app with
  the submenus of section 3.6 ("The menu bar"). Edit and Window are `PredefinedMenuItem`s.
  Each other item has an id and acts the way the tray's Sessions item does: no Tauri IPC
  (section 4.1); the handler calls `tray::show(app, Some(action))`, which sets the window's
  `location.hash`. The board's hash handler (`Shell.tsx` `onHash`) grows from three screen
  names to one action grammar: `#screen/<help|settings|sessions|export>`, `#key/<id>` (the
  board key by its id: `zoom`, `pane_menu`, `follow`, `export`…), `#layout/<preset>`,
  `#theme/<system|dark|light>`, `#density/<comfortable|compact>`; unknown values are ignored;
  the hash is cleared after. `#sessions` keeps working (the tray sends it). Layouts in the
  menu are the presets; the saved layouts stay in the pane menu (the menu is built once at
  start and the names live in the database). "Open data folder" and "Open debug log" use
  `tauri-plugin-opener`'s `open_path` on `<app dir>` and `<app dir>/debug.log` (when the
  file is missing: a notification "no debug log yet · start ccboard with CCBOARD_DEBUG=1").
  "About" is the predefined About item with the version. On Windows and Linux Tauri draws
  the same menu inside the window; nothing is macOS-only.
  **Do (help):** a `help` screen (`ui.screen` gains `"help"`; key `help`, default `?`,
  board scope; the Help menu; Escape closes). Content: Markdown files in `docs/help/`,
  bundled at build time with Vite (`import.meta.glob("../../docs/help/*.md", { query:
  "?raw", eager: true })`), ordered by their numeric prefix, rendered with the
  `react-markdown` the messages pane uses (no raw HTML), links inside help scroll to the
  section, external links go through `lib/links.ts`. Left: a table of contents (the `#`
  and `##` headings); top: a filter box that hides sections without the text. `{key:<id>}`
  in the text becomes `<kbd>` with `hint(id, keys)`; `{keys-table}` becomes the table of
  every key from `DEFAULT_KEYS` with its current binding and scope (so the keys page is
  never written by hand). Write these pages, for strangers (rule 11), from sections 3, 9
  and Appendix D of this plan and from the existing docs: `10-start.md` (first run, the
  strip, panes, tile and full view, zoom, selection, following, the pane menu, layouts),
  `20-panes.md` (one `##` per pane, in the registry's order: what it shows, its keys),
  `30-keys.md` (`{keys-table}` and how to change a key), `40-screens.md` (settings,
  sessions and replay, export, search), `50-notifications.md` (the four kinds, the
  settings, the webhook, "never the content"), `60-user-panes.md` (the tutorial's short
  form and a pointer to `docs/USER_PANES.md`'s API reference), `70-command-line.md` (every
  `ccboard` command in one line each), `80-privacy.md` (`docs/SECURITY.md`'s "what it
  reads, writes, never does", shortened), `90-troubleshooting.md` (no session found, the
  drift entry, the debug log, "refused: open the address the server printed", the port in
  `ccboard audit`). `docs/PANES.md` keeps the developer's view; help is the user's.
  **Files:** `app/src-tauri/src/menu.rs`, `tray.rs` (`show` with an action), `lib.rs`;
  `app/src/shell/Help.tsx`, `Help.test.tsx`, `Screens.tsx` (the screen), `Shell.tsx` (the
  hash grammar), `lib/keys.ts` (the `help` key); `docs/help/*.md`; `scripts/check-links.mjs`
  already walks `docs/`.
  **Look at:** `ref:README.md` for the tone of the "Keys" and "Single views" tables (do
  not copy its names; rule 11).
  **Test:** `Help.test.tsx`: the screen opens on `?` and from `#screen/help`; every pane id
  in the registry is a `##` heading in `20-panes.md`; every key id in `DEFAULT_KEYS`
  appears in the rendered keys table; a `{key:zoom}` renders the current binding and
  changes when the key is changed; the filter hides a section. A Rust unit test in
  `menu.rs` lists every menu item id and asserts each maps to a hash the board grammar
  accepts (a shared list of actions, checked by both sides: put the grammar's names in one
  Rust test and one TypeScript test over the same literal list). `make lint` runs the link
  checker over `docs/help/`.
  **Done when:** every menu item does something visible on the owner's Mac; `?` and Help →
  ccboard Help open the screen; every pane and every key is documented; "Open debug log"
  opens the file written by review.md B.1.

- [x] **9.2 Attention** (M; one commit per part)
  **9.2a Idle reminder.** Setting `notify.idle_minutes` (0 = off). In
  `protocol/notify.rs`, `Notifier::idle(state, since, now, minutes)`: when the state has
  been `your_turn`, `needs_approval` or `needs_input` for at least `minutes` and nothing
  was sent for this `since` yet, one notice `Kind::Idle` ("Claude is waiting for you",
  body "<state word> for N min"), once per `since`. The hub calls it from `send_status`'s
  5 s heartbeat. The app's Shell already skips notices while the window is in front, so a
  user looking at the board never sees it. Webhook `event: "idle"`. Test in `notify.rs`:
  nothing before the limit, once after, not again for the same `since`, again for a new
  one; `working` never.
  **9.2b Background task finished.** `Kind::Task`, setting `notify.task` (on): on a
  `BackgroundEvent` whose status is finished or failed, once per task id; title "Background
  task finished" or "Background task failed", body "tasks pane". Webhook `event: "task"`.
  Test: `tasks.jsonl` through the notifier gives one notice per finished task and none for
  progress events; the body has no command text.
  **9.2c Tray quick glance.** The `Shell` trait's `set_tray_state(state)` becomes
  `set_tray(&TrayInfo)` with `state`, `since`, `project` (the folder's name), `turn`,
  `waiting: Option<Waiting>` where `Waiting` is `Approval` or `Question { options: usize }`.
  No command, no question text (same rule as notifications). The tray menu gets two
  disabled lines at the top, kept as `MenuItem`s and changed with `set_text`: "WORKING ·
  1m20s · claude_visual · turn 14" and "Question open · 3 options" or "Approval needed"
  (empty line when nothing waits); the tooltip says the same. The hub calls it on every
  status frame (so the elapsed time moves every 5 s at most; that is enough for a glance).
  `NoopShell` and the test shells follow. Test: the hub test shell records the `TrayInfo`s;
  a question in `questions.jsonl` gives `Waiting::Question { options: 3 }`; the strings
  built by `tray.rs` from a `TrayInfo` are unit-tested and contain no field other than
  those listed.
  **9.2d Do-not-disturb.** Settings `notify.quiet_from` and `notify.quiet_to` (local
  `HH:MM`, empty = off; a window may cross midnight). The hub holds notices whose kind is
  not `Finding` during the window (findings are about safety and always go through) in a
  per-session list, and at the window's end sends one notice "While you were away: 2 turns
  finished, 1 question" (counts per kind, no content). Local time comes from `chrono`
  (section 4; Decisions log, 2026-11-30). A `--now` seam: the quiet check takes the local time as a
  parameter so tests pass an explicit one. Test: a notice at 23:30 with quiet 23:00–07:00
  is held, a finding is not, the summary at 07:00 counts them; a window inside one day;
  no window when the settings are empty.
  **9.2e Loop detector.** A new watcher `watch/loops.rs` (pure, like the others) and a
  new `FindingKind::Loop` (Appendix A; level `Caution`; errors-slice kind `loop`; the
  errors and commands panes colour it with `--find-caution`). Rules, per turn: the same
  Bash command (whitespace squeezed) failed three times in a row → "the same command
  failed 3 times"; the same file edited five times with no command run between the edits →
  "<file name> edited 5 times without running anything"; the same test command run four
  times in one turn without one passing run → "the tests ran 4 times and never passed". One
  finding per rule per turn (not per repetition). It never notifies (like claims). Fixture
  `tests/fixtures/loops.jsonl` (made up, following `docs/LOG_FORMAT.md`) with one case of
  each and one near miss (two failures, then success). Tests port the shape of
  `ref:tests/test_claims.py`. **Files:** `crates/core/src/watch/loops.rs`, `watch/mod.rs`,
  `model.rs`, `state/errors.rs`, the board's colour map for findings.
  **Done when (9.2):** the owner sees the idle reminder once with the window hidden, the
  tray's first line while Claude works, and a loop finding on a session where Claude
  retried a failing command; help's `50-notifications.md` and `20-panes.md` (errors) say so.

- [x] **9.3 Looking back** (L; one commit per part)
  **9.3a Search screen.** Key `search` (`S`), the File menu, screen `"search"`. The
  `search` frame gains `kind?: string` (`prompts`, `commands`, `files`, `answers`,
  `notes`; absent = all) and accepts an empty `query` with a kind, which lists the newest
  entries of that kind (`store::search::search` gains the same; FTS is not used for an empty
  query, a plain `ORDER BY time DESC LIMIT n` is). The screen: a text box (focused on
  open), a kind selector, the results table (date, project folder name, short session id,
  turn, kind, the line) with the query's words highlighted, 50 at a time and "more". Enter
  or a click on a hit: `replay {session, speed: 0}` then, when the `session` frame of that
  replay has arrived (watch `s.replaying` and `s.session.id`), `select {turn}` so every
  pane lands on the turn (additions.md 1.3); the replay bar's "back to live" returns. `y`
  on a hit copies its line. **The prompt library** is this screen with kind `prompts` and
  no query; the Help page says so. Test: `Screens.test.tsx`: a `search` reply renders rows;
  Enter on a row sends `replay` then `select` with that turn once the session frame
  arrives; the empty-query listing sends `kind` without `query`. Core: an empty query with
  a kind returns the newest rows.
  **9.3b Approvals pane.** A list pane `approvals` (no tile): the commands approved by
  hand in the last 30 days, most often first, with the allow rule to paste for each
  (`store::settings::suggest`, which `ccboard approvals` already uses); `y` copies the
  rule, `Y` copies the whole `"permissions": {"allow": [...]}` block. New frames `approvals
  {sub, days?}` → `approvals {sub, rows: [{rule, example, count, last}]}` (Appendix B,
  PROTOCOL.md); asked when the pane mounts, when the session changes and when the
  `questions` slice changes (a prompt was answered), at most once every 5 s. The pane says
  "Only sessions ccboard was watching are counted" at the bottom. Test: the pane renders
  rows from a frame and `y` copies the rule; a hub test answers the frame from the fixture
  archive.
  **9.3c The day view.** New frame `days {since?: number}` (days back, default 366) →
  `days {rows: [{day: "YYYY-MM-DD", sessions, turns, cost_usd, working_s, waiting_s,
  tests_passed, tests_failed}]}`, grouped by the **local** day: `store::search::days(conn,
  since, now, offset)` where `offset` is a `chrono::FixedOffset` the hub takes from
  `chrono::Local` (section 4; tests pass UTC or a fixed offset; nothing in a test reads the
  machine's zone). `working_s` and `waiting_s` come from the turn timings already indexed (the stats
  query has them). The sessions screen gets the heatmap above its table: 53 columns of 7
  squares (Monday at the top, the current week last), drawn as plain `div`s, no library;
  colour: five steps of `--accent` by opacity on `--panel-2`, the same in both themes;
  empty days `--panel-2`; a series picker (working time, cost, turns, test pass rate);
  hover: a title "Tue 12 Nov · 3 sessions · 2h10m working · $4.21"; a click filters the
  table below to that day (the `sessions` frame gains `day?: "YYYY-MM-DD"`, local day with
  the same offset) and the square gets a ring; a second click clears. Test: a `days` frame
  with three rows renders 7 × 53 squares, the right three coloured, the hover text; a click
  sends `sessions` with the day. Core: `days()` with a fixture archive and two offsets
  gives different days for a session at 23:30 UTC.
  **9.3d Export one turn.** The `export` frame and `GET /api/export` gain `turn?: number`;
  `export::Options` gains `turn: Option<u32>`; every format keeps only that turn (the
  prompt, the commands, the diffs, the answer; the review format keeps the files that turn
  changed); the file name is `<short id>-turn-<n>.<ext>`. The export screen shows "only turn
  N" (a checkbox, on by default when a turn is selected). Tests: `tests/export.rs` on
  `mixed.jsonl` with `turn: 2` has turn 2's prompt and none of turn 1's; `Screens.test.tsx`
  sends `turn` when ticked.
  **Done when (9.3):** on the owner's archive, a search hit opens the replay on its turn;
  the approvals pane lists a rule the owner recognises; the heatmap shows the owner's
  days in local time (a late-evening session lands on the right day); a one-turn export
  opens in a Markdown viewer. Help pages 40 (search, day view, export) and 20 (approvals).

- [x] **9.4 Seeing the work** (M; one commit per part)
  **9.4a Agents pane.** A list pane `agents` (no tile) over the `calls` slice: every
  `Agent` and `Task` call (the subagent's description is the call's summary already), with
  its state (running, done, failed), duration, and under it, collapsed, the first and last
  lines of its result; a click selects `{turn, seq, call}`. `docs/LOG_FORMAT.md` says
  subagent lines (`isSidechain: true`, `agent_id`) have not been seen in real logs, so the
  pane shows what the parent log has and nothing per-agent (no cost, no calls); when
  sidechain events do arrive (`sidechain: true`), the pane groups them under the agent
  call by `agent_id` and says how many. Counters: running · done. Test: a made-up fixture
  `agents.jsonl` with two Agent calls, one unfinished; the pane shows both and the
  counters.
  **9.4b Open in editor.** Setting `editor_url` (empty = off) with a picker in the
  settings screen: VS Code `vscode://file/{path}:{line}`, Cursor `cursor://file/{path}:
  {line}`, Zed `zed://file/{path}:{line}`, JetBrains `jetbrains://idea/navigate/
  reference?project={project}&path={path}:{line}`, or a custom template. Key
  `open_editor` (`Ctrl+o`, entries scope) in the files pane (the file; line 1), the diffs
  pane (the change's file at its first changed line) and the commands pane when the
  selected entry is a file edit. The URL goes through `openUrl` (`lib/links.ts`): in the
  desktop app the `shell open_url` action must accept these schemes, so `requests.rs`
  allows `http`, `https`, `vscode`, `vscode-insiders`, `cursor`, `zed` and `jetbrains`
  (an allow-list; nothing else, ever; a test tries `file:` and `javascript:`). In a browser
  tab `window.open(url)` and the browser asks once. Help says what each editor needs
  installed (the VS Code `code` command handler is there by default; JetBrains needs
  Toolbox). Test: the URL builder with each template and a path with spaces (percent-
  encoded); the hub refuses other schemes.
  **9.4c Side-by-side diffs.** Key `diff_side` (`v`, pane scope, `panes: ["diffs"]`;
  allowed next to the files pane's `v` because pane keys clash per pane, Decisions log
  3.2). A pure `sideBySide(hunks)` in `panes/diffs/side.ts` turns a unified hunk into rows
  `{left?: {no, text}, right?: {no, text}, kind}` pairing deletions with insertions in
  order; the view draws two columns with line numbers, colours from Appendix C; the
  choice is kept in the leaf's `args` (saved with the layout) and shown in the title row's
  counters ("side by side"). Test: `side.test.ts` on three hunks (pure insert, pure delete,
  a change block with unequal sides); the pane test toggles with the key.
  **9.4d Copy board as text.** Key `copy_board` (`Ctrl+y`, board scope) and View menu item.
  `lib/summary.ts` builds, from the slices only: the state line (state, elapsed, project,
  turn), the open question's title and option count or the approval prompt's tool name,
  the last five commands with status and duration, the files changed (count, then up to
  ten paths), tests (last run's counts), cost (total and context share), findings (count by
  kind). Plain text, 40 lines at most, for pasting in a chat. The notice says "copied board
  (N lines)". Test: from the `mixed.json` frames fixture, the text has the expected lines
  and none from an empty slice.
  **Done when (9.4):** the agents pane shows an Agent call from the owner's session;
  `Ctrl+o` opens VS Code at the line on the owner's Mac; side-by-side renders a real diff;
  the copied text pastes well into a chat. Help pages 20 (agents, diffs) and 10 (copy).

- [x] **9.5 Health** (S; one commit per part)
  **9.5a Drift report.** `adapter::Skipped` keeps, per kind, up to three example
  **shapes**: the line's keys and JSON types, never values (`{"type": string, "message":
  object{"role": string, "content": array[object{"type": string}]}}`, two levels deep,
  arrays by their first element), built by `Skipped::note(kind, &Value)`. The `skipped`
  frame gains `shapes: {kind: [shape]}`; the errors pane's drift entry expands to show
  them with a "copy for docs/LOG_FORMAT.md" button that produces the Markdown block the
  risk table in section 16 asks for; the real-logs test prints the shapes too (keys and
  types only; the test asserts no value longer than a type name appears). Tests:
  `drift.jsonl` gives shapes without any of its values; the frame round-trips.
  **9.5b Settings and layouts as a file.** `ccboard config export <file>` writes `{"ccboard":
  1, "settings": {...}, "layouts": {name: tree}}` (every setting except `pane:*` and the
  games' best scores, every saved layout, with `last`); `ccboard config import <file>`
  merges (settings replaced key by key, layouts by name) after showing what will change
  and asking (`--yes` skips). The settings screen gets "Export…" (through the save path the
  export screen uses: a download in a tab, the dialog in the app; the board builds the JSON
  from `settings` and `layout_get` for each name) and "Import…" (an `<input type="file">`;
  the chosen file is read in the page and sent as `settings_put` and `layout_put` frames;
  a notice says what changed). Only the user's picked file is read, so section 11 does not
  change. Tests: `cli.rs` round-trips export → import into a fresh app dir; `Screens.test.tsx`
  imports a file and sends the frames.
  **Done when (9.5):** on a log with an unknown line the drift entry shows a shape the
  owner can paste into `docs/LOG_FORMAT.md`; a config export from the Mac imports on a
  fresh `CCBOARD_DIR`. Help pages 90 (drift) and 40 (settings).

- [x] **9.6 The hook from the app** (M; one commit per lettered part; added 2026-12-01)
  Someone who downloads the `.app` has no `ccboard` command and so no hook. The app works
  without one (it finds the newest log by itself and reads Claude Code's live status), so
  this is **useful, never necessary**: the app offers the hook in one menu item and never
  nags. What the hook adds: a new session shows at once instead of within a second, and
  the previous session's open to-dos are carried into a new one (`/clear` starts a new
  log, verified in `docs/LOG_FORMAT.md` 8; a SessionStart hook's output is the only way
  Claude Code takes text into a fresh session, and the only thing ccboard ever hands to
  Claude). Hooks are a documented Claude Code feature made for this; the registration is
  written to the user's own `~/.claude/settings.json`, shown first and asked, exactly as
  `ccboard init` does today. Nothing here reads anything new (section 11 unchanged: the
  app already reads that file through `init`'s logic; now it reads it to know whether the
  hook is installed).
  **9.6a The hook logic moves to the core.** `crates/cli/src/hook.rs` `settings_snippet`
  and `crates/cli/src/init.rs` `merge` become `ccboard_core::hook_setup` (a new module,
  pure functions on `serde_json::Value`, no file I/O): `snippet(command, carry_over)`,
  `merge(settings, &snippet) -> (Value, changed)`, `registered(settings) -> Option<Hook
  { command: String, carry_over: bool }>` (the entry whose command ends in ` hook` or
  ` hook --carry-over`, the path unquoted), `remove(settings) -> (Value, changed)` (every
  entry of ours, the user's other hooks untouched, empty lists and the `hooks` object
  deleted when nothing is left). `init.rs` and `hook.rs` call the core; their behaviour
  and `cli.rs`'s init tests do not change. **Test:** `crates/core/tests/hook_setup.rs`:
  merge adds the three events and keeps the user's own hooks and other settings; a second
  merge changes nothing; `registered` reads back the path (quoted when it has a space)
  and the carry-over flag; `remove` leaves the user's hooks and deletes ours, and is a
  no-op when none is there; a settings file that is not an object becomes one.
  **9.6b The command rides inside the `.app`.** `app/src-tauri/tauri.conf.json`
  `bundle.externalBin: ["binaries/ccboard"]`; the Makefile's `build` first runs
  `cargo build --release -p ccboard` and copies `target/release/ccboard` to
  `app/src-tauri/binaries/ccboard-$(rustc -vV | sed -n 's/host: //p')` (Tauri wants the
  target triple in the file name and drops it when bundling; `binaries/` is git-ignored).
  Check after `make build` that `Contents/MacOS/ccboard` exists and runs (`ccboard
  --version`); if Tauri keeps the triple in the name, adapt the path the app uses (9.6c)
  rather than the build. **Test:** a Rust unit test in `app/src-tauri/src/menu.rs` that
  `hook_command()` is `<the app's own executable folder>/ccboard hook`, quoted when the
  path has a space; `make lint` unchanged.
  **9.6c The menu item.** In the Help menu, under "Open debug log": one item whose label
  follows the state the app read at start and after each change: "Install hook…" when
  none of ours is registered, "Update hook…" when ours is registered under another path
  (an older build, a moved app), "Remove hook…" when ours is registered under this app's
  path. Install and Update: `tauri-plugin-dialog`'s `ask` (the app has the plugin): title
  "Install ccboard's hook?", message "Claude Code will run <path> hook when a session
  starts, when it notifies and when it stops. It tells ccboard which session is live.
  Nothing is sent to Claude." Yes → a second `ask`: "Also carry open to-dos into a new
  session? That text is the one thing ccboard hands to Claude." Then read
  `~/.claude/settings.json` (or `$CLAUDE_CONFIG_DIR`, as `paths::claude_dir()` says),
  `merge`, write it atomically (`store::archive::write_atomic`, as `init` does), and show
  a notification "ccboard's hook is installed" (or "…updated"). Remove: one `ask`
  ("Remove ccboard's hook from Claude Code's settings?"), then `remove` and write. The
  dialogs run on the main thread like the tray's handlers; the file work in a thread, as
  `save_file` does. On the app's start, read the file once: if ours is registered and its
  command's path does not exist (the app moved), one notification "ccboard's hook points
  to a moved app · Help → Update hook…", once per start, never again. No other prompt,
  ever: a user who never opens the menu never hears of the hook. **Files:** `menu.rs`,
  `shell.rs` or a new `hook_menu.rs`, `lib.rs` (the start-up check). **Test:** the label
  for each state is a pure function, unit-tested with the three cases; the start-up check
  is a pure function `moved(registered: &Hook) -> bool`, tested with a temp file that
  exists and a path that does not; `menu.rs`'s existing test lists the new item among the
  app-side ones (no hash). **Help (rule 13):** `10-start.md` gains "The hook (optional)":
  what it adds, that the app works without it, Help → Install hook…, and `ccboard init`
  for the command-line install; `80-privacy.md`'s "It writes" names the settings file
  "when you say yes to Install hook… or run `ccboard init`"; `docs/SECURITY.md`'s
  settings.json row says the same. `70-command-line.md` unchanged.
  **Done when (9.6):** on the owner's Mac, from the built app in `/Applications`: Help →
  Install hook… asks twice, `~/.claude/settings.json` then names
  `/Applications/ccboard.app/Contents/MacOS/ccboard hook` for the three events, a new
  `claude` session appears on the board at once, and after `/clear` the open to-dos
  arrive in the new session; Help → Remove hook… takes the three entries out and leaves
  the owner's other hooks; a copy of the app that never touches the menu shows no prompt
  and works as before.

- [x] **9.7 A lighter first page** (S; one commit per lettered part; added 2026-12-01)
  Opening a board on a big session costs the server a spike: measured 2026-11-30
  (docs/MEASURE.md, review B.14) at 701 MB peak RSS for a made-up 228 MB session, because
  the first subscription ships the follower's whole event ring (`HISTORY_MAX`, 20,000
  events, each with its full output) as `snapshot` chunks, and the board then holds all
  of it as objects. On an 8 GB Mac next to Claude Code, Chrome and a video that spike is
  what makes macOS swap, and everything stalls. The count caps nothing when outputs are
  long; a byte budget does. Nothing is lost: the derived state (slices) is computed from
  the whole log and sent whole, and an older turn comes back through `history`, which
  since review B.7 reads it from the log's offset in under a millisecond.
  **9.7a The ring is bounded by bytes too.** `follow/follower.rs`: next to `HISTORY_MAX`,
  `HISTORY_MAX_BYTES: usize = 24 << 20` (24 MB of events, measured as
  `serde_json::to_string(e).len()` once when the event is remembered and kept in a parallel
  `VecDeque<usize>`, so nothing is serialised twice). `remember` drops from the front
  while either limit is passed; `dropped` counts (the slices' "N older entries not shown"
  already read it). `reread_turn` and `turn_start` are untouched: they read the log, not
  the ring. **Test:** `tests/follower.rs`: 3,000 events of 20 KB outputs keep at most
  24 MB (count them through `history()`), the newest ones; `events_of_turn` for a dropped
  turn is `None` and `reread_turn` still returns it; the small fixtures keep every event.
  **9.7b The first page is the newest 2,000 events.** `hub.rs` `greeting`: `HistorySpec`
  `all` sends the newest `FIRST_PAGE` events (`pub const FIRST_PAGE: usize = 2_000`), not
  the whole ring; `Count(n)` stays as it is; `tail` too. The `snapshot` frame says what was
  left out: a new field `before: u64` on the **last** chunk (events older than the page
  that the server still holds or can read: the ring's older events plus `dropped`), 0 when
  nothing was. `docs/PROTOCOL.md` and Appendix B say so. Board: `apply.ts` keeps `before`
  in the store as `olderEvents`; the "older entries not shown" line that the messages and
  commands panes already show when the ring dropped events shows for `olderEvents > 0`
  too, with the same wording (the plan's `[` and `]` bring any turn back; history on
  demand does the rest). **Test:** `tests/hub.rs`: a log of `FIRST_PAGE + 300` events:
  the snapshot chunks hold exactly `FIRST_PAGE` events, the newest, and the last chunk's
  `before` is 300; `history` for turn 1 still answers; a log of 50 events has `before: 0`.
  `apply.test.ts`: `before` lands in `olderEvents`; `messages.test.tsx`: the line shows.
  **9.7c The budget row and the number.** Section 15's table gains "First subscription to
  a 200 MB session (server): under 150 MB peak RSS, first `snapshot` under 2 s" (250 MB
  since 2026-12-03, Decisions log); the
  replay-speed test (`tests/replay_speed.rs`, run by `make bench`) gains
  `a_first_subscription_to_a_220_mb_log_stays_small`: a hub on the generated log, one
  subscriber draining the queue, the process's RSS sampled before and at the end
  (`sysinfo`, already a dependency; the test asserts the growth, not an absolute, under
  the budget). Write the measured numbers into docs/MEASURE.md as the review's B.14 row did.
  **Help (rule 13):** `20-panes.md` (messages, commands): one sentence that a long session
  opens on its newest part and `[` `]` or a click in turns bring older ones. **Done when
  (9.7):** `make bench` passes with the new test; on the owner's Mac, opening the board on
  the longest session in the archive (Sessions → replay at 0) shows no stall, and
  Activity Monitor's peak for `ccboard-app` while it opens stays under 250 MB above idle.

- [x] **9.8 Panes that fit their size** (M; one commit per lettered part; added 2026-12-01)
  A state pane has two sizes today, the tile and the full view, with one threshold between
  them, and the full view draws the same thing at 400 px and at 1600 px: zoomed, the
  system pane's gauges and sparklines stay 360 px wide and 28 px high, and the cost tile is
  too tall for a small pane. The owner, 2026-12-01: show what fits, by priority, and let
  what is shown grow with the pane. Nothing new is read or sent; this is the board only.
  **9.8a The pane knows its size.** `PaneProps` gains `size: { w: number; h: number }`
  (the leaf's measured size, which `Board.tsx` already has; tests get it from `sizes`).
  `panes/types.ts` documents it; `docs/PANES.md` and `USER_PANES.md` name it (a user pane
  gets it in its `props` message too: add it to the SDK's `PaneProps` and the init/props
  frames, `sdk/pane-sdk`, with its tests). A helper `lib/fit.ts`: `fit(size, blocks)`
  takes blocks `{ key, h: number | ((w) => number), min?: number }` in priority order and
  returns the keys that fit in `size.h` from the top, always at least the first; a block's
  `h` is its height in px at width `w`. **Test:** `fit.test.ts`: three blocks, a height for
  one, two and all; the first always.
  **9.8b Gauges and sparklines fill the pane.** `shell.css`: `.gauge` and `.sparkline`
  lose `max-width: 360px`; a sparkline's height comes from the pane: the system pane sets
  `style={{ height }}` with `height = clamp(size.h / 8, 28, 160)`; per-core gauges go
  into a grid of as many columns as fit 120 px each. The plot pane already fills; check
  the games and the page pane are untouched. **Test:** `system.test.tsx` at `FULL` and at
  `{ w: 1600, h: 1000 }`: the sparkline's inline height differs and grows.
  **9.8c Priorities per state pane.** Each state pane's `Full` (and `Tile`) uses `fit`
  with its blocks in this order, so a small pane shows the top of the list and a big one
  everything:
  - **cost:** total; context bar; per-model table; per-turn tokens sparkline; API vs wall
    time; lines added and removed. The tile is the same function at a small size: under
    the tile threshold it shows the total and, when 60 px more are there, the context bar.
  - **system:** CPU and memory gauges; Claude's row; swap and load; per core; the three
    sparklines (CPU, memory, Claude).
  - **git:** branch and counts; the uncommitted files; the commits of this session.
  - **context:** model and mode; MCP servers; skills used; memory files; agents and
    environment.
  - **questions:** the open question and its options; the permission prompt's detail; past
    answers.
  - **notes:** the editor fills whatever is there (no blocks); the bookmark list below it
    only when 120 px remain.
  A block that does not fit is left out, never squeezed; when any block is left out the
  title row's counters end with "…" (a `<span className="more">…</span>` with the title
  "a bigger pane shows more"). **Test:** `cost.test.tsx` and `system.test.tsx` at four
  sizes ({ w: 200, h: 90 }, `TILE`, `FULL`, { w: 1600, h: 1000 }): the blocks present at
  each (by `data-block` attributes), the "…" when one is missing, none at the largest.
  **Help (rule 13):** `10-start.md` "Panes, tiles and full views": a pane shows what fits
  and more as it grows; "…" in the title row means a bigger pane shows more. **Done when
  (9.8):** on the owner's Mac the cost pane at its smallest shows the total alone and
  zoomed shows everything; the system pane zoomed fills the board with its sparklines; no
  pane spills or scrolls its own frame at any size on the iPad screen.

- [x] **9.9 Find in a pane** (S; one commit per lettered part; added 2026-12-02)
  `/` hides the entries without the text, and that is all it does: a command whose output
  is 300 lines stays because the word is somewhere in it, with no mark where, and the only
  way from one hit to the next is to scroll and read. The owner, 2026-12-02: mark the
  matches and step through them, as an editor's find does (VS Code: a counter, ↑ ↓,
  Enter for the next, Shift+Enter for the previous). Nothing new is read or sent; this is
  the board only. Build it before 9.6.
  **9.9a The matches are marked.** `lib/find.ts`: `occurrences(text, needle): number[]`
  (the start offsets of the matches, each after the end of the one before, as the marks
  are drawn, case-insensitive, no regex: a lowercase `indexOf` loop; an empty needle gives
  none) and a component `<Marked text needle current? />`
  that renders the text with each match in `<mark className="match">` and the
  `current`-th one (0-based, optional) also with `className="match current"`. Every pane
  that filters today (commands, diffs, messages, errors, turns, tasks, todos, files,
  recap, web, and tests since review PAN-15) wraps the fields it draws of what its filter tests in `<Marked>`: the
  command line and its output, the diff's short path and lines, the prompt and the
  answer, the error's title and detail, the turn's preview, the task's name, command and
  output, the to-do's line, the tree's names, the recap's preview and files, the page's
  title and address. Only rendered rows are marked
  (`VirtualList` renders the rows on screen), so the cost is bounded whatever the session
  holds. A collapsed entry (a long output, a long prompt) whose preview lines hold no
  match shows, in place of its last preview line, the first line with a match, prefixed
  "…", and its header ends with the entry's match count ("· 3 matches"); `Enter` expands
  as before. `shell.css`: `.match` is a yellow-tinted background with the text colour
  kept, `.match.current` an orange one with a 1 px outline, both readable in dark and
  light (the theme variables `--match`, `--match-current`; `lib/theme.ts` lists them
  with the others). **Test:** `find.test.ts` (`occurrences`: none for an empty needle,
  "aaaa" / "aa" gives offsets 0 and 2, as many as the marks drawn, case-insensitive);
  `commands.test.tsx` (a filter marks the word in a command and in its output; a
  collapsed output whose preview has no match shows the matching line and "· N matches").
  **9.9b Next and previous.** The leaf's filter box (`layout/Board.tsx`) gains, to its
  right, a counter "3 of 12" (or "no matches", or nothing while the pane reports no
  count) and two buttons ↑ ↓ (titles "previous match (Shift+Enter)", "next match
  (Enter)"). `Enter` in the box steps to the next match, `Shift+Enter` to the previous,
  `Escape` clears the filter and closes the box as today; the box stays open while the
  filter is active, as today. Two pane keys, `find_next` (`Ctrl+g`) and `find_prev`
  (`Ctrl+Shift+g`), do the same with the focus in the pane (`lib/keys.ts`, scope `pane`,
  panes commands, diffs, messages, errors, turns; the keys table in the help lists them
  by itself). The box's buttons and keys go through `paneAction(action, path)`, so the
  pane receives `find_next` / `find_prev` on its leaf like every pane key. `PaneProps`
  gains `setFound(found: { index: number; total: number } | null): void` (`panes/types.ts`;
  documented in `docs/PANES.md`; a user pane may call it too through the SDK, with the
  `found` message added to `sdk/pane-sdk` and `USER_PANES.md`); the leaf keeps the value
  in state and shows it in the box; a pane that never calls it shows no counter. A hook
  `useFind(shown, textOf, needle, props)` in `lib/find.ts`: it counts the occurrences
  over `shown` (the same list the filter left, and in each entry the text it draws with
  `<Marked>` once open, the pane's `drawnText`, so the counter agrees with what is
  visible; the filter may test more, a hidden output line, and that is not counted:
  review PAN-5, PAN-6), keeps the current one as `{ key, n }` (the item's key and the
  occurrence number inside it, so a live list that grows keeps the place; a key that
  disappears moves to the first match), listens to `find_next` / `find_prev` through
  `usePaneKey`, calls `props.setFound` whenever the count or the position changes and
  `null` on unmount or when the filter is cleared, and returns `{ reveal, currentOf(key) }`:
  `reveal` is the index of the current item for `VirtualList` (`revealAlign="auto"`, like
  an arrow step), and `currentOf(key)` the occurrence number a row passes to `<Marked>`
  as `current` (one running count through the row's fields, in the order the pane's
  `searchText` joins them). A step to a match inside a collapsed part of an entry
  expands that entry (the pane's `open` map) before the reveal; after the row renders,
  the `.match.current` element is scrolled into view inside the list
  (`scrollIntoView({ block: "nearest" })`), so a hit deep in a tall output is on screen.
  The found entry becomes the pane's current entry: `g`, `Enter` and `y` act on it, as
  after an arrow step (`lib/jump` `currentOf` order: landed, clicked, newest, unchanged),
  and nothing is selected in the other panes until `g`. The panes with a `VirtualList`
  of entries get the stepping: commands, diffs, messages, errors, turns. The others (tasks,
  todos, files, recap, web) call `setFound({ index: 0, total })` for the count only, and
  their `Enter` / `Shift+Enter` do nothing (the buttons are hidden when `total` is the
  whole report). **Test:** `find.test.ts` (`useFind` with a stand-in list: next wraps to
  the first, prev from the first wraps to the last, an item removed moves to the first
  match, a needle change resets to the first, the count reported each time);
  `commands.test.tsx` (`/` then Enter twice: the box says "2 of N", the list's reveal is
  the second match's row, the row's second occurrence is `.current`; a match inside a
  collapsed output opens it; Shift+Enter goes back; Escape clears the marks and the
  counter); `App.test.tsx` (`Ctrl+g` in a focused commands pane with a filter steps, the
  same key without a filter does nothing).
  **Help (rule 13):** `10-start.md`, a new section "Find in a pane" after "Following":
  `{key:filter}` hides what does not match and marks every match; Enter and Shift+Enter
  in the box (or `{key:find_next}` / `{key:find_prev}`) step through them, a collapsed
  entry opens on its match, Escape clears. `20-panes.md`: one line under the list panes.
  `docs/PARITY.md` `/` row: "marks the matches; Enter / Shift+Enter, `find_next` /
  `find_prev` step; the reference only hides". **Decisions-log line:** `Ctrl+g` for
  `find_next`, because `n` is taken (notes) and F3 needs `fn` on a Mac keyboard; the
  stepping is per pane, not across the board, because a filter is per pane. **Done when
  (9.9):** on the owner's Mac, zoomed messages with `/` and a word Claude used often:
  every occurrence is marked, the box says "1 of N", Enter moves the list to each in turn
  and wraps, a hit inside a collapsed answer expands it and is on screen, Shift+Enter goes
  back, `Ctrl+g` does the same from the pane, Escape leaves no mark and no counter; the
  same in commands with a word deep in a long output; typing in the box on a session with
  thousands of entries shows no visible lag.

**Deferred by the owner (2026-11-30; cost is not a constraint on the owner's plan):**
budget alerts (a daily and weekly USD limit with one notification), a compaction warning
at 85 % of the context, and turn-cost outliers in the turns and recap panes. Written up as
steps 9.10 to 9.12 on 2026-12-02 at the owner's request; **still deferred**: build them
only when the owner schedules them (TODO.md), in any order, each on its own.

- [ ] **9.10 Budget alerts** (S; one commit per lettered part; written 2026-12-02,
  deferred) Claude Code's cost is per session; nothing adds up a day or a week. Two
  limits in US dollars, each off by default, each with one notification when passed. The
  money is an estimate: Claude Code's own saved totals plus ccboard's estimate since
  (the `cost` slice's `since_saved`), as the cost pane already shows with "≈". Nothing
  new is read: the turns already carry `cost_usd` and the index already has `turns.cost`.
  **9.10a The spend.** `store::search::spend(conn, from, to) -> f64`: the sum of
  `turns.cost` for the turns whose `started` falls in `[from, to)` (seconds since 1970),
  across every indexed session; a turn without a cost counts 0. `local_day_start(now,
  offset)` and `local_week_start(now, offset)` (Monday 00:00 local, the day view's offset,
  `chrono` as 9.3c uses it; both take `now` and the offset as parameters, never the
  clock). The live session's turns are in the index while recording is on (the recorder
  indexes as it goes); with recording off there is no spend to add up and the alerts say
  so (9.10c). **Test:** `tests/store.rs`: three sessions, turns on Sunday 23:30, Monday
  00:10 and Tuesday local time at a fixed offset: `spend` for Monday is the Monday turn
  only, for the week Monday 00:00 → now both of the week's turns; a turn with no cost
  adds 0; the week starts on Monday at both a positive and a negative offset.
  **9.10b The notification.** Settings `budget.day_usd` and `budget.week_usd` (numbers, 0
  or absent for off; PLAN 12's table gains them). The hub checks on its 5 s status
  heartbeat (as the idle reminder does, 9.2a), at most once a minute: `Notifier::budget(
  spent_day, spent_week, limits, day_key, week_key) -> Option<Notice>`, one notice per
  limit per day or week (`once("budget:day:<local date>")`, `"budget:week:<monday>"`),
  title "Budget passed", body "Today ≈ $12.40 of your $10 limit" or "This week ≈ $61 of
  $50": an amount and a limit, never a prompt or a project. A new kind `Kind::Budget`
  (setting `notify.budget`, on; webhook event `budget`), held during quiet hours like the
  others (9.2d). **Test:** `notify.rs`: under the limit nothing; over it one notice, not
  again the same day; again the next day; the week the same; a limit of 0 never; both
  limits passed at once give two notices. `tests/hub.rs`: an indexed session over a
  day limit of $0.01 gives one `budget` notice through the shell, once.
  **9.10c Settings and the strip.** Settings: "Daily budget (USD, 0: none)" and "Weekly
  budget (USD, 0: none)", with today's and this week's spend under them ("today ≈ $4.20
  · this week ≈ $18.90"), from a new request `spend {}` → `spend {day, week}`
  (PROTOCOL.md, Appendix B). With recording off the two fields are shown disabled with
  "needs Recording on". The cost pane's title row, when a limit is set, shows the day's
  share ("62 % of today"); nothing when none is set. **Test:** `Screens.test.tsx`
  (the fields save; the spend line; disabled with recording off); `cost.test.tsx` (the
  share in the title row only with a limit). **Help (rule 13):** `50-notifications.md`
  "Budget"; `40-screens.md` (settings); `20-panes.md` (cost). **Done when (9.10):** on
  the owner's Mac, a daily limit below today's spend gives one "Budget passed" notice and
  no second one that day; the settings screen shows today's and this week's spend.

- [ ] **9.11 Compaction warning** (S; one commit; written 2026-12-02, deferred) The cost
  pane already shows the context's share and "≈ N turns to auto-compact at this rate";
  nobody looks at it in time. Claude Code compacts on its own at about 92 % of the window
  (`AUTOCOMPACT_SHARE`), and a compaction loses detail the user may want to keep (a
  `/compact` with instructions, or a fresh session, are the user's choice). One
  notification when the context first passes a threshold in a session. **Do:** setting
  `notify.compaction_share` (a share, default 0.85; 0 for off). `Notifier::context(share,
  turns_left, session, threshold) -> Option<Notice>`, once per session and per crossing:
  armed again only after the share falls under the threshold minus 0.1 (a compaction or
  `/clear` drops it), so a share that hovers at 85 % does not repeat. Title "Context
  nearly full", body "85 % of the context · ≈ 3 turns to auto-compact": numbers only. The
  hub calls it when the `cost` slice changes (its `context_share` and `turns_to_compact`).
  New `Kind::Compaction` (setting `notify.compaction`, on; webhook event `compaction`),
  quiet hours as the others. The cost pane's context bar gets a tick at the threshold
  next to the 92 % mark, and its "≈ N turns" line turns amber above the threshold.
  **Test:** `notify.rs`: 0.80 nothing; 0.86 one notice; 0.88 nothing more; 0.70 then
  0.86 again one more; threshold 0 never; another session its own. `cost.test.tsx`: the
  second tick and the amber line above the threshold. **Help (rule 13):**
  `50-notifications.md` "Context nearly full"; `20-panes.md` (cost: the second tick).
  **Done when (9.11):** on the owner's Mac, a long session gives one "Context nearly full"
  notice before Claude Code compacts, and none again until after the compaction.

- [ ] **9.12 Turn-cost outliers** (S; one commit; written 2026-12-02, deferred) A turn
  that cost five times the usual is worth a look (a runaway loop, a huge file read twice),
  and the turns and recap panes give every turn the same weight. **Do:** a pure
  `lib/outliers.ts` `outliers(costs: (number | null)[], factor = 3, min = 0.25) -> Set<
  number>`: the indexes whose cost is at least `factor` times the median of the session's
  costed turns so far and at least `min` dollars (so cheap sessions never flag); fewer
  than 5 costed turns flag nothing. The turns pane's line ends with "$1.84 ⬆" in the
  warning colour for an outlier (title "about 4× this session's usual turn"); the recap
  card's cost bit turns amber with the same mark; the cost pane's per-turn table marks the
  row. Settings: "Mark costly turns" (`outliers`, on). No notification: this is for
  looking back. **Test:** `outliers.test.ts` (fewer than 5 turns nothing; the median
  rule; the dollar floor; nulls skipped); `turns.test.tsx` and `recap.test.tsx` (the mark
  on a seeded outlier, none when the setting is off). **Help (rule 13):** `20-panes.md`
  (turns, recap, cost: "⬆ a turn that cost far more than the session's usual one").
  **Done when (9.12):** on the owner's archive, a session with a runaway turn shows it
  marked in turns, recap and cost, and a session of even turns shows no mark.

- [ ] **9.13 Tester kit** (S; one commit; written and built 2026-12-02, not yet run) A
  tester without Rust needs three things: a way to turn the debug log on without a
  terminal, a way to measure CPU and memory as the owner does (4.5), and a page that says
  how to open an unsigned app and what to send back. **Do:** (1) Help → "Debug log (from
  the next start)", a tick item: ticked, it writes `<app dir>/debug-log.on`; unticked, it
  removes it; `paths::debug_wanted` honours the file next to `CCBOARD_DEBUG=1`, so the
  app and the command start the log at their next start; a notification says so. Help →
  Open debug log's notice names the item instead of the variable. (2) `scripts/tester/`:
  `TESTER.md`; `ccboard-debug.command` (quits ccboard, opens it with `CCBOARD_DEBUG=1` for
  that run, finds the app in /Applications or next to the script); `ccboard-measure.command`
  (asks for the hours, runs the bundled `ccboard measure --find --interval 30 --log` into
  `~/Desktop/ccboard-measure-<date>.csv`). (3) `make tester`: the .app, TESTER.md and the
  scripts zipped as `target/release/ccboard-tester.zip`. **Files:** `crates/core/src/paths.rs`,
  `app/src-tauri/src/menu.rs`, `scripts/tester/*`, `Makefile`, `docs/SECURITY.md`,
  `README.md`. **Test:** `paths::tests::the_flag_file_turns_the_debug_log_on`;
  `menu::tests::the_app_side_items_send_no_hash` (the new id). **Help (rule 13):**
  `90-troubleshooting.md` "The debug log" and "Testing ccboard for someone else";
  `40-screens.md` the Help menu's items. **Done when:** on the owner's Mac, Help → Debug
  log ticks, a restart writes `debug.log` and Help → Open debug log opens it; `make tester`
  gives a zip; on a Mac without Rust the two scripts run from the unzipped folder and the
  CSV has rows for `ccboard-app` and `claude`.

**Later, not in this plan:** a `ccboard mcp` command exposing `query_readonly` and
`search` to an MCP client, so Claude itself can ask about past sessions with targeted
queries. Read-only and opt-in, like `--carry-over`, because results enter Claude's
context.

---

## 15. Budgets and how to measure

On the owner's Mac (Apple silicon), averaged over 60 s unless stated:

| What | Budget |
|---|---|
| One follower on a quiet log (CLI) | 0.0 % CPU, under 30 MB RSS |
| Desktop app, `twelve` layout, Claude idle | under 0.5 % CPU, under 150 MB RSS (all of the app's processes) |
| Desktop app, Claude working | under 5 % CPU |
| Replay of a 220 MB / 30k-line log | first frame under 3 s, complete under 5 s |
| First subscription to a 200 MB session, server | under 250 MB peak RSS above idle (150 until 2026-12-03, Decisions log); first `snapshot` under 2 s (step 9.7) |
| Launch to first frame | under 0.5 s warm, 1.5 s cold |
| Eight-hour run | RSS growth under 20 % |
| Installer size, macOS | under 20 MB |
| Search over 100 sessions | under 100 ms |

`make measure` runs `ccboard measure [--seconds N] [--find]` (port of
`ref:tools/measure.py`): with `--find` it samples every process whose program name
contains `ccboard` (Decisions 1.5) and each live Claude Code session's process, once per
second, and prints average and peak CPU and RSS per process. For the webview helper processes also note Activity Monitor's numbers. Write
results in `docs/MEASURE.md` with date, commit, machine, layout, and what Claude was
doing.

---

## 16. Risks and what to do about them

| Risk | What to do |
|---|---|
| Claude Code changes the log format | The adapter counts `Skipped` and the errors pane and strip show it. After every Claude Code update run the real-logs test. Survey logs the way `docs/LOG_FORMAT.md` ("Drift detection") describes, update `docs/LOG_FORMAT.md`, add a made-up fixture, fix the adapter. |
| The live status file changes or disappears | The inference rules in 7.2 take over. The hook's Notification and Stop events are a second source. |
| Tauri's multi-webview is not usable | The spike in 4.3 decides early. The always-on-top window is an acceptable fallback. |
| WebKitGTK on Linux is slower and lacks codecs | Keep the board free of heavy CSS effects. Document video as a limitation on Linux. |
| Rust compile times | Use `cargo check` in the editor; the board's dev server does not rebuild Rust. |
| A network feature leaks a secret from a log | Core has no network code (CI). The server binds loopback or Tailscale with identity. Notifications and webhooks carry state only. Exports redact by default. |
| Memory grows over the day | Bounded buffers everywhere: hub queues, mounted entries, the event ring buffer, state histories capped by turn count with history on demand. The eight-hour measurement in 4.5. |
| SQLite corruption | WAL mode, one writer, `PRAGMA quick_check` at start, `ccboard reindex` from the archive. |
| A pane bug takes the board down | Every pane renders inside an error boundary. The pane shows "failed", the rest keeps running. |
| The engineer drifts from the plan | Rules 3 and 4 in section 13. Review each phase against this file before starting the next. |
| Several sessions at once | The strip stacks up to four rows, then becomes a list. Followers close 30 s after their last subscription. |
| Wrong durations from clocks | All timestamps are UTC from the log. Durations use log timestamps only, never the wall clock. |

---

## 17. Decisions the owner makes (ask once; use the default meanwhile)

1. The name. Default `ccboard`. Check crates.io, npm, GitHub, Homebrew, and the bundle
   id `com.<owner>.ccboard`.
2. The licence. Default MIT.
3. Where the new repository lives. Default: a sibling folder of this one.
4. The GitHub repository, for CI and releases.

---

## 18. Decisions log

One line per decision the plan did not make: date, step, decision, why.

- 2026-11-26 · plan · Rust + Tauri + React chosen. One board for the window, a browser
  tab and other devices; the core compiles into the shell; 10–15 MB installed. Not to
  be reopened.
- 2026-11-26 · plan · One transport only (WebSocket to a local server), also inside the
  desktop app. The board is the same page everywhere and can be debugged in Chrome.
- 2026-11-26 · plan · The terminal is never embedded. The app attaches to a session by
  reading files.
- 2026-11-28 · plan · User panes are in scope (phase 8), as sandboxed iframes over a
  `postMessage` bridge, with read-only SQL (`ccboard query`, step 1.11) as the data path
  for scripts and panes alike. An MCP server over the same read-only queries is "later".
- 2026-11-28 · 0.1 · `cargo deny` runs with the core as the only root (`--manifest-path
  crates/core/Cargo.toml`): a workspace-wide ban on `axum` would also forbid it in `ccboard-serve`.
- 2026-11-28 · 0.1 · `app/src-tauri` (`ccboard-app`) is a workspace member: one lockfile, one
  `target/`, and `make lint` covers it.
- 2026-11-28 · 0.1 · Board dev tools beyond section 4: `jsdom` (DOM for vitest and Testing
  Library), `typescript-eslint`, `@eslint/js`, `eslint-plugin-react-hooks` (eslint for TS and
  React). The template's `@tauri-apps/api` and opener plugin are removed: no Tauri IPC in the board.
- 2026-11-28 · 0.1 · Bundle id `com.felipeburry.ccboard` (pattern of section 17.1). `make
  measure` prints a placeholder until `ccboard measure` exists.
- 2026-11-28 · 0.3 · The markdown link check is `scripts/check-links.mjs` (Node, no new
  dependency): relative links and `#anchors` only; external links are not fetched, so lint
  stays offline.
- 2026-11-28 · 1.1 · A variant's own `kind` field (`Notice`, `ContextInfo`, `BackgroundStart`,
  `Finding`) is written `<variant>_kind` on the wire (`notice_kind`, ...): the event's `kind` is
  the variant name. Fields the reference has beyond Appendix A are kept; `FindingLevel` adds
  `Info`, which the reference's claims watcher uses. Timestamps stay strings (no date crate).
- 2026-11-28 · 1.2 · A `system`/`turn_duration` line becomes `Notice{kind:"turn_duration",
  text:"<ms>"}` (Appendix A has no event for it). Notice kinds keep the reference's names
  (`command`, `command_output`, `interrupt`, `compact_summary`, ...). An adapter panic is caught
  per line and counted as `adapter-error`. `serde_json` uses `preserve_order` so tool inputs
  keep the log's key order.
- 2026-11-28 · 1.3 · A `toolUseResult` that is a string or a list is kept whole in
  `ToolResult.data["value"]` (`data` is a map). Timestamps are parsed by a small ISO-8601
  function in the adapter (`time.rs`) instead of a date crate. `error_kind` is `ExitCode` for an
  `Exit code N` prefix, `Denied` for the two denial phrases, `BadCall` for `<tool_use_error>`,
  else `Other`.
- 2026-11-28 · 1.4 · The hook's carry-over text is recognised by "Open to-dos carried over by
  ccboard" (what step 1.10's hook will print) and by the previous tool's wording, for imported
  archives. `ContextInfo.text` holds the model id for `Model`; the names are in `items`.
- 2026-11-28 · 1.5 · Pointer files are `<app dir>/sessions/<id>.json` (`transcript_path`, `cwd`,
  `session_id`, `time`); `any` follows the newest pointer, else the newest log. A live file whose
  pid is dead means `not_running`; inference (7.2) applies only when no live file names the
  session. Replaced files are told apart by inode on Unix only. The follower is polled; callers
  wait on `follow::watch::Watch` (notify on the log folder, Claude's sessions folder and the app
  folder; 1 s polling when a folder cannot be watched). `ccboard measure` (section 15) and a
  hidden `ccboard follow` that prints counts arrive here because this step's measurement needs
  them; `measure --find` matches processes by program name, so `sh -c` wrappers and `cargo`
  are not counted. New dependencies from section 4: `notify` 7, `sysinfo` 0.37, `directories`,
  `clap`, `anyhow`.
- 2026-11-28 · 1.6 · Deltas are generic: `{slice, op: upsert|remove|set, key?, value}` (an
  entry by key, or the whole slice for small ones), so the board applies every slice the same
  way. The capped list slices (calls, diffs, findings, errors) keep the newest 5,000
  entries; tests, web, background, files, turns and timing are not capped (one entry per
  test run, fetch, task, file or turn; review STA-18). The calls slice keeps the first 3 and last 5
  output lines (the full output stays in the events). Versions are counts in the files slice;
  their content is rebuilt on demand by `state::versions` (the reference's way). The git slice
  runs only `rev-parse`, `status` (also for ahead/behind, instead of `rev-list`) and `log`, when
  the caller asks (`Git::refresh`). The follower applies the state and puts the deltas in its
  batches. New dependencies: `similar` 2, `regex` (not in section 4: the test-run and risk rules
  are regular expressions ported verbatim), `insta` (tests).
- 2026-11-28 · 1.7 · Watchers return `Finding` events (with turn, seq and time of the event they
  are about) instead of bare findings. `Finding.call_id` also holds a prompt's or an answer's
  uuid, as the reference's `ref` did. The `shlex` crate does not split `;|&<>()` the way the
  reference's `shlex.shlex(punctuation_chars=True)` does, so `watch/shell.rs` is a small port of
  that tokenizer instead (no dependency added). The secret rules live in `export/redact.rs`
  already, as in the reference; Rust's regex has no look-around, so the long-token rule is a
  hand-written scan.
- 2026-11-28 · 1.8 · Search covers commands, changed file paths, prompts, answers and notes (the
  five FTS tables of 7.5); tool output is not indexed (the reference's grep left it out by
  default too). Approvals are a table in the database instead of the reference's jsonl file.
  Statistics group by the UTC day: the standard library has no time zones and the plan lists
  no date crate. The recorder takes a per-session lock file with the standard library's
  `File::try_lock` (no `filelock`-style crate), re-indexes the archive when it takes over, and
  writes rows after every poll that archived lines. `rusqlite` 0.37 with `bundled` (FTS5 is
  compiled in; there is no separate `fts5` feature).
- 2026-11-28 · 1.9 · Export times are UTC (no time-zone crate); the reference's output was
  made with `TZ=UTC` for the comparison. The HTML export renders Markdown with `pulldown-cmark`
  (new dependency: the reference used markdown-it; raw HTML is shown as text) and has no
  syntax colours (the reference used Pygments). The JSON export uses this app's event model.
  The differences are listed in `docs/EXPORT.md`.
- 2026-11-28 · 1.10 · `status` uses the live file, else PLAN 7.2's inference from the last 64 KB,
  and says so (`inferred` in `--json`). The hook copies the previous session's notes to the new
  one in the database on a fresh start or `/clear` (the reference copied a notes file); only
  `--carry-over` prints anything. `init` registers the absolute path of the running binary
  (hooks may not have the user's PATH) and keeps every existing setting and hook. `grep --in`
  takes commands, files, prompts, answers, notes. `import-ccview` reads `<claude dir>/ccview/`
  only after the user says yes (or `--yes`), copies without overwriting, and skips the previous
  tool's run-state layout files (`<time>-<pid>.json`).
- 2026-11-28 · 1.11 · The statement as written must itself be read-only (checked before it is
  wrapped), the connection is opened with SQLite's read-only flag, and the 5 s stop uses
  rusqlite's progress handler (feature `hooks`). `--params` values are bound as text.
  `docs/SCHEMA.md` is rewritten by `CCBOARD_UPDATE_EXPECTED=1 cargo test -p ccboard-core --test
  query`; the test also fails when a column has no comment.
- 2026-11-28 · 2.1 · Appendix B's "replies" got these fields: `notes{sub,text}`,
  `marks{sub,turns}`, `layouts{names}`, `layout{name,tree}`, `settings{values}`,
  `sessions{rows}`, `search{hits}`, `stats{rows}`, `export{session,format,name,content}`.
  `state.delta` is the slice's `{op, key?, value?}` from step 1.6. Both frame enums end in an
  `Unknown` variant so an unknown type is ignored, not an error.
- 2026-11-28 · 2.2 · The hub has no network: `connect()` gives a client id and a bounded queue of
  JSON text, `receive()` takes a frame, `tick()` polls; the server (2.3) moves text between
  sockets and queues. A new follower catches up before the first greeting, so a subscription
  always gets `session`, `snapshot` chunks, a snapshot of every slice, then live frames. Deltas
  of one tick are coalesced to the newest per (slice, key). A turn no longer in memory is read
  again from the log, from the offset where it starts (the follower remembers each turn's
  offset and line count since review B.7; before that, from line 1). `replay` answers "not yet" until step 3.6. The
  hub runs the recorder for each followed session when recording is on, and calls
  `Shell::set_tray` when a status changes. A client silent for 60 s is dropped by the
  hub. New dependency: `notify` is used directly for one shared wake channel (already in
  section 4).
- 2026-11-28 · 2.3 · The embedded board lives in `crates/serve/board/` (a placeholder page until
  phase 3 builds the board there). The token is 32 random bytes from `getrandom` (new
  dependency: the standard library has no random source). The server writes
  `<app dir>/server.json` (port, pid) while it runs so `ccboard audit` can name the port. The
  identity gate covers every route, health included, so a proxied request without a login
  learns nothing. Server tests use `tokio-tungstenite` and `futures-util` as dev-dependencies
  of `ccboard-serve` only.
- 2026-11-28 · 3.1 · The server embeds `app/dist` when the board was built, else the placeholder
  (`crates/serve/build.rs`, rust-embed's `interpolate-folder-path`). The board keeps keyed slices
  as `{byKey, order, rest}` using a table of where each Rust snapshot holds its entries
  (`app/src/store/slices.ts`); the errors slice now sends `set` (its counts change with every
  entry). `ccboard dump-frames` is hidden; a CLI test fails when `tests/fixtures/frames/mixed.json`
  is stale.
- 2026-11-28 · 3.2 · Pane-scope keys clash only within the panes that handle them (rule 1 reads
  "same scope" per pane); a key event is named like `Ctrl+n`, `Alt+ArrowLeft`, `Y`. The board's
  own UI state (layout, focus, zoom, filters, keys, theme) is a second small Zustand store
  (`store/ui.ts`). Fonts are bundled with `@fontsource/inter` and `@fontsource/jetbrains-mono`
  (new dependencies, OFL). Appendix C's colours do not all reach 4.5:1 (see TODO.md); the test
  lists the ones below and fails if that list changes.
- 2026-11-28 · 3.3 · Following lives in the leaf (`useFollowState`: the paused marker and the
  countdown), the divider in the pane (`useNewDivider`). Keys reach the focused pane as an event
  on its leaf (`usePaneKey`); `follow` goes to every leaf. A frame's counters are a small
  component (`Counters`) so they stay live. `VirtualList` draws every row when the list has no
  measured height (tests, hidden leaves). New dependency from section 4: `@tanstack/react-virtual`.
- 2026-11-28 · audit (3.2) · A leaf's edge is "recent" for 5 s after a delta or live events for
  the slices in its pane's manifest (snapshots and replay do not count), "alert" while the pane's
  optional `alert(state)` is true (commands: an approval prompt or a dangerous command running;
  questions: approval, input or an open question). The unread dot means data arrived since the
  pane was last focused or zoomed. A close with 4403 stops reconnecting (the token is stale).
- 2026-11-28 · audit (3.3) · A selection from another pane scrolls a full view to the turn's
  first entry (`useReveal`); the turn the pane selected itself does not move it. `[` and `]`
  send `select` like a click.
- 2026-11-28 · 3.4 · The to-dos sort (Appendix D "sort") gets the pane key `todo_sort`, default
  `o`: the reference's `s` is the board's `sessions` key here (rule 2 of 3.4).
- 2026-11-28 · audit (2.2) · The hub reads git for a session when its follower starts and after
  a batch with a tool result, at most every 2 s, never during replay or while nothing happens
  (the reference polled every 5 s; this keeps an idle board at 0 % CPU). A commit the user makes
  while Claude is idle shows after Claude's next tool result.
- 2026-11-28 · 3.5 · The notes pane saves through the shell's `BoardApi.send` (`notes_set`), the
  same object the shell gives every pane for copy and history; it never sees the transport. The
  shell asks for the notes and bookmarks when a session arrives. Ctrl+n works inside the editor
  (the board's keys skip text fields).
- 2026-11-28 · 3.5 · (Replaced by the owner's decision below.) The files pane first listed only
  the files Claude touched, without a preview.
- 2026-11-28 · 3.5 · New frames `file_history {sub, path, limit?}` → `file_history {sub, path,
  rows}` (store::search::history, the session's own changes left out) for the history pane, which
  asks through the shell's BoardApi like notes. A row does not open the diff yet: that needs the
  archived session (replay, step 3.6).
- 2026-11-28 · 3.6 · `replay {sub?, session, speed}` points the client's subscription (default
  `main`) at `<app dir>/archive/<session>.jsonl` through its own entry, so each client keeps its
  own pace; the tailer gives out the archived lines at their log times divided by `speed` (0 = at
  once); a replay is never recorded again. Subscribing again returns to the live session.
- 2026-11-28 · 3.7 · Parity (docs/PARITY.md): `all` is replaced by layout presets; `g` by a
  click; `c` (clear) is dropped (panes keep bounded histories); `q` is the desktop app's tray menu;
  `play` and its keys come with phase 5. End follows the focused pane, `f` every pane.
- 2026-11-28 · 3.5 · Owner: the files pane may read the project folder. New frames
  `project_files {sub}` → `project_files {sub, root, paths, truncated}` and `file_read {sub, path}`
  → `file {sub, path, content, note}` (core `project.rs`, port of the reference's `files.py`):
  read-only, inside the session's folder only (links followed and checked), 20,000 files and
  512 KB at most, no binaries. Section 11 and docs/SECURITY.md list it. This replaces the
  earlier "touched files only" line.
- 2026-11-28 · 3.2 · Owner: the text colours below 4.5:1 move to the nearest shade of the same
  hue that reaches it on every surface (Appendix C updated); the contrast test now requires all.
- 2026-11-28 · 3.2 · Owner: layouts follow 9.3's rule (`size` is the first child's share); nothing
  is imported from the previous tool's layouts, so they need no conversion.
- 2026-11-28 · 1.10 · Owner: a session may be named by the start of its id (the 8 characters
  `ccboard sessions` shows) wherever a command takes a session, when exactly one log starts so.
- 2026-11-28 · 4.1 · The desktop app has no project folder, so its window opens
  `/?token=<token>&follow=any`: the board subscribes with `any: true` (the newest live session);
  a browser tab from `ccboard serve` still follows the server's folder. The tray's Sessions item
  shows the window and sets `#sessions`, which opens that screen (no IPC). Recording switches at
  once through `Hub::set_recording` and is saved as the `recording` setting, which the app reads
  at start. Tray icons are coloured dots drawn by `scripts/tray-icons.py` (a ring when not
  running). The window-state and autostart plugins' files are listed in section 11 and
  docs/SECURITY.md.
- 2026-11-29 · owner · additions.md settles what the plan named without saying how
  (selection, zoom, notifications, history on demand, following, bookmarks, tiles, tasks'
  output); it binds like this plan. A click never zooms (3.2 "tap a tile" withdrawn). Other
  devices (7.1) are set aside.
- 2026-11-29 · 4.2 · Notifications are decided in the hub (`protocol/notify.rs`) and shown by
  the app's Shell; `ccboard serve` shows none. A notification is never sent for what the log
  held before the app started, nor during a replay. A danger finding about a call with no
  result yet is held: a permission prompt for that call sends the one approval notification
  ("· a dangerous command"); a call that runs without a prompt sends the finding when its
  result arrives. `notify.finding` covers danger and secret findings (additions.md 2.2's list);
  unverified claims send none (owner, additions.md 9.5). The app skips a notification
  while its window is visible, focused and not minimised. A click brings the app to the front
  (macOS); the Dock's reopen shows a window hidden in the tray. The window's address carries
  `app=1`: links (web pane, Markdown in messages) and exports then go through the `shell` frame
  to the system browser and a save dialog, since the webview opens neither. The save dialog is
  not waited for (the hub's thread must not wait on the main thread), so the board shows
  "saving <name>: choose where", not where it was saved. Markdown links in messages now open
  outside the board in a browser tab too (before, a click replaced the board).
- 2026-11-29 · additions 6 · Owner: the reference's pane menu (`ctrl+p`) and close pane
  (`ctrl+w`) come back; the line in additions.md that dropped them was written without asking.
  Built as `shell/PaneMenu.tsx` over the board with the reference's actions and texts; the
  tree operations are in `layout/tree.ts`. The last pane cannot be closed (the board has no
  quit); a notice points to the menu. Saved layouts load through `layout_get` and are applied
  when the frame arrives (`ui.pendingLayout`); presets apply at once. Before this, no control
  on the board reached the presets or the saved layouts, although PARITY.md said they replaced
  `all`; corrected there. Keyboard resize (`ctrl+alt+arrows`) is left for the owner.

---
- 2026-11-29 · additions 9.1 · Owner: list panes (commands, diffs, messages, turns, errors,
  tests, web, recap, timeline, tasks, todos, files, history) show their full view at every
  size and have no tile (`tile: false` in the manifest); in a 4 × 3 layout every leaf was a
  tile and no keys or scrolling worked. State panes keep their tile. `lib/tileTurn.tsx` and the
  list panes' tiles are gone; additions 1.4 now applies to no pane.
- 2026-11-29 · additions 9.2 · The `calls` and `diffs` slices keep the newest 5,000 entries
  (`MAX_ENTRIES`), and the list panes show all of them; history on demand stays in messages
  only, where the event ring is much smaller. Their snapshot and `remove` deltas carry
  `dropped`; commands and diffs then say "N older entries not shown (the export has
  everything)", and a jump to an older turn says so and leaves the pane where it is. A
  session needs more than 5,000 commands or file changes to lose any.
- 2026-11-29 · additions 9.3 · `Ctrl+Alt+arrows` resize the focused pane by 5 % (the
  reference's `action_resize`): the nearest split above it on that axis moves, kept between
  0.1 and 0.9 and, since review B.5, never below the 120 × 80 px a divider drag keeps; Right and Down grow it, Left and Up shrink it.
  Ignored while zoomed. Fixed keys, like `Alt+arrows`.
- 2026-11-29 · additions 9.5 · Owner: unverified claims do not notify and there is no
  `notify.claim` setting: claims are frequent and not urgent; a banner each time would drown
  the useful ones. They stay in the errors pane and colour its edge.
- 2026-11-30 · 4.3 · The web pane's view id is `page` ("Web page"): `web` is already the
  WebFetch/WebSearch pane. In the desktop app the page is a child webview (Tauri feature
  `unstable`, `Window::add_child`) driven through the `shell` frame's `page` action (show with
  the leaf's rectangle, hide under a menu or screen, close when hidden or gone, back, reload,
  close_all on every new connection), so the board still uses no Tauri IPC; its label is
  `page-<id>`, no capability names it and its pages are remote, so it gets no IPC. In a browser
  tab the page is an iframe (`allow-scripts allow-same-origin`, which is safe only because the
  board's own origin is refused as an address; with `allow-popups` for a page's links that
  open a new tab, `allow-forms` for its search boxes and forms, `allow-presentation` for
  its video in full screen; and no top navigation, so it cannot replace the board; review
  DOC-18). The address is kept in the leaf's `args`
  (PaneProps gained `args` and `setArgs`), so it is saved with the layout. Back in a browser
  tab steps through the addresses typed (a framed page's history is out of reach).
- 2026-11-30 · 5.1 · The games are two panes, `runner` and `snake` (`panes/games/`), with
  their rules in pure `engine.ts` files and drawing on a canvas. The runner keeps the
  reference's 15 steps a second (positions in cells, the same constants); the loop runs on
  `requestAnimationFrame` through `useActiveLoop` and steps the rules at that fixed rate. While
  a game has the focus every key stays in it except Escape, Tab and anything with Ctrl, Alt or
  Cmd (focus moves, the pane menu). Best scores: settings `games.runner.best`,
  `games.snake.best` (the database is open with recording off too, review B.2).
- 2026-11-30 · 5.2 · The plot pane's series: output tokens per turn (`cost.per_turn`), cost and
  duration per turn (`turns`), and context size, which the slices keep only as the current
  value, so the pane samples it per turn while the board is open and says so. The pick is kept
  in the leaf's args. Checked in Chrome on the mixed fixture: the chart draws with axes and the
  hover legend; the runner game held 60 fps (worst frame 18 ms) in the same board.
- 2026-11-30 · 6.1 · Owner: the `toml` crate (1.x, no network) reads `<app dir>/rules.toml`.
  `[[rule]]` tables: `name`, `level` (danger by default, or caution), `reason` (optional), and
  either `pattern` (a regex on the raw command) or `command` + `flags` (the program, every flag
  among its arguments); unknown fields are refused. Followers share one copy, re-read when the
  file's time or size changes (a stat per batch with a command). At the same level a built-in
  rule wins. A file that cannot be used gives no user rules and one message: the errors slice's
  `rules` field (shown like the drift entry) and a warning on stderr from `ccboard serve`. The
  archive's indexer keeps the built-in rules only.
- 2026-11-30 · 6.2 · Owner: ureq 3 with rustls (no default features), in `ccboard-serve` only.
  The hub reads the `webhook_url` setting (http or https; set in the settings screen) and hands
  each notification event to the Shell's new `alert` method, before the `notify.*` settings
  (those turn off the system notifications only). The server wraps the host's Shell in
  `WebhookShell`, which posts from one background thread (5 s each, 64 queued at most, a full
  queue drops) so the hub never waits on the network. `state` is the state the event means
  (needs_approval, needs_input, your_turn), and for a finding Claude's current state; `kind` is
  `danger` or `secret` for a finding, else null.
- 2026-11-30 · 8.1 · User panes: `core/panes.rs` installs a folder as a copy under
  `<app dir>/panes/<id>/` (20 MB at most, no hidden files or links) and keeps what the user
  accepted in `ccboard-install.json` beside it (only what the manifest asked for). The server
  serves `/panes/<id>/<path>` with `default-src 'none'; script-src 'self' 'unsafe-inline';
  style-src 'self' 'unsafe-inline'; img-src 'self' data:; font-src 'self'; connect-src
  <accepted or 'none'>; form-action 'none'; base-uri 'none'; frame-ancestors 'self'`. One
  iframe per pane for both sizes (told its `mode`), `sandbox="allow-scripts"`. The bridge
  (docs/USER_PANES.md) sends a slice's whole current value whenever it changes rather than
  snapshot-then-deltas: simpler for a pane author, and slices are small apart from the
  capped lists. `query` goes to a new `query` frame the hub answers only for a pane whose
  install accepted the database (checked on the board too). A pane's settings are one value
  under `pane:<id>`, 64 KB at most (checked on the board and the server). Checked in Chrome:
  a test pane installed with `ccboard panes install` showed live counts in full and tile mode
  (the iframe kept across the switch), and its `fetch` to example.com was blocked.
- 2026-11-30 · 8.2 · `sdk/pane-sdk` is its own pnpm package (its own lockfile; `make test` and
  `make lint` run it), plain TypeScript with no runtime dependencies, built by `tsc` into one
  ES module a pane copies into its folder (a pane may load only its own files). `render(pane,
  {tile, full}, root)` is plain DOM; React users render from those functions. `ccboard pane
  dev <folder>` (alias of `ccboard panes dev`) starts the server, serves that folder as the
  pane (what it asks for allowed), opens the board with `?pane=<id>` (that pane alone; the
  saved layout is neither read nor overwritten), and polls the folder every 0.4 s: a change
  sends `pane_reload` to every board. Pane files carry `Access-Control-Allow-Origin: *`: a
  sandboxed page has an opaque origin, so its module scripts are cross-origin requests and
  load only with it (the files are the pane's own code). The tutorial's three files are the
  SDK's test files; a test checks the document holds them word for word and runs them.
  Checked in Chrome: `ccboard pane dev` on the tutorial showed the bars per turn, and
  changing the letter in main.js reloaded the pane with the new counts.
- 2026-11-30 · 8.3 · `examples/panes/`: letter-count (the tutorial's files; a test keeps them
  equal), letter-count-sql (the same count with `query` on the `answers` table), clock (an
  active pane that logs its lifecycle and runs its timer only while visible) and plot (id
  `plot-user`: `plot` is the built-in's), drawn as SVG since a pane loads only its own files.
  The SDK is not committed into them: `make examples` builds it and copies it in
  (`pane-sdk.js`, ignored by git). `render` now returns its stop function with `.redraw()`
  for data a pane gets itself (a `query` answer, a timer). The SDK's tests run all four
  against a fake board. Checked in Chrome: all four installed with `ccboard panes install`
  showed live data; the clock zoomed showed mode, visibility and focus changing.

- 2026-11-30 · review · The lead's review (`review.md`) comes before the next plan step while
  its section B has unticked items; `CLAUDE.md` says so. A test never depends on the clock or
  on a file's mtime (a retention test read a copied fixture's mtime and failed a day later).
- 2026-11-30 · phase 9 · Owner: phase 9, "the owner's features", added after using the built
  app: menu bar and help screen, attention (idle reminder, task finished, tray glance, quiet
  hours, loop detector), looking back (search that opens a replay at the turn, the prompt
  library as a search kind, approvals pane, the day heatmap, one-turn export), seeing the work
  (agents pane, open in editor, side-by-side diffs, copy board as text), health (drift shapes,
  config file). Budget alerts, the compaction warning and cost outliers are deferred: the
  owner is on a plan, cost is not a constraint. Rule 13 (help is part of the step) added.
- 2026-11-30 · phase 9 · `chrono` (default features: the machine's own offset through the OS,
  no time-zone database) is added to the core for two things the standard library cannot do:
  the user's local day (the heatmap; the stats stay as the CLI prints them, UTC, until someone
  asks) and the quiet-hours wall clock. Never `chrono-tz`: ccboard runs where the user sits
  and only ever needs that one zone. Every function that uses it takes the offset or the time
  as a parameter, so tests pass an explicit one and never read the machine's zone.
- 2026-11-30 · 9.1 · The menu bar acts through `location.hash` like the tray (no Tauri IPC in
  the board, section 4.1); the hash grammar is `#screen/x`, `#key/id`, `#layout/preset`,
  `#theme/x`, `#density/x`, and since 2026-12-01 `#menu/save_layout` and `#menu/load_layout`,
  which open the pane menu at that step: the saved layouts live in the database and the menu
  is built once, so the menu bar's "Saved layouts…" and "Save layout as…" go through the
  board's own list (owner, 2026-12-01). Alt+arrows at an edge of the board go on in reading
  order, around the board, so one arrow visits every pane; saving a layout under a taken
  name asks twice. Help is Markdown bundled at build time from `docs/help/`, so
  it works offline and the link checker covers it.
- 2026-11-30 · review B.1 · The debug log: `paths::debug_log` installs a `tracing` subscriber
  writing to `<app dir>/debug.log` (appended, no colours, debug level) when `CCBOARD_DEBUG=1`,
  first thing in `ccboard` and the desktop app. `ccboard hook` never opens it (it must stay
  silent and under 50 ms, and runs on every Claude Code event). A pane's error stays in the
  browser's console: sending error text from the board to the server would be a new path for
  session content. Log lines carry ids, paths, counts and error messages, never a frame's
  content, a command or a webhook URL past its host.
- 2026-11-30 · review B.3 · The errors slice is a keyed list capped at 5,000 like calls and
  findings (replaces the 3.1 line "the errors slice now sends `set`"): an entry is keyed by
  its number in the session (entries can share a log line), a new one is one `upsert`, and
  the slice no longer carries `counts` (they could not follow upserts; the board counts the
  entries it holds). `drift` and `rules` still change by `set`.
- 2026-11-30 · review B.4 · Retention runs in the hub: two minutes after its first tick, then
  every hour, while recording is on, `clean_archive` with the `archive_days` and
  `archive_max_mb` settings (PLAN 12's defaults when unset; 0 or less: no limit for that one).
  `Hub::clean_now` does the same at once; no frame yet. With recording off the archive is
  left alone.
- 2026-11-30 · owner · Progress notes (non-final `AssistantText`) belong in the messages pane
  only: the commands pane shows commands, nothing else (Appendix D's commands row amended;
  the reference showed them in both). Additions 1.3's link stays: selecting a command still
  reveals the note before it in messages. Review B.18.
- 2026-11-30 · 9.4 · `shell open_url` accepts an allow-list of editor schemes (`vscode`,
  `vscode-insiders`, `cursor`, `zed`, `jetbrains`) next to `http` and `https`, for "open in
  editor"; nothing else, ever.
- 2026-11-30 · review B.8 · The carry-over hook does not read only the last 1 MB, as the review
  suggested: the task tools (`TaskCreate`, `TaskUpdate`) build the list from every create and
  update, so a tail would lose items. `todo::last_in_log` finds, with two regex scans, the to-do
  tools' calls, the results for those call ids, whole lists (`newTodos`), carried-over text and
  the last line with a time, and feeds only those to an adapter, in log order. Same answer as
  a full reading (tested on every fixture); 6 ms for 20 MB.
- 2026-11-30 · review B.10 · The `shell` frame's `notify` action is gone (Appendix B and
  PROTOCOL.md amended): the board never sent it, and it let any client show any text as a
  notification, against the rule that notifications carry the state and the pane name only.
  Notifications are the hub's alone (`protocol/notify.rs`); `open_url`, `save` and `page` stay.
- 2026-11-30 · review B.15c · The web page pane keeps its webview across the tile/full switch:
  its id lives in the leaf's `args.page`, the tile hides the webview instead of closing it,
  and a close waits one tick so a view of the same leaf mounting in between keeps it. It is
  still closed when the leaf is hidden or gone (PLAN 3.5). `show` is sent at most once per
  animation frame and only when the rectangle moved. The app logs each page op (name, wait
  and time on the main thread) to the debug log, never the address.
- 2026-11-30 · review B.15d · The web page pane opens a YouTube `/embed/<id>` address as its
  watch page (`/watch?v=<id>`, `start` kept as `t`): since 2025 YouTube refuses an embedded
  player opened without a Referer naming the embedding site (error 153), and the pane opens
  pages on their own. 4.3's done-when is now "a YouTube page plays".
- 2026-11-30 · 9.1 · The hash grammar has one more form than the plan lists:
  `#screen/help/<section>` opens help at a heading's anchor, for the Help menu's "Keys"
  item (`#screen/help/keys`). The menu's hashes are listed once, in
  `app/src/shell/menu-actions.json`, read by the Rust test (every item is in it) and the
  TypeScript test (the grammar accepts all of it). Menu items carry no accelerators: the
  board's keys are the user's to change, so the menu shows none.
- 2026-11-30 · 9.3b · Hand approvals were never recorded: `store::settings::record_approval`
  existed (with its table and `ccboard approvals`) but nothing called it. The hub now
  records one when a permission prompt asked about a Bash call and that call's result came
  without a denial, while recording is on and never for a replay. The command is the
  call's own (the index already holds it); the project is the log's `cwd`.
- 2026-11-30 · 9.4a · The agents pane counts subagent calls by when they ran, not by
  `agent_id`: events carry `sidechain` but no agent id, so a sidechain call is counted under
  the agent call whose run (call to result) contains it. Nothing is shown per agent until
  such lines exist (`docs/LOG_FORMAT.md`: not seen in real logs).
- 2026-12-01 · 4.1 · `make build` bundles the .app only (`--bundles app`): the .dmg step's
  `hdiutil detach` fails with "Resource busy" on macOS 27 after the .app is already built,
  and the .dmg belongs to the release build (4.4, release.yml).
- 2026-12-01 · owner · While zoomed, `Alt+arrows` step through the panes in reading order,
  numbered 1 to n and around (right and down forward, left and up back): zoomed there is no
  geometry on screen, and a geometric step skipped panes in the owner's layout. The zoomed
  pane's title row holds the numbered list and zooms the one picked. Un-zoomed, the arrows
  stay geometric, going on in reading order only at an edge. The pane menu's list scrolls inside its box (it spilled over on a
  small screen). Text size: the board handles Cmd+, Cmd- and Cmd+0 itself in the app and
  keeps it as the `ui_scale` setting (CSS `zoom` on the root); the webview's own zoom hotkeys
  are a script that needs Tauri IPC, which the board does not use, so they did nothing. The
  plain ↑ and ↓ (fixed) select the previous and next entry in the focused pane; `j`/`k` were
  the first choice and lasted a day.
- 2026-12-01 · owner · List panes: the turn rule is no longer `position: sticky` inside a
  virtual row (it held for one row and the output ran over it); instead the pane shows a
  turn head above the list for the first row on screen when that row is not the first of its
  turn (commands, diffs, messages). ↑ / ↓ (`next_entry`, `prev_entry`, entries scope; the
  line above: `j` / `k` lasted a day) select the next or previous entry in the focused
  pane like a click. A selection of a turn
  the pane has nothing of lands on the last entry before it; the diffs notice stays. `f` and
  `End` scroll every list to the newest even when the pane already followed. The errors pane
  drops its turn bars: each line says its turn, in log order (sorted by `seq`).
- 2026-12-01 · owner · Errors and tasks can be cleared: `c` (`ack`, pane scope) marks what is
  on screen as seen and hides it; `d` shows the seen ones again; the titles count only what is
  new. Seen ids live in the settings as `ack:<pane>:<session>` (kept across restarts, left
  out of the settings file). The errors pane groups by kind, worst first, log order inside.
  A step with ↑/↓ scrolls just enough to keep the entry in view; a jump from another pane
  still puts it at the top.
- 2026-12-02 · 9.9a · The marking lives in `lib/find.tsx` (a component needs JSX; its test
  is `find.test.tsx`). The leaf hands its filter text to the rows through a context
  (`Needle`), so no pane passes it down by hand. Messages mark inside the Markdown with a
  small rehype plugin of our own (`rehypeMark`; no new dependency). One text marks at most
  1,000 matches (`MARK_CAP`): one letter typed on an expanded 10,000-line output would
  otherwise build tens of thousands of elements per keystroke. A collapsed entry swaps in
  its first matching line and shows "· N matches" only when nothing it shows has a match;
  in diffs that is per file (the file's shown lines), the count on the block's first file.
- 2026-12-02 · 9.9b · `Ctrl+g` for `find_next` because `n` is taken (notes) and F3 needs
  fn on a Mac keyboard; `keyName` now keeps Shift in a letter's chord with Ctrl or Cmd
  ("Ctrl+Shift+g"), as `find_prev` needs (a capital alone and a symbol's Shift are as
  before). The stepping is per pane (a filter is per pane). The match stepped to is the
  n-th mark of its entry's element once drawn, found after render, not a `current` number
  passed through every row's fields: a row marks several fields and its collapsed form
  draws fewer, so only the drawn marks agree with what is seen; an entry that draws fewer
  than n is opened, and when it still has fewer (a field the row never shows) the last
  one is current. Before the first step the box says "12 matches". User panes count
  (`found` in the bridge and the SDK), they do not step. The count-only panes are tasks,
  to-dos, files, recap and web.
- 2026-12-02 · 9.6a · A hook is "ours" when its command ends in ` hook` or ` hook
  --carry-over` **and** the program's file name is `ccboard` (or `ccboard.exe`), so Remove
  never takes out someone else's `… hook` command; `command_for(program)` builds the
  quoted command for `init` and the app alike. `Hook.command` holds the program's path.
- 2026-12-02 · 9.6b · The sidecar is named in `app/src-tauri/tauri.sidecar.json`, merged
  by `make build` (`tauri build --config`) instead of in `tauri.conf.json`: `tauri-build`
  checks that every `externalBin` file exists on every compile, so with it in the main
  config `cargo clippy --workspace`, `cargo test` and `make dev` would fail until a release
  `ccboard` had been built and copied. The app's own executable is `ccboard-app`, so the
  bundled `Contents/MacOS/ccboard` does not collide with it.
- 2026-12-02 · 9.7b · `before` is an optional field, present on the last snapshot chunk
  only (0 when nothing was left out), so older clients and the other chunks are unchanged;
  the recorded frame fixtures gain `"before": 0`. Only the messages pane reads it: the
  commands, diffs and other list panes list from slices, which are sent whole and are not
  cut by the first page, so their "older entries" line stays the slices' own `dropped`;
  the help sentence is under messages only.
- 2026-12-02 · 9.8 · `size` is the leaf's size with its title row (fit takes off
  `TITLE_ROW`, 24 px); block heights are estimates in px per pane (a line, a table row, a
  sparkline's height), not measured from the DOM, so the choice is the same in tests and
  never loops. `fit` stops at the first block that does not fit (a prefix of the priority
  list). A tile always shows "…" (the full view has more); the "…" reaches the frame
  through a context (`ShowsMore`), so `Counters` stays without props. The context pane
  picks its blocks by priority but draws them in its usual order; "skills available"
  comes last. Questions: what waits, the permission detail, past answers.
- 2026-12-02 · 3.2 · Several sessions: the hub reads `<claude dir>/sessions/*.json` once a
  second (as the locator does) and sends a board-wide `live` frame when the list changes, and
  after `welcome` when it is not empty, so the recorded frames and a board with one session
  are unchanged. A row shows a state, a time and a folder name, never what Claude runs. A
  click re-subscribes `main` to that session id (an explicit, sticky subscription); a
  reconnect goes back to the page's live subscription.
- 2026-12-02 · review · A `history` answer in several chunks (a turn with over 1 MB of
  events) lost its later chunks: the board resolved on the first one. `events` frames of
  a history answer carry `more: true` on every chunk but the last (absent otherwise, so
  live events and old boards are unchanged) and the board gathers them. The strip's
  pinned session (3.2) goes back to live when it ends or is the only one left.
- 2026-12-02 · review · Reading the whole codebase for the tester build. `any` (the newest
  session anywhere) followed the newest hook pointer whatever its age; a pointer outlives
  its session (the hook removed, a log deleted), so a log written after both the pointer
  and its transcript wins now. A search pattern with regex characters that is not a valid
  regex ("C++") is searched as the words typed instead of finding nothing. The tailer
  says `more: false` when its log is gone (the follower read on while `more` was set). An
  exported answer's Markdown link keeps only http, https, mailto, relative and anchor
  destinations (`javascript:` became `#`). The history and approvals tables show the
  local day, as the sessions screen does.
- 2026-12-02 · 9.13 · The debug log's switch is a flag file in the app folder, not a
  settings row: the log starts before the database opens, and the `ccboard` command
  shares the folder. The tester's scripts are `.command` files (a double-click opens
  Terminal) in `scripts/tester/`, zipped with the .app by `make tester`; no installer and
  no signing yet (4.4), so TESTER.md says how to open an unsigned app once.
- 2026-12-02 · review ADP-1 · The release profile unwinds on panic (the default; it
  aborted since 0.1), so 1.2's per-line `catch_unwind` holds in the shipped app too: an
  adapter bug costs one line, counted as `adapter-error`. A test keeps `abort` out.
- 2026-12-02 · review FOL-1 · `any` is sticky like a project: the first look takes the
  newest pointer unless a log was born after it and written after its session (else,
  with no pointer, the newest log); after that only a pointer written or a log born
  after the pick takes over. Reworks 6fcd455, whose stale-pointer case still holds.
  The locator takes a test-only `with_birth`: a file's birth cannot be set everywhere.
- 2026-12-02 · review FOL-4 · Pointers whose log is gone and that are a day old are swept by
  the locator, at most hourly, not by the hub's retention clean (that one runs only while
  recording). A pointer to a log not yet written (a new session, `/clear`) stays.
- 2026-12-03 · review STA-3 · The risk watcher's tokenizer departs from ccview's shlex
  (risk.py:197): a newline outside quotes ends a command (none after `|`, `&&`), `#` is a
  comment only at a word's start and only to its line's end, and a backslash-newline joins
  lines. In ccview the first comment hid every later line and a URL's `#v2` cut a pipe.
  The newline is handled in the tokenizer, not by splitting the text first, so a quoted
  multi-line string stays one word.
- 2026-12-03 · review STA-4 · Beyond ccview (risk.py:211-215): `sudo`/`doas`, `env`,
  `nice`, `timeout <n>`, `xargs`, `command`, `exec`, `nohup` and `time` are prefixes whose
  options with a value are skipped with it (`sudo -u root rm` is `rm`); a shell's `-c`
  command and `eval`'s words are classified again, two levels deep at most; `$HOME` and
  `${HOME}` count as `~` for `rm` and writes outside the project.
- 2026-12-03 · review STO-13 · The day view and a day's sessions list use one UTC offset,
  the machine's now, for every day of the year: a session at 23:30 local in the other
  half of a daylight-saving year can land on the day before or after. Kept so a clicked
  day and its list (`sessions` with `day`, PRO-8) always agree; an offset per timestamp
  would have to change both together. The day view takes the sessions that started in
  its window (not the ones updated in it).
- 2026-12-03 · review SYS-21 · `ccboard-serve` turns on tokio's `signal` feature (tokio is
  already in section 4; the feature adds `signal-hook-registry`), so `ccboard serve` stops
  cleanly on Ctrl+C or SIGTERM: `tailscale serve` is stopped and server.json removed. The
  core is unchanged and still has no network or signal code.
- 2026-12-03 · 9.7 · The two programs (`ccboard`, `ccboard-app`) run on mimalloc, with
  its defaults, and the first-subscription budget is 250 MB above idle, not 150. Measured
  on the 228 MB log after the three fixes of the day (the `calls` slice cuts its lines,
  the catch-up streams the log, the greeting serializes as it goes): the live heap peaks
  at 112 MB, and with the system allocator RSS still grows by 337 MB, because macOS's
  malloc keeps what 30,000 parsed lines used and fragments it; mimalloc, back to back on
  the same machine, grows by 187 MB and is not slower (first page 1.83 s against 1.91,
  replay 1.79 against 1.91). 250 leaves room for the 30 MB the runs vary by; 150 would
  need a smaller ring or the first page cut further, which lose data. A `#[global_allocator]`
  is a program's choice, so the core, a library, has none; the bench test declares the
  same one so it measures what the programs see. An earlier comparison of mimalloc
  against a figure from the morning (a different machine state) wrongly read it as 70 %
  slower; only back-to-back runs count.
- 2026-12-03 · deps · `rusqlite` 0.43 (was 0.37, section 4 says 0.3x): the bundled SQLite
  before `libsqlite3-sys` 0.39 has RUSTSEC-2026-0459. Feature `fallible_uint` keeps `u64`
  binding as 0.37 had it (an error above `i64::MAX`); `query_readonly` takes `&mut
  Connection` because the progress handler now needs it.
- 2026-12-03 · 7.3 · The core keeps, compares and sends paths with `/` on every system:
  `paths::slash` turns `\` into `/` and drops `\\?\` on Windows only (elsewhere `\` can be
  in a name), applied where paths come in: `normalize` (files, diffs, git), the project's
  file list and the session's `cwd`. The board strips `cwd + "/"`, and a log's `C:\...`
  never matched git's `C:/...` before. The tailer tells a replaced log on Windows by its
  file index through `winapi-util` (Windows only; already in the tree via notify, walkdir,
  same-file); creation time cannot, NTFS hands it to a file made under a just-freed name.
  `make test` runs with `--no-fail-fast` so one CI run lists every Windows failure.
  `paths::canonical` is `canonicalize` without Windows' `\\?\`: the locator resolved the
  project to `\\?\C:\...`, which never matches the log folder Claude Code names from
  `C:\...` (the tests hid it by using `\\?\` folders too).
- 2026-12-04 · 9.9a · Review BRD-5: `occurrences` no longer counts overlapping matches
  ("aaaa" holds "aa" twice, not three times). The marks never overlapped, so the counter
  said more than it showed and a step could land twice on the same mark.
- 2026-12-04 · 9.9b · Review BRD-16: since 9.9b a key's name includes Shift with Ctrl
  ("Ctrl+Shift+y"); before, Ctrl+Shift+Y was named "Ctrl+y". A key captured that way in
  the keys editor no longer fires and has to be captured again. It is not converted on
  load: a saved "Ctrl+y" may as well be Ctrl+y itself.
- 2026-12-04 · 12 · Review BRD-25, DOC-11: `max_entries` (2,000 per pane) is withdrawn:
  nothing read it. A list pane shows what its slice keeps (5,000 entries, additions 9.2)
  and the board's first page is 2,000 events (9.7b); `maxEntries` left the pane manifest.
  Section 12 lists the settings the code has: the fonts, `ui_scale`, the games' scores,
  `ack:*` and `pane:*`.
- 2026-12-04 · 9 · The board's fonts (e46566d) are two settings, `font_sans` and
  `font_mono`: CSS font-family lists set as `--font-sans` and `--font-mono`, empty for the
  bundled Inter and JetBrains Mono. A bare name (a font installed on the Mac) is quoted
  and the bundled font follows it, so a name that is not installed falls back; they travel
  in the settings file.
- 2026-12-04 · 3.6 · At startup the board draws no pane until the saved layout ("last")
  has come or the server said there is none; with no answer, the default after 2 s
  (`LAYOUT_WAIT_MS`). Before, the default layout's panes subscribed and drew for nothing,
  then gave way to the saved one (the owner, 2026-12-03). The wait is the app's
  (main.tsx sets `layoutWait`); a dev pane does not wait.
- 2026-12-04 · 4 · Review DOC-12: `highlight.js` (section 4, code colours for commands
  and file previews) was never added. Commands, outputs and previews are plain text, and
  diff lines are coloured by kind (added, removed, context), not by syntax. A later step
  may add it; until then nothing loads it.
- 2026-12-04 · additions 5 · Review DOC-15: the `marks` frames carry a bookmark's log
  line as `line` (`[{turn, line, label}]`, `MarkWire` in frames.rs, PROTOCOL.md), not
  `seq` as additions.md 5 writes it: the same number (Appendix A's `seq` is the log line),
  named as the store keeps it. Plain turn numbers are still accepted.
- 2026-12-04 · 9.2b · Review DOC-17: 9.2b's test runs `mixed.jsonl` (two tasks that
  completed) and `web.jsonl` (one that failed) through the notifier
  (`a_background_task_that_ends_notifies_once`), not `tasks.jsonl` as the step says: those
  two hold a finished and a failed task. The step's text is left as written, this line
  says what the test uses.
- 2026-12-04 · 0.2 · Work happens on a `dev` branch; `main` changes only through a pull
  request from it (the owner: a three-system run on every push was too many). `ci.yml`
  and `bench.yml` run on pull requests to `main`, not on push (a push to `main` is a
  merged pull request, already checked); a commit that only changes documents (outside
  docs/help/) or `.claude/` starts no run. 0.2's "a push is green on three OSes" is met by
  the pull requests' runs (#18, #19).
- 2026-12-04 · 0.2 · Done: CI green on the three systems on the pull requests from `dev`;
  the test tags `v0.1.0-test1` and `-test2` (draft releases, deleted after) built the four
  packages with `tauri-action` v1: the `.dmg` for Apple silicon only (`macos-latest` is
  arm64; an Intel build would add an `x86_64` runner to the matrix), `.AppImage` and
  `.deb` on ubuntu-22.04, `.msi` on Windows. The first tag's macOS build failed because the
  workflow set the Apple signing variables to "" when the secrets are absent, and Tauri
  signs whenever `APPLE_CERTIFICATE` is set: the signing step is now gated on the secrets.
- 2026-12-05 · additions 5 · Review PAN-27: `marks_set` carries `session`, the session the
  bookmarks were made in, as `notes_set` does since PAN-1; unless `sub` follows it, the
  reply is `error` `wrong_session` and nothing is saved (the list replaces every bookmark,
  so a stale one would wipe the session's own). The board empties its bookmarks on a
  session switch and `b` waits for the new session's `marks` answer ("bookmarks are still
  loading"), for the same reason. No compatibility default: the board and the server ship
  together.
- 2026-12-05 · 6 · Review STO-18: the `secret-assignment` rule (a port of the reference's
  `redact.py`) also matches after a single `+` or `-` and spaces at a line's start, so an
  assignment on a rendered diff's added or removed line is redacted by the whole-text pass
  too. The secrets watcher shares the rule: it now also names a secret on such a line in a
  command's output (`git diff`). A difference from the reference, which kept the plain
  line-start anchor.
- 2026-12-05 · 4.4 · Smaller packages (owner): the board ships its fonts as woff2 only
  (a Vite plugin drops Fontsource's `.woff` fallbacks, which no engine the board runs in
  reads), and Tauri's `frontendDist` is the server's one-page placeholder
  (`crates/serve/board`): the window loads the board from the local server, so the copy
  Tauri embedded was never shown. Measured on release builds: `ccboard` 9.94 → 9.64 MB,
  `ccboard-app` 15.69 → 14.68 MB. Not done: `rust-embed`'s compression (17 more crates,
  `zstd-sys` among them, and it needs a relative folder where build.rs picks one). Also
  measured, for one binary instead of two: the app binary starts in 10.5 ms, `ccboard`
  in 8.6 ms and the hook's own work is 0.6 ms, so the hook from the app binary would take
  about 11 ms of its 50 ms budget.
- 2026-12-05 · follow FLW-1 · The hook is registered for `SessionEnd` too, which writes
  `sessions/<id>.ended` (the time), never inside the pointer. Notification and Stop write
  a pointer marked `"late": true` only when the session has none, and never rewrite one:
  a pointer's mtime is read as its session's start. `registered()` names the events that
  have none of ours, so an install from before is offered Update hook….
- 2026-12-05 · follow FLW-3 · Replaces review FOL-1's "after that" when Claude Code writes
  live files (`<claude dir>/sessions/` was seen with at least one): `any`'s first look
  takes the running session most recently active (a live pid and no ended mark newer than
  its start; its log's last write or its status change, whichever is later; its log from
  its pointer when it has one, else its folder's `<id>.jsonl`), and after that `any`
  stays on its pick: moving to another session is the window's choice (FLW-4, FLW-5).
  With none running, FOL-1's first look, an ended session only when nothing else is
  there. Without live files ever seen, FOL-1's rule after the pick holds unchanged, a
  `late` pointer counting from its log's birth. 4.1's "the newest live session" now means
  the running one.
- 2026-12-05 · 4.4 · `make build` builds the board once (owner's note 2): tauri.sidecar.json,
  which only `make build` and release.yml merge in, empties Tauri's `beforeBuildCommand`;
  both build the board themselves first. A new `.cargo/config.toml` sets
  `MACOSX_DEPLOYMENT_TARGET` to tauri.conf.json's `minimumSystemVersion` (10.13, now
  written there) for every cargo run: Tauri passes it, `cargo build -p ccboard` did not,
  and the C build scripts of ring, libsqlite3-sys, libmimalloc-sys and objc2 rerun when it
  changes, so each of the two cargo runs rebuilt what the other had built. Measured on the
  owner's Mac, no source change: 7 min before, 4 min 50 s after, the rest being the two
  fat-LTO links.

## Appendix A — events

Every event has `turn: u32` (from 1), `seq: u64` (log line number), `ts` (UTC),
`sidechain: bool`, and on the wire a `kind` equal to the variant name. A variant's own
kind field is written `<variant>_kind` on the wire (`notice_kind`, `context_kind`,
`background_kind`, `finding_kind`) so it cannot clash with that `kind` (Decisions 1.1,
1.2; review ADP-12). Port the fields from `ref:src/ccview/model.py`; the minimum is:

| kind | fields |
|---|---|
| `UserPrompt` | `text`, `queued: bool`, `images: u32` |
| `AssistantText` | `text`, `final: bool` (an answer, not a progress note), `is_error: bool`, `model: String` |
| `Thinking` | `text` (only when non-empty) |
| `ToolCall` | `id`, `name`, `input: Value`, `summary: String`, `caller: Option<String>` |
| `ToolResult` | `tool_use_id`, `content: String`, `is_error: bool`, `error_kind: ExitCode\|Denied\|BadCall\|Other\|None`, `benign_nonzero: Option<String>`, `data: Map` (the `DATA_KEYS` subset), `duration_ms: Option<u64>`, `spilled_path: Option<PathBuf>` |
| `TodoUpdate` | `items: Vec<TodoItem{id, subject, status, priority, active_form}>`, `source: TodoWrite\|Tasks` |
| `BackgroundStart` | `task_id`, `background_kind: Bash\|Monitor\|Agent`, `command`, `output_path: Option<PathBuf>` |
| `BackgroundEvent` | `task_id`, `tool_use_id?`, `status`, `text` |
| `Usage` | `input`, `output`, `cache_read`, `cache_create`, `model` |
| `CostState` | `total_usd: f64`, `lines_added`, `lines_removed`, `model_usage: Map` |
| `ContextInfo` | `context_kind: Model\|Mode\|Permission\|Skills\|SkillUsed\|Mcp\|Instructions\|Agents\|Environment`, `text` |
| `Notice` | `notice_kind: String`, one of `command` (a slash command or `! cmd`), `command_output`, `task_notification`, `system_reminder`, `subagent_prompt` (a sidechain user line), `interrupt` (a user line), `interrupted` (a second result), `compact_summary`, `turn_duration`; `text` |
| `Compaction` | `trigger`, `pre_tokens`, `post_tokens` |
| `Finding` | `finding_kind: Danger\|Secret\|Claim\|Loop` (`Loop` from phase 9), `level: Danger\|Caution`, `text`, `detail`, `call_id: Option<String>` |

`SessionMeta` (from `Adapter::meta()`, not an event): `session_id`, `project`, `cwd`,
`title`, `claude_version`, `started`, `turns`, `git_branch`.

---

## Appendix B — frames

The frames, their fields and the HTTP routes are in [docs/PROTOCOL.md](docs/PROTOCOL.md),
the one list kept current: a test (`the_protocol_document_names_every_field`,
crates/core/tests/frames.rs) checks that it names every frame type and every field
`crates/core/src/protocol/frames.rs` has. This appendix held a copy, which fell behind
the code (review DOC-14); it is not repeated here.

---

## Appendix C — colours and type

CSS custom properties on `:root`; the light column under `[data-theme="light"]`.

| token | meaning | dark | light |
|---|---|---|---|
| `--state-working` | working | `#4C8DFF` | `#1F5FD6` |
| `--state-yours` | your turn | `#3DD68C` | `#177C4A` |
| `--state-approval` | needs approval | `#FF5C5C` | `#D02B2B` |
| `--state-input` | needs input | `#FFB64C` | `#9B5E00` |
| `--state-idle` | not running | `#838892` | `#696E78` |
| `--find-danger` | dangerous command | same as approval | |
| `--find-caution` | caution | same as input | |
| `--find-secret` | secret seen | `#B388FF` | `#6E3FD6` |
| `--find-claim` | unverified claim | `#FF8F4C` | `#B24F1A` |
| `--accent` | active edge, focus ring, links | `#39C5CF` | `#0D7981` |
| `--bg` / `--panel` / `--panel-2` / `--border` | surfaces | `#0E1116` / `#151A21` / `#1B2129` / `#2A313B` | `#F6F7F9` / `#FFFFFF` / `#EEF1F5` / `#D5DAE1` |
| `--fg` / `--fg-muted` / `--fg-dim` | text | `#E6E9EF` / `#A7AEBA` / `#818996` | `#14181E` / `#4C5563` / `#656D78` |
| `--diff-add` / `--diff-del` | diff line backgrounds | `#16351F` / `#3D1A1E` | `#E3F6E8` / `#FBE4E6` |

Fonts: `--font-mono` (JetBrains Mono, bundled), `--font-sans` (Inter, bundled). Sizes:
`--fs-body: 13px`, `--fs-tile: 16px`, `--fs-strip: 28px`. A unit test checks that every
text colour on every surface has contrast of at least 4.5:1.

---

## Appendix D — panes: tile and full view

The full view follows the reference pane (`ref:src/ccview/ui/<name>.py` and the row in
`ref:README.md` "Single views"). The tile is new. Keep the tile to the lines listed.
List panes have no tile (additions.md 9.1): they show the full view at any size.

| pane | tile (3–8 lines, no scrolling) | full view |
|---|---|---|
| commands | none (full view at any size) | every command: first 3 lines, last 5 of output, status, duration, risk mark; expand; failures only (progress notes are in messages only; owner, 2026-11-30) |
| questions | the first open question and its option count, or "Nothing waiting" | every question with options; the permission prompt and its detail; past answers |
| messages | none (full view at any size) | prompts and answers as Markdown; progress notes toggle |
| diffs | none (full view at any size) | unified diffs per file, colour by line, running state, `userModified` mark |
| turns | none (full view at any size) | one line per turn; bookmarks starred; click selects |
| todos | none (full view at any size) | the checklist; finished toggle; sort |
| recap | none (full view at any size) | one card per turn |
| errors | none (full view at any size) | everything that needed the user; the "log format" drift entry |
| files | none (full view at any size) | tree with marks; preview; changes view; versions list; copy `@path` |
| cost | total cost; context gauge with forecast | per-model table; tokens per turn sparkline; API vs wall time; lines added/removed |
| tests | none (full view at any size) | failing test names; per-run detail |
| tasks | none (full view at any size) | all tasks; output live; finished and failed toggles |
| web | none (full view at any size) | every fetch and search with links |
| git | branch; uncommitted count (Claude-changed marked); commits this session | file list; commits |
| timeline | none (full view at any size) | one bar per turn: thinking, tool time by kind, gap |
| context | model, mode, MCP count, skills used | full lists |
| system | CPU and memory gauges; Claude's CPU and RSS | per core, swap, load, sparklines |
| notes | the last entry's first line; bookmark count | editor; timestamped entries; bookmarks |
| history | none (full view at any size) | table; a row opens the diff |
| plot | the series' current value and a sparkline | full chart with axes and hover |
| runner, snake | name, high score, "play while you wait" when working | the game (zoomed) |
| web pane | page title, "pinned"; unloaded while hidden | the page |
