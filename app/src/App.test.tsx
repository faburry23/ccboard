import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import App from "./App";
import { useNotice } from "./lib/notice";
import frames from "../../tests/fixtures/frames/mixed.json";
import {
  PRESETS,
  changeView,
  leaves,
  readingOrder,
  type SplitNode,
} from "./layout/tree";
import { register } from "./panes/registry";
import { PANES } from "./panes/registry";
import { BoardContext } from "./shell/context";
import { LAYOUT_WAIT_MS, Shell } from "./shell/Shell";
import { modeFor } from "./shell/PaneFrame";
import { applyFrame } from "./store/apply";
import { resetBoard, useBoard, type BoardState } from "./store/store";
import type { ClientFrame, ServerFrame } from "./store/types";
import { resetUi, setLayout, useUi } from "./store/ui";
import { attach } from "./transport/connect";
import { FakeTransport } from "./transport/fake";
import type { PaneProps } from "./panes/types";

afterEach(() => {
  cleanup();
  useNotice.setState(null, true);
  resetBoard();
  resetUi();
  for (const k of Object.keys(PANES)) delete PANES[k];
  // a test that set `?app=1` and then failed would leave it for the next ones
  window.history.replaceState(null, "", "/");
});

/** A fixed "now": a test never reads the clock (CLAUDE.md; review BRD-23). */
const NOW = 1_800_000_000_000;

const applyFrameTo = (s: BoardState, f: ServerFrame) => applyFrame(s, f, NOW);

function frameViews(): string[] {
  return Array.from(document.querySelectorAll("[data-view]")).map(
    (e) => e.getAttribute("data-view") ?? "",
  );
}

test("with recorded frames: the strip and the default layout's frames", () => {
  const t = new FakeTransport(frames as ServerFrame[]);
  attach(t);
  t.connect();
  t.push({
    type: "status",
    sub: "main",
    state: "your_turn",
    detail: null,
    since: null,
    doing: "",
  });
  render(<App />);
  expect(screen.getByTestId("strip").textContent).toContain("YOUR TURN");
  expect(screen.getByTestId("strip").textContent).toContain("demo · turn 3");
  // a new turn reaches the strip through the turns slice
  act(() =>
    t.push({
      type: "state",
      sub: "main",
      slice: "turns",
      delta: { op: "upsert", key: "4", value: { turn: 4 } },
    }),
  );
  expect(screen.getByTestId("strip").textContent).toContain("demo · turn 4");
  expect(frameViews()).toEqual([
    "commands",
    "diffs",
    "todos",
    "messages",
    "tests",
    "cost",
  ]);
  const names = Array.from(document.querySelectorAll(".pane-name")).map(
    (e) => e.textContent,
  );
  expect(names[0]).toBe("Commands");
});

const quiet = (name: string, threshold = { w: 300, h: 200 }) => ({
  manifest: {
    id: name,
    title: name.toUpperCase(),
    kind: "passive" as const,
    slices: [],
    tileThreshold: threshold,
  },
  Tile: (p: PaneProps) => (
    <p data-testid={`${name}-tile`}>
      {p.selection ? `turn ${p.selection.turn}` : "tile"}
    </p>
  ),
  Full: (p: PaneProps) => (
    <p data-testid={`${name}-full`}>
      {p.selection ? `turn ${p.selection.turn}` : "full"}
    </p>
  ),
});

test("a list pane (tile: false) is its full view at any size (additions 9.1)", () => {
  register({
    manifest: {
      ...quiet("commands").manifest,
      tileThreshold: undefined,
      tile: false,
    },
    Full: quiet("commands").Full,
  });
  expect(modeFor("commands", { w: 10, h: 10 })).toBe("full");
});

test("tile or full by the leaf's size", () => {
  register(quiet("commands"));
  expect(modeFor("commands", { w: 299, h: 500 })).toBe("tile");
  expect(modeFor("commands", { w: 300, h: 200 })).toBe("full");
  const path = leaves(useUi.getState().tree)[0].path;
  render(<Shell sizes={{ [path]: { w: 800, h: 600 } }} />);
  expect(screen.getByTestId("commands-full")).toBeTruthy();
});

