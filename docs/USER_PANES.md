# Your own panes

A user pane is a folder: a `manifest.json` and the static files of a web page. ccboard
copies it in, serves it to the board under a strict Content-Security-Policy, and runs it
in a sandboxed iframe. The pane gets the board's data through messages, never the board
itself.

## The folder

```
letter-count/
  manifest.json
  index.html
  (any other files: scripts, styles, images)
```

`manifest.json`:

```json
{
  "id": "letter-count",
  "title": "Letter count",
  "kind": "passive",
  "slices": ["events", "turns"],
  "version": "1.0.0",
  "entry": "index.html",
  "tileThreshold": {"w": 300, "h": 200},
  "permissions": {"query": false, "network": []}
}
```

- `id`: lowercase letters, digits and `-`. A built-in pane's id is refused on the board.
- `kind`: `passive`, or `active` (an active pane is unloaded while it is hidden).
- `slices`: what it receives. Any slice name of `docs/PROTOCOL.md` (`turns`, `calls`,
  `diffs`, `cost`...), plus `events` (the event stream) and `status` (Claude's state).
- `tileThreshold`: below this size the pane is told `mode: "tile"`. The same page stays
  loaded; only `mode` changes.
- `permissions.query`: it may run read-only SQL on the database (`docs/SCHEMA.md`).
- `permissions.network`: origins it may fetch from (`https://api.example.com`). Without
  any, every request leaves nothing: the CSP says `connect-src 'none'`.

## Install

```
ccboard panes install ./letter-count      # asks about the database and each origin
ccboard panes install ./letter-count --yes
ccboard panes list
ccboard panes remove letter-count
```

Only what you accept is allowed; it is kept next to the copy, where the pane's own files
cannot change it. Then on the board: `Ctrl+p` (or a right-click on a pane's title) →
Change pane to… → `letter-count`.

## What the page may do

The page is served from `/panes/<id>/` with this policy: its own scripts and styles
(inline allowed), its own images and fonts, the accepted origins for `fetch`, nothing
else; it may be framed only by the board. The iframe has `sandbox="allow-scripts"` and
no `allow-same-origin`: the page cannot read the board, its storage or its token. It
paints its own background.

## The bridge

Messages are objects with `ccboard: 1` and a `type`. The page talks to `parent` with
`postMessage(message, "*")` and listens for `message` events.

From the page:

| type | fields | |
|---|---|---|
| `hello` | | send it once loaded; the board answers with `init` |
| `pong` | | answer every `ping`, or after 10 s the frame shows "failed · reload" |
| `select` | `sel: {turn, seq?, call?, file?}` | select something in every pane |
| `copy` | `text` | copy to the clipboard |
| `history` | `req`, `turn` | the events of an older turn; answered by `reply` |
| `query` | `req`, `sql`, `params?`, `limit?` | read-only SQL (needs `permissions.query`, accepted); answered by `reply` with `{columns, rows}` |
| `settings.get` | `req`, `key?` | this pane's own settings (one key, or all) |
| `settings.set` | `req`, `key`, `value` | 64 KB in all, per pane |

From the board:

| type | fields | |
|---|---|---|
| `init` | `pane`, `props`, `slices`, `events`, `status`, `session` | the answer to `hello` |
| `props` | `props: {mode, visible, focused, zoomed, selection, filter, following}` | when any changes |
| `slice` | `name`, `value` | a slice whenever it changes: a list slice as `{entries: [...], ...its other fields}`, the others as they are |
| `events` | `events` | new events (when `slices` has `events`) |
| `status` | `status` | Claude's state (when `slices` has `status`) |
| `reply` | `req`, `value?`, `error?` | the answer to `history`, `query`, `settings.*` |
| `ping` | | answer with `pong` |

A minimal page:

```html
<!doctype html><meta charset="utf-8">
<div id="out">waiting</div>
<script>
addEventListener("message", (e) => {
  const m = e.data;
  if (!m || m.ccboard !== 1) return;
  if (m.type === "ping") parent.postMessage({ccboard: 1, type: "pong"}, "*");
  if (m.type === "init") out.textContent = `${m.slices.turns.entries.length} turns`;
  if (m.type === "slice" && m.name === "turns")
    out.textContent = `${m.value.entries.length} turns`;
});
parent.postMessage({ccboard: 1, type: "hello"}, "*");
</script>
```
