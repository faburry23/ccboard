// The key registry (PLAN 3.4): every key has an id, a default, a description and a
// scope. Only changed keys are stored. Clash rules:
//   1. two actions in the same scope may not share a key;
//   2. a board key may not equal a pane or entries key (the pane's would hide it);
//   3. an entries key may not equal a pane key (an entry almost always has focus);
//   4. except that two actions both still at their defaults may overlap;
//   5. fixed keys cannot be assigned.

export type Scope = "board" | "pane" | "entries";

export interface KeyDef {
  id: string;
  key: string;
  what: string;
  scope: Scope;
  /** For pane keys: the panes that handle it. */
  panes?: string[];
  /** Cannot be changed. */
  fixed?: boolean;
}

/** Key ids renamed before v1, old to new: a saved change under the old id still applies
 * (DECISIONS 2026-12-09: "follow" is the sessions' word, the panes' action is catch_up). */
const RENAMED: Record<string, string> = { follow: "catch_up" };

/** The saved key changes with renamed ids moved to their new id (a change already saved
 * under the new id wins). */
export function migrateKeys(
  changes: Record<string, string>,
): Record<string, string> {
  const out: Record<string, string> = {};
  for (const [id, key] of Object.entries(changes)) {
    const now = RENAMED[id];
    if (now == null) out[id] = key;
    else if (!(now in changes)) out[now] = key;
  }
  return out;
}

