import { cleanup, render } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import {
  MARK_CAP,
  Marked,
  Needle,
  markTree,
  occurrences,
  previewWith,
} from "./find";

afterEach(cleanup);

test("occurrences: none for an empty needle, overlapping ones, any case", () => {
  expect(occurrences("anything", "")).toEqual([]);
  expect(occurrences("aaa", "aa")).toEqual([0, 1]);
  expect(occurrences("Make check; MAKE all", "make")).toEqual([0, 12]);
  expect(occurrences("no hit here", "zz")).toEqual([]);
  // a character that grows when lowercased keeps the offsets of the original text
  expect(occurrences("İx make", "make")).toEqual([3]);
});

test("Marked: each match in a mark, the current one too, the rest as it was", () => {
  const { container } = render(
    <Marked text="Run make, then MAKE again" needle="make" current={1} />,
  );
  expect(container.textContent).toBe("Run make, then MAKE again");
  const marks = Array.from(container.querySelectorAll("mark"));
  expect(marks.map((m) => [m.textContent, m.className])).toEqual([
    ["make", "match"],
    ["MAKE", "match current"],
  ]);
});

test("Marked: the needle comes from the pane; overlaps join; no needle, no mark", () => {
  const { container } = render(
    <Needle.Provider value="aa">
      <Marked text="aaa b" />
    </Needle.Provider>,
  );
  expect(container.querySelectorAll("mark").length).toBe(1);
  expect(container.textContent).toBe("aaa b");
  cleanup();
  const plain = render(<Marked text="nothing to mark" />);
  expect(plain.container.querySelector("mark")).toBeNull();
});

test("Marked: at most MARK_CAP marks in one text", () => {
  const { container } = render(
    <Marked text={"e ".repeat(MARK_CAP + 50)} needle="e" />,
  );
  expect(container.querySelectorAll("mark").length).toBe(MARK_CAP);
  expect(container.textContent).toBe("e ".repeat(MARK_CAP + 50));
});

test("previewWith: a preview with a match stays; else its last line is the first hit", () => {
  expect(previewWith(["a make", "b"], ["c make"], "make")).toEqual({
    lines: ["a make", "b"],
    swapped: false,
  });
  expect(
    previewWith(["a", "b"], ["c", "  d make  ", "e make"], "MAKE"),
  ).toEqual({
    lines: ["a", "… d make"],
    swapped: true,
  });
  expect(previewWith([], ["only make"], "make")).toEqual({
    lines: ["… only make"],
    swapped: true,
  });
  expect(previewWith(["a"], ["b"], "make").swapped).toBe(false);
  expect(previewWith(["a"], ["make"], "").swapped).toBe(false);
});

interface Node {
  type: string;
  value?: string;
  tagName?: string;
  children?: Node[];
}
/** "text", "<mark>text</mark>": the tree as a string, for comparing. */
const html = (n: Node): string =>
  n.type === "text"
    ? (n.value ?? "")
    : n.tagName
      ? `<${n.tagName}>${(n.children ?? []).map(html).join("")}</${n.tagName}>`
      : (n.children ?? []).map(html).join("");

test("markTree: text nodes split around marks, inside code too, nothing else changed", () => {
  const tree: Node = {
    type: "root",
    children: [
      {
        type: "element",
        tagName: "p",
        children: [
          { type: "text", value: "say Hello and hello" },
          {
            type: "element",
            tagName: "code",
            children: [{ type: "text", value: "hello()" }],
          },
        ],
      },
      { type: "text", value: "no hit" },
    ],
  };
  markTree(tree, "hello");
  expect(html(tree)).toBe(
    "<p>say <mark>Hello</mark> and <mark>hello</mark><code><mark>hello</mark>()</code></p>no hit",
  );
  const empty: Node = {
    type: "root",
    children: [{ type: "text", value: "x" }],
  };
  markTree(empty, "");
  expect(html(empty)).toBe("x");
});
