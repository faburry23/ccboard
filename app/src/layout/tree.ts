// The layout tree (PLAN 9.3), in the reference's format so saved layouts keep working:
//   {"split": "right"|"down", "size": 0.6, "first": <node>, "second": <node>}
//   {"view": "commands", "args": {}}
// `right` puts first on the left, `down` first on top; `size` is the first child's share.

export interface LeafNode {
  view: string;
  args?: Record<string, unknown>;
}

export interface SplitNode {
  split: "right" | "down";
  size: number;
  first: LayoutNode;
  second: LayoutNode;
}

export type LayoutNode = LeafNode | SplitNode;

/** A node's place: "f" and "s" steps from the root ("" is the root). */
export type Path = string;

export const isSplit = (n: LayoutNode): n is SplitNode => "split" in n;

/** `ccview todos --bell` (a layout saved by the previous tool) → its view and flags. */
function fromCommand(run: string): LeafNode | null {
  const words = run.trim().split(/\s+/);
  if (words.length < 2 || words[0] !== "ccview") return null;
  const flags: Record<string, string> = {
    "--bell": "bell",
    "--tail": "tail",
    "--no-status": "no_status",
  };
  const args: Record<string, unknown> = {};
  for (let i = 2; i < words.length; i++) {
    if (words[i] === "--idle" && i + 1 < words.length) {
      const n = Number(words[++i]);
      if (Number.isFinite(n)) args.idle = n;
    } else if (flags[words[i]]) args[flags[words[i]]] = true;
  }
  return Object.keys(args).length
    ? { view: words[1], args }
    : { view: words[1] };
}

/** A tree from JSON, or null when it is not one. Sizes are kept between 0.05 and 0.95.
 * Leaves saved by the previous tool are converted: `{"run": "ccview <view> ..."}` becomes
 * that view; a `{"claude": true}` leaf (its terminal) is dropped with its split. */
export function parse(raw: unknown): LayoutNode | null {
  if (!raw || typeof raw !== "object") return null;
  const o = raw as Record<string, unknown>;
  if (typeof o.view === "string") {
    const args =
      o.args && typeof o.args === "object"
        ? (o.args as Record<string, unknown>)
        : undefined;
    return args ? { view: o.view, args } : { view: o.view };
  }
  if (typeof o.run === "string") return fromCommand(o.run);
  if (o.split !== "right" && o.split !== "down") return null;
  const first = parse(o.first);
  const second = parse(o.second);
  if (!first || !second) return first ?? second;
  const size =
    typeof o.size === "number" && Number.isFinite(o.size)
      ? Math.min(0.95, Math.max(0.05, o.size))
      : 0.5;
  return { split: o.split, size, first, second };
}

/** Every leaf with its path, in reading order. */
export function leaves(
  n: LayoutNode,
  path: Path = "",
): { path: Path; leaf: LeafNode }[] {
  if (!isSplit(n)) return [{ path, leaf: n }];
  return [...leaves(n.first, path + "f"), ...leaves(n.second, path + "s")];
}

export function nodeAt(n: LayoutNode, path: Path): LayoutNode | null {
  let cur: LayoutNode = n;
  for (const step of path) {
    if (!isSplit(cur)) return null;
    cur = step === "f" ? cur.first : cur.second;
  }
  return cur;
}

/** The tree with one split's size changed. */
export function withSize(n: LayoutNode, path: Path, size: number): LayoutNode {
  if (!isSplit(n)) return n;
  if (path === "") return { ...n, size: Math.min(0.95, Math.max(0.05, size)) };
  const [step, rest] = [path[0], path.slice(1)];
  return step === "f"
    ? { ...n, first: withSize(n.first, rest, size) }
    : { ...n, second: withSize(n.second, rest, size) };
}

/** The focused leaf grows by `delta` along an axis (the reference's `resize`, adapted to
 * `size` being the first child's share): the nearest split above the leaf on that axis
 * moves its divider. Sizes stay between 0.1 and 0.9, and between `minOf(split)` and
 * `1 - minOf(split)` when given (the 120 × 80 px a divider drag keeps, as a share of that
 * split on screen; review B.5). No such split, or no room: the same tree. */
