import { expect, test } from "vitest";

import { PRESETS, leaves, neighbour, parse, withSize } from "./tree";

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
  expect(parse({ split: "down", first: { view: "a" } })).toBeNull();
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
});