test("zoom and back keep the tree", () => {
  render(<Shell />);
  const before = useUi.getState().tree;
  act(() => void fireEvent.keyDown(window, { key: "z" }));
  const zoomed = useUi.getState().zoomed;
  expect(zoomed).toBe(useUi.getState().focused);
  const hidden = Array.from(
    document.querySelectorAll<HTMLElement>(".leaf"),
  ).filter((l) => l.style.display === "none");
  expect(hidden.length).toBe(5);
  // the zoomed leaf fills the board: every split part on its way is 100 %, the
  // others are hidden, and no divider is left inside the zoom
  let el = document.querySelector<HTMLElement>(
    `.leaf[data-path="${zoomed}"]`,
  )!.parentElement;
  while (el && !el.classList.contains("board")) {
    if (el.classList.contains("split-part")) {
      expect(el.style.flexBasis).toBe("100%");
      const other = Array.from(el.parentElement!.children).find(
        (c) => c !== el && c.classList.contains("split-part"),
      ) as HTMLElement;
      expect(other.style.display).toBe("none");
    }
    el = el.parentElement;
  }
  act(() => void fireEvent.keyDown(window, { key: "Escape" }));
  expect(useUi.getState().zoomed).toBeNull();
  expect(useUi.getState().tree).toBe(before);
});

test("focus moves with Alt+arrows", () => {
  render(<Shell />);
  const tree = useUi.getState().tree;
  const path = (v: string) => leaves(tree).find((l) => l.leaf.view === v)!.path;
  act(
    () => void fireEvent.keyDown(window, { key: "ArrowRight", altKey: true }),
  );
  expect(useUi.getState().focused).toBe(path("diffs"));
  act(() => void fireEvent.keyDown(window, { key: "ArrowDown", altKey: true }));
  expect(useUi.getState().focused).toBe(path("tests"));
});

test("while zoomed, Alt+arrows move the zoom, and the title row's list picks a pane", () => {
  render(<Shell />);
  const tree = useUi.getState().tree;
  const path = (v: string) => leaves(tree).find((l) => l.leaf.view === v)!.path;
  act(() => void fireEvent.keyDown(window, { key: "z" }));
  expect(useUi.getState().zoomed).toBe(path("commands"));
  // zoomed, the arrows step through the panes in reading order, 1 to n and around
  const order = readingOrder(tree);
  expect(order[0]).toBe(path("commands"));
  act(
    () => void fireEvent.keyDown(window, { key: "ArrowRight", altKey: true }),
  );
  expect(useUi.getState().zoomed).toBe(order[1]);
  expect(useUi.getState().focused).toBe(order[1]);
  act(() => void fireEvent.keyDown(window, { key: "ArrowLeft", altKey: true }));
  act(() => void fireEvent.keyDown(window, { key: "ArrowUp", altKey: true }));
  expect(useUi.getState().zoomed).toBe(order[order.length - 1]); // around
  act(() => void fireEvent.keyDown(window, { key: "ArrowDown", altKey: true }));
  expect(useUi.getState().zoomed).toBe(order[0]);
  // one list, in the zoomed pane's title row, with every pane numbered in that order
  const picks = document.querySelectorAll(".pane-zoom-pick");
  expect(picks.length).toBe(1);
  const pick = picks[0] as HTMLSelectElement;
  expect(pick.options.length).toBe(leaves(tree).length);
  expect(pick.options[0].textContent).toMatch(/^1 · [Cc]ommands$/); // the test registry has no titles
  fireEvent.change(pick, { target: { value: path("tests") } });
  expect(useUi.getState().zoomed).toBe(path("tests"));
  act(() => void fireEvent.keyDown(window, { key: "z" }));
  expect(useUi.getState().zoomed).toBeNull();
  expect(document.querySelector(".pane-zoom-pick")).toBeNull();
});

