# ccboard — the specification

A desktop monitor for Claude Code sessions, built with Rust and Tauri.
Written 2026-11-26 by the lead as `PLAN.md`; split on 2026-12-07 into this file (how the
product works), [DECISIONS.md](DECISIONS.md) (section 18), and the steps of section 14:
done in [archive/phases.md](archive/phases.md), open in [plans/steps.md](plans/steps.md).
Section numbers and appendix letters are unchanged, so "PLAN 3.3" or "PLAN Appendix D" in
code and older documents means the same place here. `additions.md` is Appendix E.

This document is the specification. It is written for an engineer who codes well but
has not seen this project before. Read it top to bottom once before writing any code.
What is open, and in which order, is in [TODO.md](../TODO.md).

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
  While a running session is not the one on the board, one row per running session, the
  oldest on the left, each once it has a conversation (a log: `claude --resume`'s picker never
  gets one, note 34); clicking a row puts that session on the board. A session that ends
  keeps its row, marked ended, until closed with × (owner's note 24). A restart reopens on
  the session shown last while it runs. One tab can be pinned (📌 before the project,
  and on its tab): after `follow.return_seconds` (60) on another tab with no click, key or
  scroll on the board, the window goes back to it (not during a replay or with a screen
  open), the strip counting down ("📌 back to <project> in 45 s"; a click opens a pop-up:
  the return on or off, the seconds, Go back now); "follow newest" (`F`) shows the running session started last and unpins; × on
  the pinned tab unpins; a restart opens on the pinned session while it runs. "Back to live" returns
  to the session shown before the replay. When
  the session on the board ends, the strip says "This session ended · go to <project> ·
  stay" (the running session most recently active), or "This session ended" alone. What the
  window does by itself on a new session or an end is two settings (section 12, FLW-5): a
  new session asks "New session in <project> · Switch · Stay" by default; a `/clear` or
  `claude` again in the same folder is followed at once.
- **The panes** fill the rest in a fixed layout of splits. Each pane has a frame: a
  3 px coloured edge on the left and a title row with the pane's name and its own
  counters. The edge is neutral when quiet, accent-coloured when something arrived in
  the last 5 s, red when the pane holds a danger finding or something that needs the
  user. An alarm (a finding, an approval prompt) pulses the edge three times. Nothing
  ever moves or rearranges by itself.
- **Tile or full view.** List panes always show their list (their full view, at any
  size; Appendix E.9.1). State panes (cost, context, system, git, questions, notes)
  show a tile when their leaf is small (below the pane's declared threshold) and their
  full view when it is large. The user does not choose; the size does.
- **Zoom.** Press `z` or double-click a title row: that pane fills the board as a full
  view. A click never zooms: it selects (Appendix E.1). Press `Esc` or `z`: back, with the board exactly as it was. The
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
  catching up in 20 s · click or press f". It catches up after 20 s without
  interaction, on `End` or `f`, on a click on the marker, or when scrolled to the
  bottom. Entries that arrive while paused start under a thin "── new ──" divider.
- **History.** A list pane shows what its slice keeps, the newest 5,000 entries
  (Appendix E.9.2; the board's first page holds the newest 2,000 events, 9.7b). Selecting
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
| `catch_up` | `f` | catch up: every paused pane back to the latest | board |
| `follow_newest` | `F` | follow the newest session, and unpin (owner, 2026-12-09) | board |
| `filter` | `/` | filter box in the focused pane | board |
| `copy` / `copy_more` | `y` / `Y` | copy the entry / its output or diff | board |
| `mark` / `next_mark` | `b` / `B` | bookmark / next bookmark | board |
| `export` | `e` | export dialog | board |
| `settings` | `,` | settings screen | board |
| `sessions` | `s` | sessions screen | board |
| `pane_menu` | `Ctrl+p` | pane menu: add, change, move, close, zoom, layouts (Appendix E.6) | board |
| `close_pane` | `Ctrl+w` | close the focused pane (Appendix E.6) | board |
| `focus_left/right/up/down` | `Alt+arrows` | move focus between panes | board (fixed) |
| `resize_left/right/up/down` | `Ctrl+Alt+arrows` | the focused pane shrinks (left, up) or grows (right, down) by 5 % (Appendix E.9.3) | board (fixed) |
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
  active pane: unloaded when hidden. It never receives session data. **Turned off by the
  owner on 2026-12-08** (Decisions log): built and tested, not offered in the pane menu; a
  saved layout that has it shows a notice in its place.

### 3.6 Other screens
- **Settings** (`,`): theme (system, dark, light), density (comfortable, compact),
  follow-again seconds (20), notifications on/off per event, launch at login, recording
  on/off, archive retention (days, MB), keys, the Tailscale option (phase 7).
- **Sessions** (`s`): a table of archived sessions (date, project, title, turns, cost,
  size) with a search box. Opening one shows it on the board, read-only, replayed at
  a chosen speed. A "back to live" button returns to the live session. A session still
  running is marked and opens live instead (**Follow**, which locks the window onto it);
  **Replay** is there for every row.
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
  Layouts, Catch up (every pane), Follow newest session, Theme, Density), Window (the system's), Help (ccboard Help, Keys,
  Open data folder, Open debug log, Install hook… — step 9.6, optional; Check for
  updates…, which opens the releases page in the browser: ccboard itself asks nothing). Every item does
  what the key does.

### 3.7 Tray and notifications (desktop app only)
- The tray icon shows the state with one of five icons: working, your turn, needs
  approval, needs input, not running. Its menu: Open board, Sessions, Recording on/off,
  Launch at login, Quit.
- Closing the window keeps the app in the tray. Clicking the icon reopens the window.
- Notifications (each one can be turned off): Claude needs your approval; Claude asks
  a question; Claude finished (your turn); a finding (danger, secret). Unverified claims do
  not notify (Appendix E.9.5): they stay in the errors pane and colour its edge.
  The text is the state and the pane name, **never the content** of the session.
  Clicking a notification brings the board to the front on that session (Appendix E.2.2).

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
    SPEC.md                   this file: how the product works (with Appendix E, once additions.md)
    DECISIONS.md              the decisions log (section 18), append-only
    help/                     the help screen's pages (bundled into the board)
    plans/                    live plans for open work: steps.md (open steps), next.md, …
    archive/                  finished records, frozen: phases.md (steps done), review.md,
                              PARITY.md, the reviews of 2026-12-02 and 2026-12-05
  scripts/                    check-links.mjs (lint), tray-icons.py, tester/ (the tester kit)
  tests/fixtures/             copied from ref:tests/fixtures (scrubbed), new ones added here
  .github/workflows/          ci.yml, bench.yml (pull requests to main), release.yml (tags)
  Makefile                    dev, test, lint, fmt, build, measure, bench, examples, tester
  CLAUDE.md                   notes for Claude Code sessions here, and the map of the documents
  TODO.md                     open work and its status: the only place with checkboxes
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
  tile?: false;                    // list panes: no tile, the full view at any size (Appendix E.9.1)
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
| `follow.on_new_session` | `ask` | `switch`, `ask`, `stay`: another session starts while the window shows one (FLW-5) |
| `follow.on_session_end` | `ask` | `switch`, `ask`, `stay`: the session on the board ends while another runs (FLW-5) |
| `follow.return` | on | come back to the pinned tab at all (the pin's pop-up, and here) |
| `follow.return_seconds` | 60 | back to the pinned tab after this long elsewhere with no click, key or scroll |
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
2. **Update `TODO.md`** in the same commit: tick or remove the step's line. It is the only
   place with status; other documents carry none.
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

Moved 2026-12-07: the steps done are in [archive/phases.md](archive/phases.md), the steps
open in [plans/steps.md](plans/steps.md), and their status in [TODO.md](../TODO.md).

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

Moved 2026-12-07 to [DECISIONS.md](DECISIONS.md).

---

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
| `Notice` | `notice_kind: String`, one of `command` (a slash command or `! cmd`), `command_output`, `task_notification`, `system_reminder`, `subagent_prompt` (a sidechain user line), `interrupt` (a user line), `interrupted` (a second result), `compact_summary`, `turn_duration`, `server_tool` (a tool the API runs itself, its name as `text`; owner's note 5); `text` |
| `Compaction` | `trigger`, `pre_tokens`, `post_tokens` |
| `Finding` | `finding_kind: Danger\|Secret\|Claim\|Loop` (`Loop` from phase 9), `level: Danger\|Caution`, `text`, `detail`, `call_id: Option<String>` |

`SessionMeta` (from `Adapter::meta()`, not an event): `session_id`, `project`, `cwd`,
`title`, `claude_version`, `started`, `turns`, `git_branch`.

---

## Appendix B — frames

The frames, their fields and the HTTP routes are in [docs/PROTOCOL.md](PROTOCOL.md),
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
List panes have no tile (Appendix E.9.1): they show the full view at any size.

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

---

## Appendix E — additions

Until 2026-12-07 this was `additions.md`: written 2026-11-28 after reading the reference, to
answer the engineer's questions and fill in behaviour the rest of this document names without
saying how; the owner accepted its open points on 2026-11-29. "Reference" marks behaviour
taken from the former tool, "owner" what the owner decided. **Where it and sections 1–17
disagree, this appendix wins.** In code and older documents, "additions N.M" (or
"additions.md N.M") means E.N.M here.


### E.1 Click, selection and zoom

#### E.1.1 What a click does (reference, confirmed by the owner)

A click never zooms. Zoom is `z` or a double-click on the pane's **title row**, nothing
else. The "tap a tile" wording in PLAN 3.2 and the "tap on a tile zooms" in 7.1 came from
the reference's iPad monitor (its tiles were not interactive); they are withdrawn. The
engineer's proposal of 2026-11-28 is accepted on all four points:

1. A click on an entry, in a **tile or a full view**, selects it. It never zooms.
2. Every other pane shows what it has for that selection (table in 1.3).
3. Tiles follow the selection too (1.4).
4. The finer jumps of the reference (1.3: answer → the commands before it, command → the
   note before it).

#### E.1.2 What a selection is (reference `nav.Jump`, PLAN Appendix B `select`)

A selection is `{turn, call?, file?}`; the reference calls it a jump `{turn, line, src}`.
The reference's `line` (the clicked entry's log line) is our `seq`; add it to the `select`
frame and to `Selection` as `seq?` so panes can find "the entry at or before the click".
The reference's `src` (which pane it was clicked in) decides the finer jumps; carry it as
`origin` (already in the frame).

How a selection is made (reference `Linked.on_click`, `TurnRule`, `app.jump_from`):
- **single click** on an entry: pause that pane, focus the entry, flash it for 1.5 s, then
  select `{turn, seq, call?, file?, origin: this pane}`;
- **`g`** on the focused entry: the same, from the keyboard;
- **double-click or Enter**: expand or collapse the entry (not a selection);
- a click on a **turn bar** ("turn 7 · prompt…") or a line in the turns pane: select the
  turn with no `seq` ("the start of the turn");
- **`[` / `]`**: previous / next turn from the current selection. With no selection yet,
  `[` goes to the last turn and `]` stays on the last turn (reference
  `action_step_turn`: `cur = current or (last + 1 if step < 0 else last)`), clamped to
  `1..turns`;
- **`B`**: the first bookmark after the selected turn, wrapping to the first bookmark;
  with no selection, the first bookmark. The selection carries the bookmark's `seq`.

A selection with a turn the session does not have shows the notice "turn N is not in this
session" (reference `_apply_jump`).

The selection is sent to the server and broadcast to the other clients (already so).

#### E.1.3 What each pane does with a selection made elsewhere (reference `goto`)

General rule (`EventPane.goto`): show the **last entry of that turn at or before `seq`**
that the pane accepts, scrolled into view and flashed for 1.5 s; with no `seq`, or when the
selection came from the turns pane, the **start of the turn** (its turn bar). If nothing of
that turn is on screen and the pane is a timeline pane, load the turn's history
(section 3) and try again. The pane pauses (section 4). The pane that made the selection
does not move.

| pane | on a selection from another pane |
|---|---|
| commands | the last call at or before `seq` in that turn. From **messages**: only tool calls count (the command the answer or note talks about came before it), not notes. Highlights that call; the selected call itself if `call` names it. |
| messages | the last prompt, answer or note at or before `seq`. From **commands**: the progress note just before the command, revealed even while notes are hidden (`n` off); it stays revealed until the pane rebuilds. |
| turns | highlights that turn's line (`-current` stays until the next selection); scrolls to it. |
| diffs | the last change at or before `seq`; with `file`, every change of that file is highlighted and the last one scrolled to. A turn without file changes: the notice "no file changes in turn N" and no scroll. |
| files | selects the file the clicked entry was about (reference: `touches.by_seq[seq]`), so the preview and the history pane follow. No scroll otherwise. |
| recap | the turn's card. |
| timeline | the turn's bar. |
| errors, web, tests | the general rule (their entries are linked by `seq`). |
| tasks | the task the clicked line started or ended is scrolled to and flashed (shown even if `d`/`x` hide it); otherwise every task that was running during that turn is flashed. Never scrolls for a turn-only selection. |
| todos | flashes the items whose status last changed in that turn. Never scrolls. |
| questions, cost, context, git, system, notes, history, plot, games | ignore selections (the reference returns `True`: "always on screen"). History follows the **file** selection instead (reference `select_file`: the files pane publishes the path; history reloads). |

Reverse links the reference also has:
- files pane: `g` / Enter on a file selects its last change (`{turn: last_turn, seq:
  last_seq, file}`) in every other pane. **Owner (2026-11-28): a single click does this
  too**, and a double-click copies the full path (`Y` likewise, `y` copies `@path`).
- history pane: Enter on a row shows that change's diff **inline, under the list**, read
  from that session's archived log (reference `show_diff`; "the session's log is gone; only
  the index remembers this change" when it is not there). It is not a replay and not a
  jump: `nav` is per session.
- diffs pane: a click on a change selects `{turn, seq, call, file}`, so the files pane
  selects the file and commands highlights the call.

#### E.1.4 Tiles and the selection (new; owner accepted 2026-11-29)

- A tile shows its newest entries while following. While a selection is live (section 4:
  until the pane follows again), a tile shows the selected turn instead: commands shows
  that turn's commands, messages its prompt and answer, diffs its files, turns puts that
  turn in the middle, recap that card, timeline that bar; whole-state tiles (todos, cost,
  questions, context, git, system) do not change. The tile is marked "turn N · f for live".
- A click on an entry in a tile selects it, like in the full view (1.1).
- The reference's iPad tiles marked the current turn's entries with a `target` class; do
  the same (the highlight the full view uses).

#### E.1.5 Zoom (reference `Workspace.toggle_zoom`, `zoom_pane`)

- `z` zooms the **focused** pane; `z` or Escape comes back. Double-click on a title row
  zooms that pane. Nothing else zooms.
- Zoom hides the other branches of the tree; it does not rebuild anything, so scroll
  positions, expanded entries and filters survive in every pane, and the hidden panes keep
  receiving data.
- The zoomed pane keeps the focus. The reference showed a 2 s toast "zoomed · z shows
  every pane" / "every pane"; the strip's notice area does that here (section 6).

---

### E.2 Notifications (step 4.2)

#### E.2.1 What the reference does

The reference has no desktop notifications and no click handling. It has:
- a **terminal bell when Claude stops working** (`--bell`, or `{"bell": true}` on a leaf;
  one bell per stop per process, however many panes ask), rung in `_tick` when the live
  state goes from `working` to anything else;
- a **risk bell**: once per call id when a *danger*-level command's permission prompt
  opens (the follower's `awaiting your approval` finding), whatever `--bell` says;
  `--no-risk-bell` / `{"risk_bell": false}` turns it off. It rings during a replay too
  (the finding is only made while a prompt is open);
- the iPad monitor's Web Push step (reference PLAN 3.5) was planned and **never built**;
- Claude Code's own `Notification` hook event (fires when Claude needs permission or
  input): the reference's hook only touches the wake file on it, so views re-read the
  status at once. Nothing is shown to the user by the hook.

So "clicking a notification opens the board on that session and turn" (PLAN 3.7) is this
plan's own requirement; there is nothing to port.

#### E.2.2 Decision (owner accepted 2026-11-29: option (a), refined)

- Use `tauri-plugin-notification` as the plan says. A click on a notification brings the
  app to the front (macOS does this for the app that posted it); the app also shows the
  window if it was hidden in the tray. No turn is passed, because the plugin cannot report
  clicks on desktop.
- This loses nothing in practice: all four notifications (needs approval, a question,
  finished, a finding) are about the **newest** turn at the moment they fire, and the board
  shows the live session, so the board *is* on that session and turn. If the user opens
  the app much later, the newest turn has moved on; the recap pane, the errors pane and
  `B` (bookmarks) cover looking back. Write this in the Decisions log and change 3.7's
  sentence to "clicking a notification brings the board to the front on that session".
- Which window: the app follows the newest live session (`follow=any`, step 4.1), so
  "that session" is the one the notification was about unless another session started in
  between; then the strip's session rows (PLAN 3.2) let the user switch.
- Map the reference's bells onto the four settings (PLAN 12): `notify.finished` is the
  stop bell; `notify.approval` and `notify.finding` together are the risk bell
  (`notify.finding` fires for danger and secret findings as they happen, `notify.approval`
  when the prompt opens, risky or not; a risky prompt sends one notification, not two:
  the approval one with the finding's reason as its body); `notify.question` is new. The
  text is the state and the pane name, never session content (PLAN 3.7): a danger
  notification says "Needs approval · a dangerous command (commands pane)", not the
  command.
- Rate: one notification per event, never repeated for the same call id or question; none
  while the board window is visible and focused (the strip and the pane edge already
  pulse); none during replay.
- Options (b) (guess the turn from timing) and (c) (another library) are rejected: (b)
  guesses, (c) adds a dependency outside section 4 for no gain given the paragraph above.

---

### E.3 History on demand (PLAN 3.3; reference `show_history` / `reattach`)

Open in TODO.md as "not yet built". The reference's exact behaviour:
- A selection whose turn has no entry on screen (it fell off the top of the kept entries)
  asks the server for that turn's events (`history {turn}`; the reference's
  `events_of_turn(turn, MAX_ITEMS)`: the events from that turn on, up to the pane's cap)
  and **rebuilds the pane from them**, oldest first, so the requested turn is at the top.
- The pane is then **detached**: live entries are not added; they wait. A bar at the top
  says "⟲ history from turn N (older than shown) · ▼ back to live: click here or press f"
  (the current `follow` key in the hint).
- `End`, `f`, or a click on the bar **reattaches**: the pane rebuilds from the newest
  entries (the reference takes the last `4 × MAX_ITEMS` events of the follower's history)
  and follows again.
- Only timeline panes (those with a list in log order: commands, messages, diffs, turns,
  errors, web, tests, recap, timeline) do this; whole-state panes never detach.
- While detached, `[` / `]` keep working: each step asks for that turn's history again.
- A pane shows "N older entries not shown ([ / ] bring any turn back; the export has
  everything)" at its top once entries fell off its cap (reference `_show_hidden`).

---

### E.4 Following and pausing, the exact rules (reference `EventPane`, NOTES "Following")

PLAN 3.3 has the list; these are the details the reference settled:
- Following is an explicit state per pane, not read from the scroll position.
- **Pause** on: scrolling up (wheel, PageUp, Home, arrow up), clicking or focusing an
  entry, expanding, a selection arriving from another pane, a filter being set, `[`/`]`.
- **Catch up** (follow again) on: `End` (the focused pane) or `f` (every paused pane), a click on the
  paused marker, 20 s without interaction (the follow-again setting; each interaction
  restarts the countdown), or when the user scrolls **down** to the bottom (`_resume_at_
  bottom`: scrolling down arms it; reaching the bottom follows). An **active filter keeps
  its pane paused** until Escape clears it: the countdown does not apply, and `f` skips
  filtered panes.
- The "── new ──" divider is inserted before the first entry that arrives while the pane
  is paused **or the window is in the background** (`app_blurred`: `document.
  visibilityState`/`blur` here); it is removed once the pane follows again and the
  divider has scrolled off the top. Not during replay.
- The paused marker text: "⏸ paused · catching up in N s · click or press f" (the
  current key); with a filter: "⏸ paused · filter active, Esc".
- Entries that arrive while following: the pane sticks to the bottom; a result that makes
  an existing block taller also scrolls to the bottom.

---

### E.5 Bookmarks (reference `marks.py`, `action_mark`)

- `b` bookmarks the **focused entry's** turn and `seq` (not only the turn), with a label:
  the entry's `copy_text` first line (the command, the prompt's first line, the path).
  With no focused entry: the selected turn, else the newest turn, no `seq`, no label.
  `b` on a bookmarked turn removes the bookmark. Toast: "bookmarked: turn N" /
  "bookmark removed: turn N".
- `B`: section 1.2. The jump carries the bookmark's `seq`, so panes land on the entry.
- Shown: the turns pane stars the turn; the notes pane lists "★ turn N  label"; the
  Markdown export has a Bookmarks section (PLAN 1.9 has it).
- Store `seq` and `label` with the bookmark (the `bookmarks` table; the `marks` frames
  carry `[{turn, seq?, label?}]`, with plain turn numbers still accepted).

---

### E.6 Small things the reference has and the plan does not name

- **Toasts.** The reference shows short notices (2–3 s): "copied command (3 lines)",
  "bookmarked: turn 4", "no file changes in turn 7", "turn 12 is not in this session",
  "zoomed · z shows every pane", "switched to session abcd1234", "N on screen · x shows
  everything", "click an entry first, then y copies it (Y: its output)", "exported to
  …", "progress notes shown/hidden". Add a notice area at the right end of the strip
  that shows one line for 3 s; `y` with nothing selected explains itself as above.
- **Copy feedback.** After `y`/`Y`: "copied <what> (<n> lines)".
- **`x` in commands** shows "✗ failures only · x shows everything" in the header while on.
- **Failed pane.** The reference marks a crashed pane's title "✗ failed" and stops feeding
  it until the next session; "failed · reload" (PLAN 9.2) is the same idea.
- **Session switch.** One session per process in the reference; a switch shows the toast
  and resets every pane. PLAN 3.2's "one row per session" strip is new; until the hub
  reports several sessions, the strip shows one.
- **Tasks live output** (TODO.md): the reference, on Enter, shows the **last 40 lines
  (from the last 256 KB) of the task's output file**, re-read once a second while
  expanded; when Claude Code deleted the file it falls back to the archive's copy
  ("(archived copy)") or says "output no longer available". Here: a `task_output {sub,
  task_id}` request answered by the server with the tail (same limits), asked once a
  second only while the task is expanded and the pane visible; the server reads the file
  Claude Code named in the log, or the archive's copy. **Owner accepted 2026-11-29** with
  these limits: only a path named by a `BackgroundStart` of the followed session, last
  256 KB and 40 lines, read only while expanded and visible, never exported or put in a
  notification. Add to section 11: "a background task's output file, named in the log,
  while its task is expanded in the tasks pane" (the archive already copies these files,
  step 1.8).
- **"Expand all / collapse all"**: an iPad control in the reference; the terminal expanded
  one block with Enter. **Owner, 2026-11-29: wanted here.** Commands and diffs have a button
  above the list that opens or closes every block; Enter and double-click still toggle one.
- **Replay header.** During a replay the header says "▶ replay 10×" / "⏸ replay paused ·
  space" / "replay done"; `space` pauses and resumes a replay (reference `replay_pause`
  key). Add `space` as a board key, active only during a replay, and the pause/resume
  frame it needs (`replay` with `speed: 0` as "pause" is not the same; add
  `replay_pause {sub, paused}`).
- **Keys the reference has that PLAN 3.4 does not list** and what to do:
  `g` sync (1.2: add as an entries-scope key, default `g`); `c` clear and `q` quit
  (dropped: PARITY.md); `ctrl+k` keys menu (the settings screen, `,`); `ctrl+p` pane menu
  and `ctrl+w` close pane (below; **the owner asked for them back on 2026-11-29**: an
  earlier version of this line dropped them without asking); `r`/`R` in the keys menu (the
  "default" buttons do this);
  `space` replay pause (above); `files_change` `g` and `copy_ref` `y` in the files pane
  (owner: click and `y`; keep `g` as the keyboard way).
- **The pane menu** (reference `ctrl+p`, `palette.py`, `app.py` `pick_*`, `workspace.py`):
  a list over the board, filtered by typing, arrows and Enter, Escape back then close.
  First step, the actions: **Add pane…** (then the side: left, right, up, down; then the
  view, each with a one-line description; the focused pane is halved and the new pane
  takes the chosen side and the focus), **Change pane to…** (the views except the one
  shown; the pane keeps its place, its options start fresh), **Move pane…** (left, right,
  up, down: swap with the neighbour on that side, the focus goes with the pane; "no pane
  left of this one" when there is none), **Close pane** (`ctrl+w`), **Zoom pane** (`z`),
  **Save layout as…** (a name: letters, digits, `-` and `_`; "layout saved as <name>"),
  **Load layout…** (the saved layouts, then the presets), **Reset layout** (the default
  preset), **Keys…** (the keys editor). After any change the first pane is focused unless
  the action names one; zoom is left.
- **Close pane** (reference `ctrl+w`): the focused pane goes and its neighbour takes the
  room. The reference asks "Close the last pane? That quits ccview"; the board has nothing
  to quit, so the last pane stays and a notice says `ctrl+p` changes it. Note for a browser
  tab on Windows and Linux: `Ctrl+w` closes the tab before the page sees it; the keys
  editor can move the action to another key.
- **Resize keys** (reference `ctrl+alt+arrows`, 5 % steps) are not built: PLAN 3.4 rule 5
  reserves arrows with any modifier, and dividers are dragged. Open for the owner.
- **Click on the header while paused** follows every pane again (reference). The strip's
  paused indicator should do the same: show "⏸ N panes paused · f" in the strip while any
  pane is paused; a click there is `f`.
- **Reserved keys** in the reference also include arrows without modifiers and `Tab`;
  PLAN 3.4 rule 5 covers them.

---

### E.7 Leftovers of the iPad monitor in this plan

The owner removed the iPad and Apple Watch work from the plan. What is left:
- `PLAN.md` has no "iPad" or "watch" wording; 1.1 excludes mobile apps and watches.
- **3.2 "tap a tile"** and **7.1 "tap on a tile zooms, swipe from the left edge goes
  back, long-press copies", "added to a phone or tablet home screen", "works on a phone
  and a tablet"** are the iPad monitor's gestures and its home-screen app, carried over
  under another name. Section 1.1 above withdraws tap-to-zoom. **Owner, 2026-11-29: other
  devices are set aside for the time being.** 7.1 stays in the plan unticked and nothing is
  built for it; when it is taken up again, keep "the board opens in a browser on another
  device on the tailnet" and drop the home-screen app, the gestures and the phone/tablet
  "done when".
- `docs/LOG_FORMAT.md` line 311 still says "the iPad monitor a note in the title" (copied
  from the reference's notes). Change to "the context pane a line under environment" only.

---

### E.8 Already decided in chat on 2026-11-28 (for the record)

- Layouts: `size` is the first child's share (PLAN 9.3). Nothing is imported from the
  previous tool; no conversion.
- The files pane may read the project folder (list and preview, inside the folder only,
  512 KB, 20,000 files).
- Colours: the nearest shades that reach 4.5:1 (Appendix C updated).
- `ccboard query --params` stays as it is; a short id needs `LIKE ? || '%'`.
- A session may be named by the start of its id wherever a command takes one.
- Files pane: click = select the file's last change everywhere; double-click or `Y` =
  copy the full path; `y` = copy `@path`.

---

### E.9 Owner decisions of 2026-11-29, evening (after using the built app)

The owner ran the desktop app on a live session and asked for these. Each item says
what to build, where, how to test it, and when it is done. One commit per item, in this
order. Where this section disagrees with an earlier section, this section wins.

#### E.9.1 List panes show their list at any size (no tile for them)

**Why.** In a 4 × 3 layout every leaf is about 330 × 240 px, below every pane's tile
threshold, so the owner saw only tiles: three lines, no scrolling, no keys (`n` in
messages did nothing, commands could not be scrolled, a turn could not be picked in
turns). The reference had no tiles: every pane was its list at any size. Tiles came from
PLAN 3.2 and Appendix D, not from the owner.

**Decision (owner: "option 1").** Two kinds of pane:
- **List panes** show their **full view at every size**: `commands`, `diffs`, `messages`,
  `turns`, `errors`, `tests`, `web`, `recap`, `timeline`, `tasks`, `todos`, `files`,
  `history`. Their tile components go away (delete the `Tile` code and the tile tests of
  these panes; nothing else may import them). Their keys, scrolling, filter, following and
  the turn bars work in a small leaf exactly as in a large one, because it is the same view.
- **State panes keep their glance tile** below the threshold: `cost`, `context`, `system`,
  `git`, `questions`, `notes`. Nothing changes for them.

**How.**
- `PaneManifest` gets `tile?: false` ("this pane has no tile"). `modeFor()` in
  `shell/PaneFrame.tsx` returns `"full"` for such a pane whatever the size. `definePane`
  accepts a module without `Tile` when the manifest says `tile: false`.
- Keep `tileThreshold` in the manifest of the state panes only; remove it from the list
  panes (or leave it unused: either is fine, but do not leave a `Tile` export behind).
- `lib/tileTurn.tsx` (`tileTurn`, `TileMark`) is used only by list-pane tiles; delete it
  when nothing imports it. Section 1.4 ("tiles follow the selection") then applies to the
  state panes only, which are not timeline panes, so in practice to nothing; leave 1.4 as
  history.
- The title row, counters, edge colour, paused marker and unread dot do not change.
- Type size: the full view's body size (13 px; compact 12 px). The 16 px tile size stays
  for the state panes' tiles.
- The strip, the layout presets and the thresholds in PLAN Appendix D's "tile" column: amend
  PLAN 3.2's "Tile or full view" paragraph ("list panes always show their list; state panes
  show a tile when small") and mark the list panes' tile cells "none (full view at any
  size)". One Decisions-log line.

**Tests.** Every list pane's test that rendered the tile (`showPane(x, TILE)`) now expects
the full view at `TILE` size (the same assertions as its full-view test for the first
entries), and a pane key works at `TILE` size (`paneAction("notes_toggle")` in messages,
`paneAction("failures_only")` in commands). `linking.test.tsx` "tiles follow the
selection" is rewritten for a state pane or dropped. `make lint && make test` green.

**Done when.** In the `twelve` preset in a 1300 × 750 window (Chrome or the app) the
commands pane scrolls, `n` toggles notes in messages after a click in it, and a turn can be
clicked in the turns pane without zooming.

#### E.9.2 History on demand in the slice panes: accept the 5,000 limit, say so

**Decision (owner accepted the suggestion).** No new frame. The slices (`calls`, `diffs`,
`findings`…) keep the newest 5,000 entries (`MAX_ENTRIES` in `crates/core/src/state`), and
the list panes show all of them, so a jump lands on any turn inside that window. Only a
session with more than 5,000 commands, or 5,000 file changes, loses its oldest. Messages
keeps the real history on demand it already has (section 3), because the event ring is
much smaller.

**How.**
- The core already knows when a slice drops entries: `Keyed::push` returns the dropped
  keys and the slice emits `removed` deltas. Add a `dropped: u64` counter to each capped
  list slice's snapshot (the number of entries ever dropped since the session started; a
  `removed` delta also carries the new total). The board stores it with the slice.
- A list pane whose slice has `dropped > 0` shows one line at the top, like messages:
  "N older entries not shown (the export has everything)".
- A jump (`[`, `]`, `B`, a click elsewhere) to a turn older than the pane's oldest entry
  shows the notice "turn N is older than this pane keeps (the export has everything)" and
  the pane stays where it is (it does not scroll to the top).
- `docs/PROTOCOL.md`: the field in the slice snapshot and in `removed`. One Decisions-log
  line with the number 5,000 and the reason.

**Tests.** A core test that pushes `MAX_ENTRIES + 3` calls and reads `dropped == 3` in
the snapshot and in the last delta; a board test that feeds a snapshot with `dropped: 3`
and sees the line; a jump to a too-old turn shows the notice. Keep the existing
`MAX_ENTRIES`; do not lower it for the test (build the entries in a loop).

**Done when.** Tests green; the line appears only when something was dropped.

#### E.9.3 Keyboard resize: `Ctrl+Alt+arrows`, 5 % a step

**Decision (owner: yes).** Port the reference's `action_resize` (`app.py`) and
`resize()` (`workspace.py`), adapted to this tree, where `size` is the **first** child's
share (PLAN 9.3; the reference's was the second's).

**How.**
- Four fixed board keys (not reassignable, shown in the keys editor like `Alt+arrows`):
  `resize_left` `Ctrl+Alt+ArrowLeft`, `resize_right` `Ctrl+Alt+ArrowRight`, `resize_up`
  `Ctrl+Alt+ArrowUp`, `resize_down` `Ctrl+Alt+ArrowDown`. PLAN 3.4 rule 5 already reserves
  arrows with modifiers, so no clash rule changes; add the four rows to the 3.4 table.
- `layout/tree.ts`: `resizeLeaf(tree, path, axis: "right" | "down", delta): LayoutNode`.
  Walk up from the leaf to the nearest ancestor split whose `split` equals `axis`. If the
  leaf is under that split's `first`, the first share grows by `delta`; if under `second`,
  it shrinks by `delta` (so the focused pane grows). Clamp to 0.1–0.9. No such split: return
  the tree unchanged.
- Right and Down grow the focused pane (`delta = +0.05`); Left and Up shrink it
  (`delta = −0.05`). `axis` is `"right"` for Left/Right, `"down"` for Up/Down.
- The change goes through `useUi.setState({ tree })` like a divider drag, so `last` is
  saved by the existing 500 ms effect. Zoomed: ignore the key (nothing to resize).
- A notice is not needed; the pane visibly moves.

**Tests.** `tree.test.ts`: on `PRESETS.two` (commands | diffs, size 0.5), `resizeLeaf(t,
"f", "right", 0.05)` gives 0.55 and `resizeLeaf(t, "s", "right", 0.05)` gives 0.45; the
clamp at 0.9; a leaf with no split on that axis returns the same tree. A Shell test:
`Ctrl+Alt+ArrowRight` with `f` focused changes the root size.

**Done when.** Holding `Ctrl+Alt+→` widens the focused pane in 5 % steps and the new
layout is still there after a reload.

#### E.9.4 Right-click on a pane's title row opens the pane menu for that pane

**Decision (owner: yes).** The reference was a terminal and had no mouse way to the menu;
on the desktop nothing tells the user `Ctrl+p` exists.

**How.** `shell/PaneFrame.tsx`: the `<header className="pane-title">` gets
`onContextMenu`: `preventDefault()` (no browser menu), focus that leaf
(`useUi.setState({ focused: path })`, passed from `Leaf` like `onFocus`), then open the
menu (`useUi.setState({ menu: true })`). The menu then acts on that pane. Nothing else
changes: no new button, no "⋯". Add to the menu's first-step placeholder: "Pane menu
(type to filter · Ctrl+p · right-click a title)". PARITY.md `ctrl+p` row: "also a
right-click on a pane's title".

**Tests.** `PaneMenu.test.tsx`: `fireEvent.contextMenu` on the second pane's title opens
the dialog and `useUi.getState().focused` is that pane's path; "Change pane to…" then
changes that pane, not the first.

**Done when.** A right-click on any pane title opens the menu for that pane; the browser's
own context menu does not appear.

#### E.9.5 Unverified claims do not notify

**Decision (owner: no).** The claims watcher's findings ("Claude says the tests pass but
no test ran") stay in the errors pane and colour the pane edge; no system notification,
no `notify.claim` setting. PLAN 3.7's list becomes "a finding (danger, secret)"; section
2.2 above already says so. Remove the open question from TODO.md. One Decisions-log line
("claims are frequent and not urgent; a banner each time would drown the useful ones").
No code change beyond the PLAN wording: `protocol/notify.rs` already sends none.

#### E.9.6 Presets stay rows-first; how to get per-column dividers

**Decision (owner: leave the presets as they are).** A divider belongs to one split and
spans it; in the rows-first presets the horizontal divider spans the whole row. The owner
got the layout wanted by closing panes and building outwards from the middle pane with
the pane menu (Add pane left/right makes columns; Add pane up/down inside a column makes
a divider that spans that column only). Write this in `docs/PARITY.md` under the layout
row and in the pane menu's "Add pane…" help: "left/right make a column; up/down split
inside it". No code change.
