import { expect, test } from "vitest";

import {
  resizeLeaf,
  PRESETS,
  changeView,
  leaves,
  focusFrom,
  neighbour,
  readingOrder,
  nodeAt,
  parse,
  removeLeaf,
  splitLeaf,
  swapLeaves,
  withSize,
  type LayoutNode,
  type SplitNode,
} from "./tree";

test("the owner's layout loads and saves unchanged", () => {
  const owner = {
    split: "right",
    size: 0.6,
    first: { view: "commands" },
    second: {
      split: "down",
      size: 0.5,
      first: { view: "diffs" },
      second: { view: "todos", args: {} },
    },
  };
  const tree = parse(owner);
  expect(tree).toEqual(owner);
  expect(parse(JSON.parse(JSON.stringify(tree)))).toEqual(owner);
  expect(leaves(tree!).map((l) => [l.path, l.leaf.view])).toEqual([
    ["f", "commands"],
    ["sf", "diffs"],
    ["ss", "todos"],
  ]);
});

test("bad trees are refused and sizes are kept sane", () => {
  expect(
    parse({ split: "sideways", first: { view: "a" }, second: { view: "b" } }),
  ).toBeNull();
  // a split with one usable side is that side (as the previous tool did)
  expect(parse({ split: "down", first: { view: "a" } })).toEqual({ view: "a" });
  expect(parse(null)).toBeNull();
  expect(
    parse({
      split: "down",
      size: 7,
      first: { view: "a" },
      second: { view: "b" },
    }),
  ).toMatchObject({ size: 0.95 });
  expect(withSize(PRESETS.two, "", 0.3)).toMatchObject({ size: 0.3 });
});

test("presets", () => {
  const count = (name: string) => leaves(PRESETS[name]).length;
  expect([
    count("one"),
    count("two"),
    count("four"),
    count("eight"),
    count("twelve"),
    count("default"),
  ]).toEqual([1, 2, 4, 8, 12, 6]);
  expect(leaves(PRESETS.default).map((l) => l.leaf.view)).toEqual([
    "commands",
    "diffs",
    "todos",
    "messages",
    "tests",
    "cost",
  ]);
});

test("focus moves to the neighbour", () => {
  const t = PRESETS.default;
  const path = (view: string) =>
    leaves(t).find((l) => l.leaf.view === view)!.path;
  expect(neighbour(t, path("commands"), "right")).toBe(path("diffs"));
  expect(neighbour(t, path("commands"), "down")).toBe(path("messages"));
  expect(neighbour(t, path("cost"), "up")).toBe(path("todos"));
  expect(neighbour(t, path("commands"), "left")).toBe(path("commands"));
  // the focus, at an edge, goes on in reading order, around the board
  const order = readingOrder(t);
  expect(order[0]).toBe(path("commands"));
  expect(focusFrom(t, path("commands"), "right")).toBe(path("diffs"));
  expect(focusFrom(t, path("commands"), "left")).toBe(order[order.length - 1]);
  expect(focusFrom(t, order[order.length - 1], "right")).toBe(order[0]);
  // right, held down, visits every pane once
  const seen: string[] = [];
  let at = order[0];
  for (let i = 0; i < order.length; i++) {
    seen.push(at);
    at = focusFrom(t, at, "right");
  }
  expect([...seen].sort()).toEqual([...order].sort());
  expect(at).toBe(order[0]);
});

test("leaves saved by the previous tool are converted", () => {
  expect(
    parse({ run: "ccview commands --tail --idle 7 --no-status --project x" }),
  ).toEqual({
    view: "commands",
    args: { tail: true, idle: 7, no_status: true },
  });
  expect(parse({ run: "htop" })).toBeNull();
  expect(
    parse({
      split: "right",
      first: { claude: true },
      second: { view: "diffs" },
    }),
  ).toEqual({ view: "diffs" });
});

test("add, change, move and close panes (the pane menu)", () => {
  const two = PRESETS.two; // commands | diffs
  const { tree: three, path } = splitLeaf(two, "s", "down", "todos");
  expect(path).toBe("ss");
  expect(leaves(three).map((l) => l.leaf.view)).toEqual([
    "commands",
    "diffs",
    "todos",
  ]);
  expect(nodeAt(three, "s")).toMatchObject({ split: "down", size: 0.5 });
  // the new pane left of a leaf comes first
  expect(splitLeaf(two, "f", "left", "cost").path).toBe("ff");
  expect(leaves(splitLeaf(two, "f", "up", "cost").tree)[0].leaf.view).toBe(
    "cost",
  );
  expect(changeView(three, "ss", "tests")).toEqual(
    splitLeaf(two, "s", "down", "tests").tree,
  );
  expect(leaves(swapLeaves(three, "f", "ss")).map((l) => l.leaf.view)).toEqual([
    "todos",
    "diffs",
    "commands",
  ]);
  // closing a leaf gives its place to the sibling; the last leaf cannot go
  expect(removeLeaf(three, "ss")).toEqual(two);
  expect(removeLeaf(three, "f")).toEqual({
    split: "down",
    size: 0.5,
    first: { view: "diffs" },
    second: { view: "todos" },
  });
  expect(removeLeaf({ view: "commands" }, "")).toBeNull();
  // a split path is left alone
  expect(splitLeaf(three, "s", "right", "x").tree).toBe(three);
  expect(changeView(three, "s", "x")).toBe(three);
});

test("keyboard resize: the focused pane grows on its axis (additions 9.3)", () => {
  const t = PRESETS.two; // commands | diffs, size 0.5
  const size = (n: LayoutNode) => (n as SplitNode).size;
  expect(size(resizeLeaf(t, "f", "right", 0.05))).toBe(0.55);
  expect(size(resizeLeaf(t, "s", "right", 0.05))).toBe(0.45);
  let big = t;
  for (let i = 0; i < 20; i++) big = resizeLeaf(big, "f", "right", 0.05);
  expect(size(big)).toBe(0.9);
  expect(resizeLeaf(t, "f", "down", 0.05)).toBe(t); // no split on that axis
  // review B.5: the on-screen minimum (120 px of a 400 px split = 0.3) clamps both ways
  const min = () => 0.3;
  let grown = t;
  for (let i = 0; i < 20; i++)
    grown = resizeLeaf(grown, "f", "right", 0.05, min);
  expect(size(grown)).toBe(0.7);
  let shrunk = t;
  for (let i = 0; i < 20; i++)
    shrunk = resizeLeaf(shrunk, "f", "right", -0.05, min);
  expect(size(shrunk)).toBe(0.3);
  // a split too small for two panes is left alone
  expect(resizeLeaf(t, "f", "right", 0.05, () => 0.6)).toBe(t);
  // four: rows of columns; Down on a leaf in the first row moves the row divider
  const four = PRESETS.four;
  expect(size(resizeLeaf(four, "ff", "down", 0.05))).toBe(0.55);
  expect(size((resizeLeaf(four, "ff", "right", 0.05) as SplitNode).first)).toBe(
    0.55,
  );
});
