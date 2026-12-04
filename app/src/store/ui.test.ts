import { afterEach, expect, test } from "vitest";

import {
  changeView,
  removeLeaf,
  splitLeaf,
  swapLeaves,
  type LayoutNode,
} from "../layout/tree";
import { resetUi, setLayout, useUi } from "./ui";

afterEach(resetUi);

/** Commands on the left ("f"), diffs on the right ("s"); "make" filters commands. */
function start(): LayoutNode {
  const tree: LayoutNode = {
    split: "right",
    size: 0.5,
    first: { view: "commands" },
    second: { view: "diffs" },
  };
  setLayout(tree, "test");
  useUi.setState({ filters: { f: "make" }, filterOpen: "f" });
  return tree;
}

test("move a pane: the filter stays with its view (BRD-3)", () => {
  const tree = start();
  setLayout(swapLeaves(tree, "f", "s"), undefined, "s");
  // commands is now on the right, with its filter and its open box
  expect(useUi.getState().filters).toEqual({ s: "make" });
  expect(useUi.getState().filterOpen).toBe("s");
});

test("change a pane's view: the new view starts without the filter (BRD-3)", () => {
  const tree = start();
  setLayout(changeView(tree, "f", "messages"), undefined, "f");
  expect(useUi.getState().filters).toEqual({});
  expect(useUi.getState().filterOpen).toBeNull();
});

test("close a pane: its neighbour does not take its filter (BRD-3)", () => {
  const tree = start();
  setLayout(removeLeaf(tree, "f")!);
  // diffs now fills the board at "": it had no filter and has none
  expect(useUi.getState().filters).toEqual({});
  expect(useUi.getState().filterOpen).toBeNull();
});

test("split a pane: the filter goes with the pane into its half (BRD-3)", () => {
  const tree = start();
  const next = splitLeaf(tree, "f", "left", "turns");
  setLayout(next.tree, undefined, next.path);
  // commands moved from "f" to "fs"; the new turns pane at "ff" has no filter
  expect(useUi.getState().filters).toEqual({ fs: "make" });
  expect(useUi.getState().filterOpen).toBe("fs");
});

test("two panes of one view: each keeps its own filter where it stays (BRD-3)", () => {
  const tree: LayoutNode = {
    split: "right",
    size: 0.5,
    first: { view: "commands" },
    second: {
      split: "down",
      size: 0.5,
      first: { view: "commands" },
      second: { view: "diffs" },
    },
  };
  setLayout(tree, "test");
  useUi.setState({ filters: { f: "make", sf: "test" }, filterOpen: null });
  setLayout(changeView(tree, "ss", "turns"));
  expect(useUi.getState().filters).toEqual({ f: "make", sf: "test" });
});