export const DEFAULT_KEYS: KeyDef[] = [
  {
    id: "zoom",
    key: "z",
    what: "zoom the focused pane / back",
    scope: "board",
  },
  {
    id: "back",
    key: "Escape",
    what: "leave zoom, clear filter, close dialogs",
    scope: "board",
    fixed: true,
  },
  {
    id: "prev_turn",
    key: "[",
    what: "move the selection one turn back",
    scope: "board",
  },
  {
    id: "next_turn",
    key: "]",
    what: "move the selection one turn forward",
    scope: "board",
  },
  {
    id: "catch_up",
    key: "f",
    what: "catch up: every paused pane back to the latest",
    scope: "board",
  },
  {
    id: "follow_newest",
    key: "F",
    what: "follow the newest session (and unpin)",
    scope: "board",
  },
  {
    id: "filter",
    key: "/",
    what: "filter box in the focused pane",
    scope: "board",
  },
  { id: "copy", key: "y", what: "copy the entry", scope: "board" },
  {
    id: "copy_more",
    key: "Y",
    what: "copy its output or diff",
    scope: "board",
  },
  { id: "mark", key: "b", what: "bookmark the selected turn", scope: "board" },
  {
    id: "next_mark",
    key: "B",
    what: "select the next bookmark",
    scope: "board",
  },
  { id: "export", key: "e", what: "export dialog", scope: "board" },
  {
    id: "pane_menu",
    key: "Ctrl+p",
    what: "pane menu: add, change, move, close, zoom, layouts",
    scope: "board",
  },
  {
    id: "close_pane",
    key: "Ctrl+w",
    what: "close the focused pane",
    scope: "board",
  },
  { id: "settings", key: ",", what: "settings screen", scope: "board" },
  { id: "sessions", key: "s", what: "sessions screen", scope: "board" },
  { id: "help", key: "?", what: "the help screen", scope: "board" },
  {
    id: "copy_board",
    key: "Ctrl+y",
    what: "copy the board as text",
    scope: "board",
  },
  {
    id: "search",
    key: "S",
    what: "search every recorded session",
    scope: "board",
  },
  {
    id: "replay_pause",
    key: " ",
    what: "replay: pause or resume",
    scope: "board",
  },
  {
    id: "focus_left",
    key: "Alt+ArrowLeft",
    what: "focus the pane on the left",
    scope: "board",
    fixed: true,
  },
  {
    id: "focus_right",
    key: "Alt+ArrowRight",
    what: "focus the pane on the right",
    scope: "board",
    fixed: true,
  },
  {
    id: "focus_up",
    key: "Alt+ArrowUp",
    what: "focus the pane above",
    scope: "board",
    fixed: true,
  },
  {
    id: "focus_down",
    key: "Alt+ArrowDown",
    what: "focus the pane below",
    scope: "board",
    fixed: true,
  },
  {
    id: "resize_left",
    key: "Ctrl+Alt+ArrowLeft",
    what: "shrink the focused pane sideways (5 %)",
    scope: "board",
    fixed: true,
  },
  {
    id: "resize_right",
    key: "Ctrl+Alt+ArrowRight",
    what: "widen the focused pane (5 %)",
    scope: "board",
    fixed: true,
  },
  {
    id: "resize_up",
    key: "Ctrl+Alt+ArrowUp",
    what: "shrink the focused pane in height (5 %)",
    scope: "board",
    fixed: true,
  },
  {
    id: "resize_down",
    key: "Ctrl+Alt+ArrowDown",
    what: "make the focused pane taller (5 %)",
    scope: "board",
    fixed: true,
  },
  {
    id: "next_entry",
    key: "ArrowDown",
    what: "select the next entry in the pane",
    scope: "entries",
    fixed: true,
  },
  {
    id: "prev_entry",
    key: "ArrowUp",
    what: "select the previous entry in the pane",
    scope: "entries",
    fixed: true,
  },
  {
    id: "expand",
    key: "Enter",
    what: "expand or collapse the entry",
    scope: "entries",
  },
  {
    id: "sync",
    key: "g",
    what: "show the selected entry in the other panes",
    scope: "entries",
  },
  {
    id: "select",
    key: "click",
    what: "select the entry",
    scope: "entries",
    fixed: true,
  },
  {
    id: "open_editor",
    key: "Ctrl+o",
    what: "open the file in your editor (files, diffs, commands)",
    scope: "entries",
  },
  {
    id: "toggle_done",
    key: "d",
    what: "show finished or cleared items",
    scope: "pane",
    panes: ["todos", "tasks", "errors"],
  },
  {
    id: "ack",
    key: "c",
    what: "clear: hide what is shown now, as seen",
    scope: "pane",
    panes: ["errors", "tasks"],
  },
  {
    id: "todo_sort",
    key: "o",
    what: "by priority or by number",
    scope: "pane",
    panes: ["todos"],
  },
  {
    id: "failures_only",
    key: "x",
    what: "only failures",
    scope: "pane",
    panes: ["commands", "tasks"],
  },
  {
    id: "diff_side",
    key: "v",
    what: "side by side or unified",
    scope: "pane",
    panes: ["diffs"],
  },
  {
    id: "notes_toggle",
    key: "n",
    what: "show progress notes",
    scope: "pane",
    panes: ["messages"],
  },
  {
    id: "files_touched",
    key: "t",
    what: "touched files only",
    scope: "pane",
    panes: ["files"],
  },
  {
    id: "files_view",
    key: "v",
    what: "the file or its changes",
    scope: "pane",
    panes: ["files"],
  },
  {
    id: "files_history",
    key: "h",
    what: "the file's versions",
    scope: "pane",
    panes: ["files"],
  },
  {
    id: "find_next",
    key: "Ctrl+g",
    what: "the next match of the filter",
    scope: "pane",
    panes: ["commands", "diffs", "messages", "errors", "turns"],
  },
  {
    id: "find_prev",
    key: "Ctrl+Shift+g",
    what: "the previous match of the filter",
    scope: "pane",
    panes: ["commands", "diffs", "messages", "errors", "turns"],
  },
  {
    id: "new_entry",
    key: "Ctrl+n",
    what: "new timestamped entry",
    scope: "pane",
    panes: ["notes"],
  },
];

/** Keys the board or the system needs for itself. */
export function isFixedKey(key: string): boolean {
  const k = key.toLowerCase();
  const fixed = [
    "escape",
    "tab",
    "home",
    "end",
    "pageup",
    "pagedown",
    "ctrl+c",
    "ctrl+q",
    "cmd+q",
    "cmd+w",
  ];
  return fixed.includes(k) || /(^|\+)arrow(left|right|up|down)$/.test(k);
}

export type Changes = Record<string, string>;

export function defOf(
  id: string,
  defs: KeyDef[] = DEFAULT_KEYS,
): KeyDef | undefined {
  return defs.find((d) => d.id === id);
}

/** The key an action uses now. */
export function current(
  id: string,
  changes: Changes,
  defs: KeyDef[] = DEFAULT_KEYS,
): string {
  return changes[id] ?? defOf(id, defs)?.key ?? "";
}

