# Protocol

The board and the core talk through JSON frames over one WebSocket to the local server.
This is true in the desktop app and in a browser tab. Events inside frames are described
in [the event model](SPEC.md#appendix-a--events).

## Connecting

1. The client connects to `ws://127.0.0.1:<port>/ws` and sends
   `{"type":"hello","v":1,"token":"<token>","client":"board"}`.
2. The server answers
   `{"type":"welcome","v":1,"server":{"version":"0.1.0","pid":4242,"started":"2026-12-03T10:00:00.000Z"}}`, or closes
   the connection with code 4403 when the token is wrong, or 4408 when no `hello` came
   within 10 s (the board then reconnects as after any other drop).
3. The client sends `{"type":"subscribe","sub":"main","project":null,"history":"all"}`.
   `project: null` means the session the locator picks for the server's folder; a path
   means that project; `"any": true` means the newest live session anywhere.
4. The server sends `session` (which session), then `snapshot` frames (history in chunks
   of about 1 MB of events, `more: true` until the last; an event larger than that goes
   alone in a larger chunk), then every slice, the drift counts (`skipped`) and the
   recorder's state, then live `events`, `state` and `status` frames as things happen.
5. The client sends `select` when the user clicks; the server broadcasts it to every other
   client on that session.
6. The client sends `ping` every 20 s; the server closes a connection that is silent for
   60 s, after an `error` with code `silent`. The client reconnects with backoff (1, 2, 4,
   8, 15 s) and shows "last update N s ago".

## Rules

- Unknown frame types and unknown fields are ignored by both sides.
- Every frame carries `sub` when it belongs to a subscription.
- Events on the wire carry a `kind` field equal to the event's variant name. A variant's
  own kind is written `<variant>_kind`: `notice_kind`, `context_kind`, `background_kind`,
  `finding_kind` (PLAN Appendix A lists their values).
- A `state` frame carries `snapshot` (the whole slice), `delta` (one change) or
  `deltas` (a slice's changes of one tick, in order: one frame per slice per tick, so a
  burst never floods a client's queue). A change is
  `{"op": "upsert", "key": "<entry key>", "value": {...}}`, `{"op": "remove", "key": "..."}`
  or `{"op": "set", "value": {...}}` (the whole slice replaced). The key is a call id
  (`calls`, `diffs`, `tests`, `web`), a path (`files`), a turn number (`turns`,
  `timing`), a background task's `task_id` (`background`; a background agent's is its call id), or (`findings`, `errors`) the
  entry's number in the session, depending on the slice.
- `git` lists at most 1,000 uncommitted files in `dirty` (past that, those Claude changed
  first) and counts them all in `dirty_count`.
- The capped list slices (`calls`, `diffs`, `findings`, `errors`) keep the newest 5,000
  entries. `errors` is `{"entries": [{"id", "kind", "turn", "seq", "title", "detail",
  "call_id"}], "dropped", "drift", "rules"}`: a new entry is an `upsert` keyed by its `id`;
  a change of `drift` or `rules` is a `set` of the whole slice. It has no counts: the board
  counts the entries it holds. Their snapshot
  carries `dropped`, the number of entries dropped since the session started, and a
  `remove` delta from them carries the new total: `{"op": "remove", "key": "...",
  "dropped": 3}`. The board shows "N older entries not shown" when it is above 0.
- The frame types are defined in `crates/core/src/protocol/frames.rs`; a test checks
  that the tables below name every one of them.

## Client to server

| type | fields | meaning |
|---|---|---|
| `hello` | `v: 1`, `token`, `client: "board"\|"cli"\|"test"` | first frame; wrong token closes with 4403 |
| `subscribe` | `sub`, `project: string\|null`, `session?: string`, `any?: bool`, `history: "all"\|"tail"\|number` | follow a session |
| `unsubscribe` | `sub` | |
| `select` | `sub`, `turn`, `call?`, `file?`, `seq?` (the clicked entry's log line), `src?` (the pane) | the user selected something |
| `history` | `sub`, `turn` | events of one turn no longer in the client's window |
| `state_get` | `sub`, `slice` | full snapshot of one slice |
| `notes_get` | `sub` | |
| `notes_set` | `sub`, `session`, `text?` | `session` is the one the notes were typed for: unless `sub` follows it, the reply is `error` `wrong_session` and nothing is saved |
| `marks_get` / `marks_set` | `sub`; `marks_set` also `session`, `turns: number[]`, `marks?: [{turn, line?, label?}]` (replaces every bookmark when given) | bookmarks; `session` is the one the bookmarks were made in: unless `sub` follows it, the reply is `error` `wrong_session` and nothing is saved |
| `layouts_list` / `layout_get` / `layout_put` / `layout_delete` | `name?`, `tree?` | `layout_put` without `tree` saves none (`null`) |
| `settings_get` / `settings_put` | `values?` | includes changed keys |
| `sessions` | `query?`, `day?` | archived sessions |
| `search` | `query`, `kind?`, `limit` | full-text search; `kind`: `prompts`, `commands`, `files`, `answers` or `notes`; an empty `query` with a `kind` lists that kind's newest entries |
| `days` | `since?` (366) | the day view: per local day, sessions, turns, cost, working and waiting time, test turns (phase 9.3c) |
| `approvals` | `sub`, `days?` (30) | the commands approved by hand and their allow rules (phase 9.3b) |
| `project_files` | `sub` | the files of the session's project folder (files pane) |
| `file_read` | `sub`, `path` | one project file's text, inside the project folder only (files pane) |
| `file_change` | `sub`, `session`, `call_id`, `path` | one change from an archived session (a history row's diff) |
| `file_history` | `sub`, `path`, `limit?` | other sessions that changed a file (history pane) |
| `stats` | `since?`, `project?` | |
| `panes` | | the installed user panes (step 8.1) |
| `query` | `pane`, `req`, `sql`, `params?`, `limit?` | read-only SQL for a user pane installed with the database accepted |
| `export` | `session`, `format`, `redact: bool`, `full: bool`, `turn?` (one turn only) | |
| `replay` | `sub?` ("main"), `session`, `speed: number` (0 = at once) | point the subscription at an archived session, played back at that speed |
| `replay_pause` | `sub`, `paused: bool` | pause or resume a replay (the space key) |
| `task_output` | `sub`, `task_id` | the last 40 lines of a background task's output (from the last 256 KB of the file its log line named, or the archive's copy) |
| `system_on` / `system_off` | `sub` | system samples, once a second; they go to every subscription of that client, whichever `sub` asked |
| `shell` | `action: "open_url"\|"save"\|"page"`, `args` | native actions through the Shell trait (`page`: a web page pane's webview, step 4.3); `pong` when done, `error` `bad_shell` when refused |
| `ping` | | every 20 s |
| `log` | `what`, `data?` (ids, counts, yes/no) | a line for the debug log from the board (why it followed, asked, let go; owner's note 20); kept short and plain by the hub, no reply |
| `webhook_test` | `url` | Settings → Send a test (owner's note 31): the server posts `{"event":"test","session":"","turn":0,"state":"test","kind":null}` to `url` (5 s at most) and answers `webhook_test`; a host without network code answers that it has none |

## Server to client

| type | fields | meaning |
|---|---|---|
| `welcome` | `v: 1`, `server{version, pid, started}` | |
| `session` | `sub`, `session{id, path, cwd, project, title, started}`, `meta`, `switched: bool` | after `switched: true` the board resets its panes; `project` is the session's working folder, as `cwd` |
| `none` | `sub`, `project`, `recent: string[]` | no session yet |
| `snapshot` | `sub`, `events[]`, `more: bool`, `tail_seq`, `before?` | history in chunks: with `history: "all"` the newest 2,000 events (`FIRST_PAGE`, 9.7b); the last chunk's `before` counts the older events left out (0 when none), which `history` brings back turn by turn |
| `events` | `sub`, `events[]`, `replay: bool`, `history: bool`, `more?: bool`, `turn?` | a `history` answer comes in chunks of about 1 MB of events (an event larger than that alone); every chunk but the last says `more: true`; every chunk, an empty answer included, names the `turn` it answers |
| `state` | `sub`, `slice`, `snapshot?`, `delta?`, `deltas?` | derived state |
| `status` | `sub`, `state`, `detail`, `since`, `doing` | on change and every 5 s |
| `select` | `sub`, `turn`, `call?`, `file?`, `seq?`, `src?`, `origin` | from another client |
| `recorder` | `sub`, `on: bool`, `stopped?: string` | |
| `system` | `sub`, `sample{cpu_per_core[], mem, swap, load, claude{cpu, rss}}` | |
| `skipped` | `sub`, `counts`, `shapes: {kind: [shape]}` (keys and JSON types, never values; up to three per kind) | drift counters, on change |
| `notes` | `sub`, `text` | reply to `notes_get` and `notes_set` |
| `marks` | `sub`, `turns: number[]`, `marks: [{turn, line, label}]` | reply to `marks_get` and `marks_set` |
| `layouts` | `names: string[]` | reply to `layouts_list` |
| `layout` | `name`, `tree` (null when none) | reply to `layout_get` and `layout_put` |
| `settings` | `values` | reply to `settings_get` and `settings_put` |
| `sessions` | `rows[]` | reply to `sessions` |
| `search` | `hits[]` | reply to `search` |
| `days` | `rows: [{day, sessions, turns, cost_usd, working_s, waiting_s, tests_passed, tests_failed}]` | reply to `days`, oldest day first; `day` is the local `YYYY-MM-DD` |
| `approvals` | `sub`, `rows: [{rule, example, count, last}]` | reply to `approvals`, most often first; `last` in seconds since 1970 |
| `replay_state` | `sub`, `speed`, `paused`, `done` | a replay started, paused, resumed or reached its end |
| `task_output` | `sub`, `task_id`, `lines[]`, `note` | reply to `task_output` |
| `project_files` | `sub`, `root`, `paths[]`, `truncated` | reply to `project_files` (git's list, else a walk; 20,000 at most) |
| `file` | `sub`, `path`, `content` (null when not shown), `note` | reply to `file_read` (512 KB at most, no binaries) |
| `file_change` | `sub`, `session`, `call_id`, `path`, `files[]`, `note` | reply to `file_change` |
| `file_history` | `sub`, `path`, `rows[]` | reply to `file_history`, newest session first |
| `stats` | `rows[]` | reply to `stats` |
| `panes` | `panes: [{manifest, accepted}]` | reply to `panes` |
| `pane_reload` | `id` | a file of the pane `ccboard pane dev` serves changed: reload it |
| `query` | `pane`, `req`, `result` (`{columns, rows}` or null), `error?` | reply to `query`; refused unless the pane's install accepted the database |
| `export` | `session`, `format`, `name`, `content` | reply to `export` |
| `error` | `code`, `message`, `sub?` | non-fatal |
| `pong` | | |
| `live` | `sessions[{id, cwd, state, since?, started?, pid?, has_log}]` | every Claude Code session running now, newest first (3.2): a live process and no ended mark from the hook newer than its start; `pid` is the process (a `/clear` keeps it, with a new `id`); `has_log`: its log exists (none until a first prompt; never for `claude --resume`'s picker, note 34); on change, and on connecting when there are any; the strip shows a tab per session that has a log |
| `webhook_test` | `ok`, `message` | the answer to `webhook_test`, to that client only: `ok` when the address answered 2xx; `message` "sent (STATUS)", or the error with only the address's scheme and host |

## HTTP

- `GET /` and static files, with `Cache-Control: no-store`.
- `GET /api/health`, without a token.
- `GET /api/export/<id>?format=&redact=&full=&turn=` (`turn`: that turn only), with the
  token in `Authorization: Bearer`.