test("in the app, Cmd+ and Cmd- scale the board and save it; Cmd+0 resets", () => {
  window.history.replaceState(null, "", "/?app=1");
  const sent: ClientFrame[] = [];
  render(
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f),
        copy: () => {},
        history: async () => [],
      }}
    >
      <Shell />
    </BoardContext.Provider>,
  );
  act(() => void fireEvent.keyDown(window, { key: "=", metaKey: true }));
  expect(useUi.getState().scale).toBe(1.1);
  expect(document.documentElement.style.zoom).toBe("1.1");
  expect(sent.pop()).toEqual({
    type: "settings_put",
    values: { ui_scale: 1.1 },
  });
  act(() => void fireEvent.keyDown(window, { key: "-", metaKey: true }));
  act(() => void fireEvent.keyDown(window, { key: "-", metaKey: true }));
  expect(useUi.getState().scale).toBe(0.9);
  act(() => void fireEvent.keyDown(window, { key: "0", metaKey: true }));
  expect(useUi.getState().scale).toBe(1);
  expect(document.documentElement.style.zoom).toBe("");
});

test("keys typed in an editable element stay there (review B.14)", () => {
  render(<Shell />);
  const before = useUi.getState().focused;
  const box = document.createElement("div");
  box.setAttribute("contenteditable", "true");
  const inner = document.createElement("span");
  box.appendChild(inner);
  document.body.appendChild(box);
  act(() => void fireEvent.keyDown(inner, { key: "ArrowRight", altKey: true }));
  expect(useUi.getState().focused).toBe(before);
  box.setAttribute("contenteditable", "false");
  act(() => void fireEvent.keyDown(inner, { key: "ArrowRight", altKey: true }));
  expect(useUi.getState().focused).not.toBe(before);
  box.remove();
});

test("Ctrl+Alt+arrows resize the focused pane by 5 % (additions 9.3)", () => {
  useUi.setState({ tree: PRESETS.two, focused: "f" });
  render(<Shell />);
  const right = { key: "ArrowRight", altKey: true, ctrlKey: true };
  act(() => void fireEvent.keyDown(window, right));
  expect((useUi.getState().tree as SplitNode).size).toBe(0.55);
  act(() => void fireEvent.keyDown(window, { ...right, key: "ArrowLeft" }));
  expect((useUi.getState().tree as SplitNode).size).toBe(0.5);
  expect(useUi.getState().focused).toBe("f"); // not a focus move
});

test("Ctrl+Alt+arrows stop at the 120 px a divider keeps (review B.5)", () => {
  useUi.setState({ tree: PRESETS.two, focused: "f" });
  render(<Shell />);
  // the root split is 400 px wide on screen: a pane keeps at least 120 px, a share of 0.3
  const split = document.querySelector('[data-split=""]') as HTMLElement;
  split.getBoundingClientRect = () => ({ width: 400, height: 300 }) as DOMRect;
  const left = { key: "ArrowLeft", altKey: true, ctrlKey: true };
  for (let i = 0; i < 10; i++) act(() => void fireEvent.keyDown(window, left));
  expect((useUi.getState().tree as SplitNode).size).toBe(0.3);
});

test("a selection reaches every pane", () => {
  register(quiet("commands", { w: 0, h: 0 }));
  register(quiet("diffs", { w: 0, h: 0 }));
  render(<Shell />);
  act(() => useBoard.setState({ selection: { turn: 2, origin: "c3" } }));
  expect(screen.getByTestId("commands-full").textContent).toBe("turn 2");
  expect(screen.getByTestId("diffs-full").textContent).toBe("turn 2");
});

// React rethrows a render error on the window, and jsdom prints every one nobody marked
// handled, stack and all: in `make test` that reads like a failure. These panes throw on
// purpose, so the test marks those errors handled, and only those: any other error still
// prints and fails as before.
const THROWN_ON_PURPOSE = new Set(["boom", "counter boom"]);
function quietWindowErrors() {
  const hush = (e: ErrorEvent) => {
    if (THROWN_ON_PURPOSE.has((e.error as Error | undefined)?.message ?? ""))
      e.preventDefault();
  };
  window.addEventListener("error", hush);
  return () => window.removeEventListener("error", hush);
}

test("a pane that throws is isolated", () => {
  const spy = console.error;
  console.error = () => {};
  const unquiet = quietWindowErrors();
  register({
    ...quiet("commands", { w: 0, h: 0 }),
    Full: () => {
      throw new Error("boom");
    },
  });
  register(quiet("diffs", { w: 0, h: 0 }));
  render(<Shell />);
  console.error = spy;
  unquiet();
  expect(
    document.querySelector('[data-view="commands"] .pane-failed')?.textContent,
  ).toContain("failed");
  expect(screen.getByTestId("diffs-full")).toBeTruthy();
});