export function resizeLeaf(
  n: LayoutNode,
  path: Path,
  axis: "right" | "down",
  delta: number,
  minOf: (split: Path) => number = () => 0,
): LayoutNode {
  for (let i = path.length - 1; i >= 0; i--) {
    const at = path.slice(0, i);
    const split = nodeAt(n, at);
    if (!split || !isSplit(split) || split.split !== axis) continue;
    const grow = path[i] === "f" ? delta : -delta;
    const size = Math.round((split.size + grow) * 1000) / 1000;
    const min = Math.max(0.1, minOf(at));
    const max = Math.min(0.9, 1 - minOf(at));
    if (min > max) return n; // the split is too small for two panes: leave it
    const clamped = Math.min(max, Math.max(min, size));
    return clamped === split.size ? n : withSize(n, at, clamped);
  }
  return n;
}

const leaf = (view: string): LeafNode => ({ view });
const row = (views: string[]): LayoutNode =>
  views.length === 1
    ? leaf(views[0])
    : {
        split: "right",
        size: 1 / views.length,
        first: leaf(views[0]),
        second: row(views.slice(1)),
      };
const rows = (grid: string[][]): LayoutNode =>
  grid.length === 1
    ? row(grid[0])
    : {
        split: "down",
        size: 1 / grid.length,
        first: row(grid[0]),
        second: rows(grid.slice(1)),
      };

/** The layouts that ship with the board. */
export const PRESETS: Record<string, LayoutNode> = {
  one: leaf("commands"),
  two: row(["commands", "diffs"]),
  four: rows([
    ["commands", "diffs"],
    ["messages", "todos"],
  ]),
  eight: rows([
    ["commands", "diffs", "todos", "questions"],
    ["messages", "tests", "cost", "errors"],
  ]),
  twelve: rows([
    ["commands", "diffs", "todos", "questions"],
    ["messages", "tests", "cost", "errors"],
    ["turns", "files", "tasks", "context"],
  ]),
  default: rows([
    ["commands", "diffs", "todos"],
    ["messages", "tests", "cost"],
  ]),
};

/** Whether `name` is a preset: one of its own keys, not "constructor" or "__proto__",
 * which `in` also finds (review BRD-14: `#layout/constructor` broke the board). */
export const isPreset = (name: string): boolean =>
  Object.prototype.hasOwnProperty.call(PRESETS, name);

export interface Rect {
  x: number;
  y: number;
  w: number;
  h: number;
}

/** Each leaf's rectangle in a unit square, for moving focus between neighbours. */
export function rects(
  n: LayoutNode,
  r: Rect = { x: 0, y: 0, w: 1, h: 1 },
  path: Path = "",
): Map<Path, Rect> {
  if (!isSplit(n)) return new Map([[path, r]]);
  const [a, b]: [Rect, Rect] =
    n.split === "right"
      ? [
          { ...r, w: r.w * n.size },
          { ...r, x: r.x + r.w * n.size, w: r.w * (1 - n.size) },
        ]
      : [
          { ...r, h: r.h * n.size },
          { ...r, y: r.y + r.h * n.size, h: r.h * (1 - n.size) },
        ];
  return new Map([
    ...rects(n.first, a, path + "f"),
    ...rects(n.second, b, path + "s"),
  ]);
}

/** Every leaf in reading order: row by row from the top, left to right. */
export function readingOrder(n: LayoutNode): Path[] {
  const all = [...rects(n)];
  const row = (r: Rect) => Math.round((r.y + r.h / 2) * 1000);
  return all
    .sort(([, a], [, b]) => row(a) - row(b) || a.x - b.x)
    .map(([path]) => path);
}

/** Where the focus goes from `from` in a direction: the leaf beside it, and with none
 * there (an edge of the board) on in reading order, right and down to the next pane, left
 * and up to the previous one, around the board, so one arrow held down visits every pane
 * (the owner, 2026-12-01: a custom layout left panes unreachable). Moving a pane uses
 * `neighbour`, which stays strict. */