/** How a key reads in a hint: "Alt+←" for "Alt+ArrowLeft". */
export function shown(key: string): string {
  if (key === " ") return "space";
  return key
    .replace("ArrowLeft", "←")
    .replace("ArrowRight", "→")
    .replace("ArrowUp", "↑")
    .replace("ArrowDown", "↓");
}

/** The hint text for an action, with its current key. */
export function hint(
  id: string,
  changes: Changes,
  defs: KeyDef[] = DEFAULT_KEYS,
): string {
  return shown(current(id, changes, defs));
}

function share(a: KeyDef, b: KeyDef): boolean {
  if (a.scope !== b.scope) return false;
  if (a.scope !== "pane") return true;
  return (a.panes ?? []).some((p) => (b.panes ?? []).includes(p));
}

function hides(a: KeyDef, b: KeyDef): boolean {
  const pair = [a.scope, b.scope].sort().join("/");
  return (
    pair === "board/pane" || pair === "board/entries" || pair === "entries/pane"
  );
}

/** Why `id` may not use `key`, or null when it may. */
export function clash(
  id: string,
  key: string,
  changes: Changes,
  defs: KeyDef[] = DEFAULT_KEYS,
): string | null {
  const me = defOf(id, defs);
  if (!me) return `no action ${id}`;
  if (me.fixed) return `${id} cannot be changed`;
  if (isFixedKey(key)) return `${key} is kept for the board itself`;
  const next = { ...changes, [id]: key };
  for (const other of defs) {
    if (other.id === id || current(other.id, next, defs) !== key) continue;
    const bothDefault =
      !(id in next && next[id] !== me.key) &&
      !(other.id in next && next[other.id] !== other.key);
    if (bothDefault) continue;
    if (share(me, other))
      return `${key} is already ${other.id} (${other.what})`;
    if (hides(me, other))
      return `${key} is ${other.id} (${other.scope}); one would hide the other`;
  }
  return null;
}

/** Only the changes that differ from the defaults (what is stored). */
export function changesToStore(
  changes: Changes,
  defs: KeyDef[] = DEFAULT_KEYS,
): Changes {
  const out: Changes = {};
  for (const [id, key] of Object.entries(changes)) {
    const d = defOf(id, defs);
    if (d && !d.fixed && d.key !== key) out[id] = key;
  }
  return out;
}

/** A keyboard event as a key name: "z", "Y", "Ctrl+n", "Alt+ArrowLeft", "Enter". On
 * keyboards where a character needs Option (a Spanish Mac types `[` as Option+`), the
 * Option is part of typing it, not a chord: a printable key with Alt alone is that
 * character (found 2026-12-01: `[` and `]` did nothing on the owner's keyboard). */
export function keyName(e: {
  key: string;
  ctrlKey?: boolean;
  altKey?: boolean;
  metaKey?: boolean;
  shiftKey?: boolean;
}): string {
  const printable = e.key.length === 1;
  if (printable && e.altKey && !e.ctrlKey && !e.metaKey) return e.key;
  const mods = [
    e.metaKey ? "Cmd" : "",
    e.ctrlKey ? "Ctrl" : "",
    e.altKey ? "Alt" : "",
  ].filter(Boolean);
  // Shift is part of a letter's chord with Ctrl or Cmd (Ctrl+Shift+g is not Ctrl+g, 9.9b);
  // alone it makes the capital, and with a symbol it is how the symbol is typed
  const letter = printable && e.key.toLowerCase() !== e.key.toUpperCase();
  if (e.shiftKey && (!printable || (letter && mods.length))) mods.push("Shift");
  const key = printable && mods.length ? e.key.toLowerCase() : e.key;
  return [...mods, key].join("+");
}

/** The action a key triggers: the focused pane's own key when that pane handles it, else
 * the board's, else an entries key. */
export function actionFor(
  key: string,
  changes: Changes,
  pane: string | null,
  defs: KeyDef[] = DEFAULT_KEYS,
): string | null {
  const live = defs.filter((d) => current(d.id, changes, defs) === key);
  const paneHit = live.find(
    (d) => d.scope === "pane" && pane != null && (d.panes ?? []).includes(pane),
  );
  return (
    (
      paneHit ??
      live.find((d) => d.scope === "board") ??
      live.find((d) => d.scope === "entries")
    )?.id ?? null
  );
}