test("a failed pane recovers when its view changes; a counter that throws is isolated (BRD-17)", () => {
  const spy = console.error;
  console.error = () => {};
  const unquiet = quietWindowErrors();
  try {
    register({
      ...quiet("commands", { w: 0, h: 0 }),
      Full: () => {
        throw new Error("boom");
      },
    });
    register({
      ...quiet("diffs", { w: 0, h: 0 }),
      Counters: () => {
        throw new Error("counter boom");
      },
    });
    register(quiet("turns", { w: 0, h: 0 }));
    render(<Shell />);
    // the board stands: diffs' body draws though its counter threw
    expect(screen.getByTestId("diffs-full")).toBeTruthy();
    expect(
      document.querySelector('[data-view="commands"] .pane-failed'),
    ).not.toBeNull();
    // Change pane to… on the failed one: the new view draws, not "failed"
    const at = leaves(useUi.getState().tree).find(
      (l) => l.leaf.view === "commands",
    )!.path;
    act(() => setLayout(changeView(useUi.getState().tree, at, "turns")));
    expect(screen.getByTestId("turns-full")).toBeTruthy();
    expect(document.querySelector(".pane-failed")).toBeNull();
  } finally {
    console.error = spy;
    unquiet();
  }
});

test("the saved layout is loaded and changes are saved as last", async () => {
  const t = new FakeTransport();
  attach(t);
  t.connect();
  render(<Shell />);
  act(() =>
    t.push({
      type: "layout",
      name: "last",
      tree: {
        split: "right",
        size: 0.5,
        first: { view: "commands" },
        second: { view: "cost" },
      },
    }),
  );
  expect(frameViews()).toEqual(["commands", "cost"]);
});

test("the edge: accent for 5 s after live data, red on alert, unread dot", () => {
  vi.useFakeTimers();
  try {
    let alarm = false;
    register({
      ...quiet("commands"),
      manifest: { ...quiet("commands").manifest, slices: ["calls"] },
      alert: () => alarm,
    });
    render(<Shell />);
    const pane = () => document.querySelector('[data-view="commands"]')!;
    expect(pane().className).toContain("edge-quiet");
    // a snapshot is history: no accent
    act(() =>
      useBoard.setState((s) =>
        applyFrameTo(s, {
          type: "state",
          sub: "main",
          slice: "calls",
          snapshot: { calls: [] },
        }),
      ),
    );
    expect(pane().className).toContain("edge-quiet");
    act(() =>
      useBoard.setState((s) =>
        applyFrameTo(s, {
          type: "state",
          sub: "main",
          slice: "calls",
          delta: { op: "upsert", key: "a", value: { id: "a" } },
        }),
      ),
    );
    expect(pane().className).toContain("edge-recent");
    act(() => void vi.advanceTimersByTime(5001));
    expect(pane().className).toContain("edge-quiet");
    alarm = true;
    act(() => useBoard.setState({ status: null }));
    expect(pane().className).toContain("edge-alert");
    // the pane is focused at the start, so nothing is unread; focus another one
    act(() => useUi.setState({ focused: "sf" }));
    act(() =>
      useBoard.setState((s) =>
        applyFrameTo(s, {
          type: "state",
          sub: "main",
          slice: "calls",
          delta: { op: "upsert", key: "b", value: { id: "b" } },
        }),
      ),
    );
    expect(pane().querySelector(".unread-dot")).toBeTruthy();
    act(() =>
      useUi.setState({ focused: leaves(useUi.getState().tree)[0].path }),
    );
    expect(pane().querySelector(".unread-dot")).toBeNull();
  } finally {
    vi.useRealTimers();
  }
});

test("disconnected: the strip says so with the last update", () => {
  // the strip reads Date.now(): a fixed one, or a slow run says "13s" (review BRD-23)
  vi.useFakeTimers({
    now: NOW,
    toFake: ["Date", "setInterval", "clearInterval"],
  });
  try {
    render(<Shell />);
    act(() =>
      useBoard.setState({ connection: "open", lastUpdate: NOW - 12_000 }),
    );
    act(() => useBoard.setState({ connection: "closed" }));
    expect(screen.getByTestId("strip").textContent).toContain(
      "disconnected · last update 12s ago",
    );
    act(() => useBoard.setState({ connection: "open" }));
    expect(screen.getByTestId("strip").textContent).not.toContain(
      "disconnected",
    );
  } finally {
    vi.useRealTimers();
  }
});

