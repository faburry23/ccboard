# Your own panes

Contents: [the tutorial](#tutorial-a-letter-counter) (a pane in under one hundred
lines), [the folder](#the-folder), [install](#install), [what the page may
do](#what-the-page-may-do), [the SDK](#the-sdk), [the bridge](#the-bridge)
(the messages under the SDK).

A user pane is a folder: a `manifest.json` and the static files of a web page. ccboard
copies it in, serves it to the board under a strict Content-Security-Policy, and runs it
in a sandboxed iframe. The pane gets the board's data through messages, never the board
itself.

## Tutorial: a letter counter

A pane that counts how often Claude writes the letter "a": the total when the pane is
small, a bar per turn when it is large; a click on a bar selects that turn on the whole
board. Three files and a copy of the SDK.

**1.** Make a folder `letter-count` and build the SDK into it once:

```
pnpm -C sdk/pane-sdk install && pnpm -C sdk/pane-sdk build
cp sdk/pane-sdk/dist/index.js letter-count/pane-sdk.js
```

**2.** `letter-count/manifest.json`: what the pane is and what it reads (`events`: Claude's
answers arrive as `AssistantText` events).

```json
{
  "id": "letter-count",
  "title": "Letter count",
  "kind": "passive",
  "slices": ["events"],
  "version": "1.0.0",
  "tileThreshold": { "w": 300, "h": 160 },
  "permissions": { "query": false, "network": [] }
}
```

**3.** `letter-count/index.html`: the page. It paints its own background.

```html
<!doctype html>
<meta charset="utf-8" />
<style>
  body { font: 13px system-ui, sans-serif; color: #c9d1d9; background: #0e1116; margin: 8px; }
  .row { display: flex; align-items: center; gap: 6px; cursor: pointer; }
  .bar { height: 10px; background: #39c5cf; }
  .total { font-size: 22px; font-weight: 600; }
</style>
<div id="root">waiting for the board…</div>
<script type="module" src="main.js"></script>
```

**4.** `letter-count/main.js`: connect, count, draw.

```js
// Letter count: how many times Claude wrote the letter "a", per turn.
import { connect, render } from "./pane-sdk.js";

const LETTER = "a";

/** How many LETTERs a text has. */
const count = (text) =>
  (String(text ?? "").toLowerCase().match(new RegExp(LETTER, "g")) ?? []).length;

/** [turn, letters] for every turn Claude answered in, oldest first. */
export function perTurn(events) {
  const turns = new Map();
  for (const e of events)
    if (e.kind === "AssistantText")
      turns.set(e.turn, (turns.get(e.turn) ?? 0) + count(e.text));
  return [...turns.entries()].sort((a, b) => a[0] - b[0]);
}

/** Small: the total. */
function tile(el, pane) {
  const total = perTurn(pane.events).reduce((n, [, c]) => n + c, 0);
  el.innerHTML = `<div class="total"></div>`;
  el.firstChild.textContent = `${total} × "${LETTER}"`;
}

/** Large: one bar per turn; a click selects that turn on the whole board. */
function full(el, pane) {
  const rows = perTurn(pane.events);
  const max = Math.max(1, ...rows.map(([, c]) => c));
  el.replaceChildren(
    ...rows.map(([turn, c]) => {
      const row = document.createElement("div");
      row.className = "row";
      row.onclick = () => pane.select({ turn });
      const bar = document.createElement("span");
      bar.className = "bar";
      bar.style.width = `${(70 * c) / max}%`;
      row.append(`turn ${turn}`, bar, `${c}`);
      return row;
    }),
  );
}

/** Connect to the board and draw; `channel` is for tests. */
export async function start(root, channel) {
  const pane = await connect(channel);
  return render(pane, { tile, full }, root);
}

if (typeof document !== "undefined" && document.getElementById("root"))
  start(document.getElementById("root"));
```

**5.** Run it while you work on it:

```
ccboard pane dev ./letter-count
```

The board opens with your pane alone; save a file and it reloads. Make the window
small to see the tile. Ctrl+C stops.

**6.** Install it for good: `ccboard panes install ./letter-count`, then on the board
`Ctrl+p` → Change pane to… → Letter count (its title; typing `letter` finds it).

This file's three code blocks are the SDK's test files (`sdk/pane-sdk/test/tutorial/`): a
test checks they are the same here, and runs them against a fake board.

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

- `id`: lowercase letters, digits and `-`, at most 40. A built-in pane's id is refused on
  the board.
- `entry`: the page the board loads, a path inside the folder with no `..` and no part
  that starts with `.`; `index.html` when left out.
- `kind`: `passive`, or `active` (an active pane is unloaded while it is hidden).
- `slices`: what it receives. Any slice name of `docs/PROTOCOL.md` (`turns`, `calls`,
  `diffs`, `cost`...), plus `events` (the event stream) and `status` (Claude's state).
- `tileThreshold`: below this size the pane is told `mode: "tile"`. The same page stays
  loaded; only `mode` changes.
- `permissions.query`: it may run read-only SQL on the database (`docs/SCHEMA.md`).
- `permissions.network`: origins it may fetch from: `https://host`, or `http://host:port`
  for a server on your own network (`https://api.example.com`, `http://localhost:8080`);
  no path. Without any, every request leaves nothing: the CSP says `connect-src 'none'`.

## Install

```
ccboard panes install ./letter-count      # asks about the database and each origin
ccboard panes install ./letter-count --yes
ccboard panes list
ccboard panes remove letter-count
```

Install copies the folder into `<app dir>/panes/<id>/`. The copy leaves out hidden files
and folders (a name that starts with `.`), `node_modules` and every symbolic link, and
refuses a folder of more than 20 MB. A link is never followed: if `entry` is a link, the
pane installs without its page and does not show on the board, so make it a real file.

Only what you accept is allowed; it is kept next to the copy, where the pane's own files
cannot change it. Then on the board: `Ctrl+p` (or a right-click on a pane's title) →
Change pane to… → Letter count.

## What the page may do

The page is served from `/panes/<id>/` with this policy: its own scripts and styles
(inline allowed), its own images and fonts, the accepted origins for `fetch`, nothing
else; it may be framed only by the board. The iframe has `sandbox="allow-scripts"` and
no `allow-same-origin`: the page cannot read the board, its storage or its token. It
paints its own background.

In practice:

- **Inline scripts and handlers work**: `<script>…</script>` in `index.html` and
  `onclick="…"` attributes are allowed (`script-src 'self' 'unsafe-inline'`), so a small pane
  can be one HTML file.
- **Remote scripts do not**: `<script src="https://…">` is refused, whatever the manifest
  says. Copy a library into your folder and load it from there.
- **`fetch` reaches only the origins you accepted** at install (`network` in the manifest);
  with none, every request fails.
- **No forms, no `<base>`, no frames of the page elsewhere.** Images may be your own files or
  `data:` URLs.

## The SDK

`sdk/pane-sdk`. Build it (`pnpm build`) and copy `dist/index.js` into your pane's folder,
or bundle it with your own tools; a pane may load only its own files.

```ts
import { connect, render } from "./pane-sdk.js";

const pane = await connect();     // hello, then the board's init; pings answered for you
pane.id; pane.props;              // {mode, size: {w, h}, visible, focused, zoomed, selection, filter, atLatest}
pane.slices.turns;                // the slices the manifest lists, as they are now
pane.events; pane.status; pane.session;

pane.onProps((props) => ...);     // each returns a function that unsubscribes
pane.onSlice("turns", (turns) => ...);
pane.onEvents((fresh) => ...);    // new events only; pane.events has them all
pane.onStatus((status) => ...);
pane.onChange(() => ...);         // after any of those

pane.select({ turn: 3 });         // select in every pane
pane.copy("text");
pane.found({ index: -1, total: 3 }); // the filter box's counter for props.filter; null: none
await pane.history(2);            // an older turn's events
await pane.query("SELECT ...", ["param"], 50); // {columns, rows}; needs permissions.query
await pane.settings.get("key"); await pane.settings.all(); await pane.settings.set("key", value);

const stop = render(pane, { tile(el, pane) {...}, full(el, pane) {...} }, root);
```

`render` calls `tile` or `full` by the board's `mode`, again after every change (once per
burst of messages), and empties the element when the mode changes. What it returns stops
it when called; `.redraw()` draws again after your own data changed (a `query` answer, a
timer). With React, call
`createRoot(el).render(...)` from these. The types (`Props`, `Selection`, `BoardEvent`,
`Status`, `Rows`, `Channel`) are exported; `connect(channel)` takes a fake channel in tests.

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
| `found` | `found: {index, total}` or `null` | the filter box's counter ("3 matches"; `index` from 0, -1 for none); a user pane counts, it does not step |
| `history` | `req`, `turn` | the events of an older turn; answered by `reply` |
| `query` | `req`, `sql`, `params?`, `limit?` | read-only SQL (needs `permissions.query`, accepted); answered by `reply` with `{columns, rows}` |
| `settings.get` | `req`, `key?` | this pane's own settings (one key, or all) |
| `settings.set` | `req`, `key`, `value` | 64 KB in all, per pane |

From the board:

| type | fields | |
|---|---|---|
| `init` | `pane`, `props`, `slices`, `events`, `status`, `session` | the answer to `hello`, and again when the board shows another session: start over from it (the SDK does, and calls your listeners) |
| `props` | `props: {mode, size: {w, h}, visible, focused, zoomed, selection, filter, atLatest}` | when any changes (`size`: the pane's CSS px, title row included; `atLatest`: the pane is not paused, `following` before SDK 0.2.0) |
| `slice` | `name`, `value` | a slice whenever it changes: a list slice as `{entries: [...], ...its other fields}`, the others as they are |
| `events` | `events` | new events (when `slices` has `events`) |
| `status` | `status` | Claude's state (when `slices` has `status`) |
| `reply` | `req`, `value?`, `error?` | the answer to `history`, `query`, `settings.*` |
| `ping` | | answer with `pong` |

A minimal pane, without the SDK: a folder with this `manifest.json`

```json
{"id": "turn-count", "title": "Turn count", "kind": "passive", "slices": ["turns"],
 "version": "1.0.0", "tileThreshold": {"w": 200, "h": 100},
 "permissions": {"query": false, "network": []}}
```

and this `index.html` (a slice the board has nothing of yet is `null`, as `turns` is
right after the board connects):

```html
<!doctype html><meta charset="utf-8">
<div id="out">waiting</div>
<script>
const count = (turns) => `${turns?.entries.length ?? 0} turns`;
addEventListener("message", (e) => {
  const m = e.data;
  if (!m || m.ccboard !== 1) return;
  if (m.type === "ping") parent.postMessage({ccboard: 1, type: "pong"}, "*");
  if (m.type === "init") out.textContent = count(m.slices.turns);
  if (m.type === "slice" && m.name === "turns") out.textContent = count(m.value);
});
parent.postMessage({ccboard: 1, type: "hello"}, "*");
</script>
```
