import { act, cleanup, render } from "@testing-library/react";
import { useState } from "react";
import { afterEach, expect, test, vi } from "vitest";

import type { Selection } from "../store/store";
import {
  MARK_CAP,
  Marked,
  Needle,
  foundText,
  markTree,
  occurrences,
  previewWith,
  useFind,
  type Found,
} from "./find";
import { LeafContext, sendPaneKey } from "./paneKeys";

afterEach(cleanup);

test("occurrences: none for an empty needle, one after another, any case", () => {
  expect(occurrences("anything", "")).toEqual([]);
  // as many as the marks drawn: a match starts after the previous one ends (BRD-5)
  expect(occurrences("aaa", "aa")).toEqual([0]);
  expect(occurrences("aaaa", "aa")).toEqual([0, 2]);
  expect(occurrences("Make check; MAKE all", "make")).toEqual([0, 12]);
  expect(occurrences("no hit here", "zz")).toEqual([]);
  // a character that grows when lowercased keeps the offsets of the original text
  expect(occurrences("İx make", "make")).toEqual([3]);
  // a final sigma is a sigma (BRD-19): "ΟΔΟΣ" lowercases to "οδος"
  expect(occurrences("ΟΔΟΣ", "σ")).toEqual([3]);
  expect(occurrences("οδος", "Σ")).toEqual([3]);
  expect(occurrences("ΣΟΦΟΣ", "σοφος")).toEqual([0]);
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

test("Marked: the needle comes from the pane; as many marks as occurrences; no needle, no mark", () => {
  const { container } = render(
    <Needle.Provider value="aa">
      <Marked text="aaaa b" />
    </Needle.Provider>,
  );
  expect(container.querySelectorAll("mark").length).toBe(
    occurrences("aaaa b", "aa").length,
  );
  expect(container.textContent).toBe("aaaa b");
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

test("foundText: the counter's words", () => {
  expect(foundText({ index: 2, total: 12 })).toBe("3 of 12");
  expect(foundText({ index: -1, total: 12 })).toBe("12 matches");
  expect(foundText({ index: -1, total: 1 })).toBe("1 match");
  expect(foundText({ index: -1, total: 0 })).toBe("no matches");
});

interface Item {
  key: string;
  text: string;
  /** Collapsed: only the first line is drawn until it is expanded. */
  long?: boolean;
}

/** A stand-in list pane: rows with their text marked, find keys on its leaf. */
function List({
  items,
  filter,
  selection = null,
  setFound,
  onReveal,
}: {
  items: Item[];
  filter: string;
  selection?: Selection | null;
  setFound(f: Found | null): void;
  onReveal(i: number | null): void;
}) {
  const [open, setOpen] = useState(new Set<string>());
  const find = useFind({
    shown: items,
    keyOf: (it) => it.key,
    textOf: (it) => it.text,
    rowOf: (k) => `[data-k="${k}"]`,
    expand: (it) => setOpen((o) => new Set(o).add(it.key)),
    props: { filter, setFound, selection },
  });
  onReveal(find.reveal);
  return (
    <Needle.Provider value={filter}>
      <div ref={find.root}>
        {items.map((it) => (
          <div key={it.key} data-k={it.key}>
            <Marked
              text={
                it.long && !open.has(it.key) ? it.text.split("\n")[0] : it.text
              }
            />
          </div>
        ))}
      </div>
    </Needle.Provider>
  );
}

function setup(items: Item[], filter = "ab") {
  const target = new EventTarget();
  const setFound = vi.fn<(f: Found | null) => void>();
  const reveals: (number | null)[] = [];
  const view = (its: Item[], f: string, sel: Selection | null = null) => (
    <LeafContext.Provider value={target}>
      <List
        items={its}
        filter={f}
        selection={sel}
        setFound={setFound}
        onReveal={(i) => reveals.push(i)}
      />
    </LeafContext.Provider>
  );
  const r = render(view(items, filter));
  const key = (action: string) => act(() => sendPaneKey(target, action));
  const last = () => {
    const calls = setFound.mock.calls;
    return calls[calls.length - 1]?.[0];
  };
  const current = () => {
    const m = document.querySelector("mark.match.current");
    const row = m?.closest("[data-k]");
    return row
      ? [
          row.getAttribute("data-k"),
          Array.from(row.querySelectorAll("mark.match")).indexOf(m!),
        ]
      : null;
  };
  return {
    key,
    last,
    current,
    reveal: () => reveals[reveals.length - 1],
    rerender: (its: Item[], f = filter, sel: Selection | null = null) =>
      r.rerender(view(its, f, sel)),
  };
}

const ITEMS: Item[] = [
  { key: "a", text: "ab ab" },
  { key: "b", text: "none here" },
  { key: "c", text: "AB" },
];

test("useFind: counts, steps forward and back, wraps around", () => {
  const f = setup(ITEMS);
  expect(f.last()).toEqual({ index: -1, total: 3 });
  expect(f.current()).toBeNull();
  expect(f.reveal()).toBeNull();
  f.key("find_next");
  expect(f.last()).toEqual({ index: 0, total: 3 });
  expect(f.current()).toEqual(["a", 0]);
  expect(f.reveal()).toBe(0);
  f.key("find_next");
  expect(f.current()).toEqual(["a", 1]);
  f.key("find_next");
  expect(f.last()).toEqual({ index: 2, total: 3 });
  expect(f.current()).toEqual(["c", 0]);
  expect(f.reveal()).toBe(2);
  f.key("find_next"); // past the last: the first again
  expect(f.last()).toEqual({ index: 0, total: 3 });
  f.key("find_prev"); // before the first: the last
  expect(f.last()).toEqual({ index: 2, total: 3 });
  expect(f.current()).toEqual(["c", 0]);
});

test("useFind: prev before any step goes to the last; no filter, no count", () => {
  const f = setup(ITEMS);
  f.key("find_prev");
  expect(f.last()).toEqual({ index: 2, total: 3 });
  f.rerender(ITEMS, "");
  expect(f.last()).toBeNull();
  f.key("find_next"); // nothing to step through
  expect(f.last()).toBeNull();
  expect(f.current()).toBeNull();
});

test("useFind: the place survives new entries; a gone entry moves to the first match", () => {
  const f = setup(ITEMS);
  f.key("find_next");
  f.key("find_next");
  f.key("find_next"); // c
  f.rerender([{ key: "z", text: "ab first" }, ...ITEMS]);
  expect(f.last()).toEqual({ index: 3, total: 4 }); // still c, now the fourth
  expect(f.current()).toEqual(["c", 0]);
  f.rerender(ITEMS.filter((it) => it.key !== "c"));
  expect(f.last()).toEqual({ index: 0, total: 2 });
  expect(f.current()).toEqual(["a", 0]);
});

test("useFind: a new needle starts over; a selection takes the list back", () => {
  const f = setup(ITEMS);
  f.key("find_next");
  f.key("find_next");
  f.rerender(ITEMS, "none");
  expect(f.last()).toEqual({ index: -1, total: 1 });
  expect(f.current()).toBeNull();
  f.key("find_next");
  expect(f.current()).toEqual(["b", 0]);
  expect(f.reveal()).toBe(1);
  f.rerender(ITEMS, "none", { turn: 2, origin: "leaf:x" });
  expect(f.reveal()).toBeNull(); // the selection's own reveal applies again
  expect(f.current()).toEqual(["b", 0]); // the counter's place stays
});

test("useFind: a match in the hidden part of a collapsed entry opens it", () => {
  const f = setup([{ key: "l", text: "ab top\nmiddle\nab deep", long: true }]);
  expect(document.querySelectorAll("mark.match").length).toBe(1); // collapsed
  f.key("find_next");
  expect(f.current()).toEqual(["l", 0]);
  expect(document.querySelectorAll("mark.match").length).toBe(1); // still collapsed
  f.key("find_next");
  expect(document.querySelectorAll("mark.match").length).toBe(2); // opened
  expect(f.current()).toEqual(["l", 1]);
  expect(f.last()).toEqual({ index: 1, total: 2 });
});

/** A row that draws itself again on its own (as VirtualList's rows do on a scroll),
 * remounting its marks, while the pane above it does not render. */
let redrawRow: (() => void) | null = null;
function SelfRow({ text }: { text: string }) {
  const [gen, setGen] = useState(0);
  redrawRow = () => setGen((g) => g + 1);
  return <Marked key={gen} text={text} />;
}

function SelfList({ setFound }: { setFound(f: Found | null): void }) {
  const items = [{ key: "a", text: "ab one ab" }];
  const find = useFind({
    shown: items,
    keyOf: (it) => it.key,
    textOf: (it) => it.text,
    rowOf: (k) => `[data-k="${k}"]`,
    props: { filter: "ab", setFound, selection: null },
  });
  return (
    <Needle.Provider value="ab">
      <div ref={find.root}>
        {items.map((it) => (
          <div key={it.key} data-k={it.key}>
            <SelfRow text={it.text} />
          </div>
        ))}
      </div>
    </Needle.Provider>
  );
}

test("useFind: the current mark stays when its row draws itself again (BRD-9)", async () => {
  const target = new EventTarget();
  render(
    <LeafContext.Provider value={target}>
      <SelfList setFound={() => {}} />
    </LeafContext.Provider>,
  );
  act(() => sendPaneKey(target, "find_next"));
  act(() => sendPaneKey(target, "find_next"));
  const current = () =>
    Array.from(document.querySelectorAll("mark.match")).findIndex((m) =>
      m.classList.contains("current"),
    );
  expect(current()).toBe(1);
  // the observer reports the redraw in a microtask, after the render
  await act(async () => redrawRow!());
  expect(current()).toBe(1);
});