test("[ and ] move the selection and tell the server", () => {
  const t = new FakeTransport(frames as ServerFrame[]);
  attach(t);
  t.connect();
  const sent: unknown[] = [];
  render(
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f),
        copy: () => {},
        history: async () => [],
      }}
    >
      <Shell />
    </BoardContext.Provider>,
  );
  // with no selection, [ goes to the last turn (the reference)
  act(() => void fireEvent.keyDown(window, { key: "[" }));
  expect(useBoard.getState().selection?.turn).toBe(3);
  act(() => void fireEvent.keyDown(window, { key: "[" }));
  expect(useBoard.getState().selection?.turn).toBe(2);
  act(() => void fireEvent.keyDown(window, { key: "]" }));
  act(() => void fireEvent.keyDown(window, { key: "]" }));
  expect(useBoard.getState().selection?.turn).toBe(3);
  expect(sent.filter((f) => (f as { type: string }).type === "select")).toEqual(
    [3, 2, 3, 3].map((turn) => ({
      type: "select",
      sub: "main",
      turn,
      src: "turns",
    })),
  );
});

test("a turn the session does not have says so", () => {
  const t = new FakeTransport(frames as ServerFrame[]);
  attach(t);
  t.connect();
  render(<Shell />);
  act(() => useBoard.setState({ selection: { turn: 12, origin: "c2" } }));
  expect(screen.getByTestId("strip").textContent).toContain(
    "turn 12 is not in this session",
  );
});

test("an unknown view shows an empty frame that says so", () => {
  useUi.setState({ tree: { view: "nope" }, focused: "" });
  render(<Shell />);
  expect(document.querySelector(".pane-name")?.textContent).toBe(
    "unknown pane: nope",
  );
});

test("b bookmarks the selected entry with a label, B lands on the next one", () => {
  const t = new FakeTransport(frames as ServerFrame[]);
  attach(t);
  t.connect();
  const sent: { type: string }[] = [];
  render(
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f as { type: string }),
        copy: () => {},
        history: async () => [],
      }}
    >
      <Shell />
    </BoardContext.Provider>,
  );
  expect(sent.map((f) => f.type)).toContain("marks_get");
  // the server's answer: no bookmarks yet
  act(() => t.push({ type: "marks", sub: "main", turns: [], marks: [] }));
  // the sed command (line 42) selected, then turn 1 with no entry
  act(() =>
    useBoard.setState({ selection: { turn: 3, seq: 42, origin: "here" } }),
  );
  act(() => void fireEvent.keyDown(window, { key: "b" }));
  act(() => useBoard.setState({ selection: { turn: 1, origin: "here" } }));
  act(() => void fireEvent.keyDown(window, { key: "b" }));
  expect(useBoard.getState().marks).toEqual([1, 3]);
  expect(sent.filter((f) => f.type === "marks_set").pop()).toEqual({
    type: "marks_set",
    sub: "main",
    session: "mixed",
    turns: [1, 3],
    marks: [
      { turn: 1, line: null, label: "" },
      { turn: 3, line: 42, label: "$ sed -i '' 's/hello/hi/' hello.py" },
    ],
  });
  expect(screen.getByTestId("strip").textContent).toContain(
    "bookmarked: turn 1",
  );
  // B after turn 1: the sed command's bookmark, with its line
  act(() => void fireEvent.keyDown(window, { key: "B", shiftKey: true }));
  expect(useBoard.getState().selection).toMatchObject({
    turn: 3,
    seq: 42,
    src: "marks",
  });
  act(() => void fireEvent.keyDown(window, { key: "b" }));
  expect(useBoard.getState().marks).toEqual([1]);
});