export function focusFrom(
  n: LayoutNode,
  from: Path,
  dir: "left" | "right" | "up" | "down",
): Path {
  const beside = neighbour(n, from, dir);
  if (beside !== from) return beside;
  const order = readingOrder(n);
  const i = order.indexOf(from);
  if (i < 0 || order.length < 2) return from;
  const step = dir === "right" || dir === "down" ? 1 : -1;
  return order[(i + step + order.length) % order.length];
}

/** The leaf next to `from` in a direction, or `from` when there is none. */
export function neighbour(
  n: LayoutNode,
  from: Path,
  dir: "left" | "right" | "up" | "down",
): Path {
  const all = rects(n);
  const me = all.get(from);
  if (!me) return leaves(n)[0]?.path ?? "";
  const [cx, cy] = [me.x + me.w / 2, me.y + me.h / 2];
  let best: [number, Path] | null = null;
  for (const [path, r] of all) {
    if (path === from) continue;
    const [x, y] = [r.x + r.w / 2, r.y + r.h / 2];
    const ok =
      dir === "left"
        ? r.x + r.w <= me.x + 1e-9
        : dir === "right"
          ? r.x >= me.x + me.w - 1e-9
          : dir === "up"
            ? r.y + r.h <= me.y + 1e-9
            : r.y >= me.y + me.h - 1e-9;
    if (!ok) continue;
    const d = Math.hypot(x - cx, y - cy);
    if (!best || d < best[0]) best = [d, path];
  }
  return best ? best[1] : from;
}

export type Side = "left" | "right" | "up" | "down";

/** The tree with the node at `path` replaced. */
export function replaceAt(
  n: LayoutNode,
  path: Path,
  node: LayoutNode,
): LayoutNode {
  if (path === "") return node;
  if (!isSplit(n)) return n;
  const [step, rest] = [path[0], path.slice(1)];
  return step === "f"
    ? { ...n, first: replaceAt(n.first, rest, node) }
    : { ...n, second: replaceAt(n.second, rest, node) };
}

/** Halve the leaf at `path`: a new pane with `view` goes on `side` of it (the reference's
 * `split_leaf`). Returns the tree and the new leaf's path. */
export function splitLeaf(
  n: LayoutNode,
  path: Path,
  side: Side,
  view: string,
): { tree: LayoutNode; path: Path } {
  const old = nodeAt(n, path);
  if (!old || isSplit(old)) return { tree: n, path };
  const split = side === "left" || side === "right" ? "right" : "down";
  const before = side === "left" || side === "up";
  const node: SplitNode = before
    ? { split, size: 0.5, first: { view }, second: old }
    : { split, size: 0.5, first: old, second: { view } };
  return { tree: replaceAt(n, path, node), path: path + (before ? "f" : "s") };
}

/** The tree without the leaf at `path`: its sibling takes the split's place (the
 * reference's `remove_leaf`). Null when it was the last leaf. */
export function removeLeaf(n: LayoutNode, path: Path): LayoutNode | null {
  if (path === "") return null;
  const parentPath = path.slice(0, -1);
  const parent = nodeAt(n, parentPath);
  if (!parent || !isSplit(parent)) return n;
  const sibling = path.endsWith("f") ? parent.second : parent.first;
  return replaceAt(n, parentPath, sibling);
}

/** The leaf at `path` showing another view, its options starting fresh. */
export function changeView(
  n: LayoutNode,
  path: Path,
  view: string,
): LayoutNode {
  const old = nodeAt(n, path);
  if (!old || isSplit(old)) return n;
  return replaceAt(n, path, { view });
}

/** The two leaves exchanged (the reference's `swap`). */
export function swapLeaves(n: LayoutNode, a: Path, b: Path): LayoutNode {
  const la = nodeAt(n, a);
  const lb = nodeAt(n, b);
  if (!la || !lb || isSplit(la) || isSplit(lb) || a === b) return n;
  return replaceAt(replaceAt(n, a, lb), b, la);
}