test("after a session switch, b waits for that session's bookmarks (review PAN-27)", () => {
  const t = new FakeTransport(frames as ServerFrame[]);
  attach(t);
  t.connect();
  const sent: ClientFrame[] = [];
  render(
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f),
        copy: () => {},
        history: async () => [],
      }}
    >
      <Shell />
    </BoardContext.Provider>,
  );
  const marks = (turn: number) => ({
    type: "marks" as const,
    sub: "main",
    turns: [turn],
    marks: [{ turn, line: null, label: "" }],
  });
  act(() => t.push(marks(2)));
  const first = frames.find((f) => f.type === "session") as {
    session: Record<string, unknown>;
  };
  // the board follows another session; its bookmarks are not here yet
  act(() =>
    t.push({
      ...first,
      session: { ...first.session, id: "other" },
      switched: true,
    } as unknown as ServerFrame),
  );
  expect(useBoard.getState().marks).toEqual([]);
  act(() => useBoard.setState({ selection: { turn: 1, origin: "here" } }));
  act(() => void fireEvent.keyDown(window, { key: "b" }));
  expect(sent.filter((f) => f.type === "marks_set")).toEqual([]);
  expect(screen.getByTestId("strip").textContent).toContain(
    "bookmarks are still loading",
  );
  // they arrive: b adds to them, for that session, never with the old session's turn 2
  act(() => t.push(marks(3)));
  act(() => useBoard.setState({ selection: { turn: 1, origin: "here" } }));
  act(() => void fireEvent.keyDown(window, { key: "b" }));
  expect(sent.filter((f) => f.type === "marks_set").pop()).toMatchObject({
    session: "other",
    turns: [1, 3],
  });
});

test("the saved layout is asked for once connected, and never overwritten before", () => {
  vi.useFakeTimers();
  try {
    const sent: { type: string; tree?: unknown }[] = [];
    render(
      <BoardContext.Provider
        value={{
          send: (f) => void sent.push(f as { type: string }),
          copy: () => {},
          history: async () => [],
        }}
      >
        <Shell />
      </BoardContext.Provider>,
    );
    act(() => void vi.advanceTimersByTime(2000));
    expect(
      sent.map((f) => f.type).filter((t) => t.startsWith("layout")),
    ).toEqual([]); // not connected: nothing sent, nothing saved
    act(() => useBoard.setState({ connection: "open" }));
    expect(
      sent.map((f) => f.type).filter((t) => t.startsWith("layout")),
    ).toEqual(["layout_get"]);
    act(() => void vi.advanceTimersByTime(2000));
    expect(
      sent.map((f) => f.type).filter((t) => t.startsWith("layout")),
    ).toEqual(["layout_get"]); // still not read: no save
    const saved = {
      split: "right",
      size: 0.5,
      first: { view: "commands" },
      second: { view: "cost" },
    };
    act(() => useBoard.setState({ layout: { name: "last", tree: saved } }));
    expect(frameViews()).toEqual(["commands", "cost"]);
    act(() => useUi.setState({ focused: "s" }));
    act(() => void vi.advanceTimersByTime(600));
    expect(sent.filter((f) => f.type === "layout_put").pop()?.tree).toEqual(
      saved,
    );
    // the server's echo of a save does not move the focus back
    act(() => useBoard.setState({ layout: { name: "last", tree: saved } }));
    expect(useUi.getState().focused).toBe("s");
  } finally {
    vi.useRealTimers();
  }
});

test("a reconnect waits for the saved layout; the old one is not applied again (BRD-13)", () => {
  render(
    <BoardContext.Provider
      value={{ send: () => {}, copy: () => {}, history: async () => [] }}
    >
      <Shell />
    </BoardContext.Provider>,
  );
  const saved = {
    split: "right",
    size: 0.5,
    first: { view: "commands" },
    second: { view: "cost" },
  };
  act(() => useBoard.setState({ connection: "open" }));
  act(() => useBoard.setState({ layout: { name: "last", tree: saved } }));
  act(() => useUi.setState({ focused: "s" }));
  // the connection drops and comes back: the focus stays until the answer
  act(() => useBoard.setState({ connection: "closed" }));
  act(() => useBoard.setState({ connection: "open" }));
  expect(useUi.getState().focused).toBe("s");
  expect(useBoard.getState().layout).toBeNull();
  // the answer, changed meanwhile in another window, is the one shown
  const changed = { ...saved, second: { view: "turns" } };
  act(() => useBoard.setState({ layout: { name: "last", tree: changed } }));
  expect(frameViews()).toEqual(["commands", "turns"]);
});

/** The board at startup as the app starts it: waiting for the saved layout. */
function waitingBoard() {
  register(quiet("commands", { w: 0, h: 0 }));
  register(quiet("cost", { w: 0, h: 0 }));
  for (const l of leaves(PRESETS.default)) register(quiet(l.leaf.view));
  useUi.setState({ layoutWait: true });
  render(
    <BoardContext.Provider
      value={{ send: () => {}, copy: () => {}, history: async () => [] }}
    >
      <Shell />
    </BoardContext.Provider>,
  );
  act(() => useBoard.setState({ connection: "open" }));
}

test("at startup no pane draws before the saved layout; then the saved one first (owner, 8b)", () => {
  waitingBoard();
  expect(frameViews()).toEqual([]); // no default pane drawn, none subscribed
  expect(screen.getByTestId("strip")).toBeTruthy();
  const saved = {
    split: "right",
    size: 0.5,
    first: { view: "commands" },
    second: { view: "cost" },
  };
  act(() => useBoard.setState({ layout: { name: "last", tree: saved } }));
  expect(frameViews()).toEqual(["commands", "cost"]);
});

test("at startup the server's no saved layout draws the default at once (owner, 8b)", () => {
  waitingBoard();
  act(() => useBoard.setState({ layout: { name: "last", tree: null } }));
  expect(frameViews()).toEqual(leaves(PRESETS.default).map((l) => l.leaf.view));
});

test("at startup with no answer the default draws after a while (owner, 8b)", () => {
  vi.useFakeTimers();
  try {
    waitingBoard();
    act(() => void vi.advanceTimersByTime(LAYOUT_WAIT_MS - 1));
    expect(frameViews()).toEqual([]);
    act(() => void vi.advanceTimersByTime(1));
    expect(frameViews()).toEqual(
      leaves(PRESETS.default).map((l) => l.leaf.view),
    );
  } finally {
    vi.useRealTimers();
  }
});

test("End makes the focused pane follow again", () => {
  register(quiet("commands"));
  render(<Shell />);
  const leaf = document.querySelector('.leaf[data-path="ff"]')!;
  const got: string[] = [];
  leaf.addEventListener("ccboard-key", (e) =>
    got.push(String((e as CustomEvent).detail)),
  );
  act(() => useUi.setState({ focused: "ff" }));
  act(() => void fireEvent.keyDown(window, { key: "End" }));
  expect(got).toEqual(["catch_up"]);
});

test("#sessions in the address opens the sessions screen (the tray's menu)", () => {
  render(<Shell />);
  act(() => {
    window.location.hash = "sessions";
    window.dispatchEvent(new HashChangeEvent("hashchange"));
  });
  expect(useUi.getState().screen).toBe("sessions");
  expect(window.location.hash).toBe("");
});

test("notices: zoom and copy say what happened, then go after 3 s", () => {
  vi.useFakeTimers();
  try {
    register({
      ...quiet("commands"),
      Tile: (p: PaneProps) => (
        <button type="button" data-testid="cp" onClick={() => p.copy("a\nb")}>
          copy
        </button>
      ),
    });
    render(<Shell />);
    act(() => void fireEvent.keyDown(window, { key: "z" }));
    expect(screen.getByTestId("strip").textContent).toContain(
      "zoomed · z shows every pane",
    );
    act(() => void fireEvent.keyDown(window, { key: "z" }));
    expect(screen.getByTestId("strip").textContent).toContain("every pane");
    act(() => void fireEvent.click(screen.getByTestId("cp")));
    expect(screen.getByTestId("strip").textContent).toContain("copied 2 lines");
    act(() => void vi.advanceTimersByTime(3001));
    expect(screen.getByTestId("strip").textContent).not.toContain("copied");
  } finally {
    vi.useRealTimers();
  }
});

test("a click on a tile never zooms; a double-click on its title row does", () => {
  register(quiet("commands"));
  render(<Shell />);
  act(() => void fireEvent.click(screen.getByTestId("commands-tile")));
  expect(useUi.getState().zoomed).toBeNull();
  act(
    () =>
      void fireEvent.doubleClick(
        document.querySelector('[data-view="commands"] .pane-title')!,
      ),
  );
  expect(useUi.getState().zoomed).toBe(leaves(useUi.getState().tree)[0].path);
});
