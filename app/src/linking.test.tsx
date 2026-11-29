// Panes are linked (additions.md 1.3): a click in one pane lands every other pane on its
// part of that moment. Two panes side by side, both in their full view, fed with the
// recorded frames of mixed.jsonl (turn 1: a note at line 6, calls at 7…21, the answer at
// 23; turn 2 changes no file).
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import frames from "../../tests/fixtures/frames/mixed.json";
import web from "../../tests/fixtures/frames/web.json";
import "./panes";
import { Shell, paneAction } from "./shell/Shell";
import { useBoard } from "./store/store";
import type { ServerFrame } from "./store/types";
import { useUi } from "./store/ui";
import { reset } from "./test/board";
import { attach } from "./transport/connect";
import { FakeTransport } from "./transport/fake";

afterEach(() => {
  vi.useRealTimers();
  reset();
});

const FULL = { w: 900, h: 700 };

function two(left: string, right: string, more: ServerFrame[] = []) {
  const t = new FakeTransport([...(frames as ServerFrame[]), ...more]);
  attach(t);
  t.connect();
  useUi.setState({
    tree: {
      split: "right",
      size: 0.5,
      first: { view: left },
      second: { view: right },
    },
    focused: "f",
  });
  render(<Shell sizes={{ f: FULL, s: FULL }} />);
  return t;
}
const pane = (view: string) => document.querySelector(`[data-view="${view}"]`)!;
const flashed = (view: string) =>
  Array.from(
    pane(view).querySelectorAll(
      ".flash [data-call], .flash[data-call], .flash [data-seq]",
    ),
  ).map((e) => e.getAttribute("data-call") ?? e.getAttribute("data-seq"));

test("an answer clicked in messages: commands lands on the last command before it", () => {
  vi.useFakeTimers();
  two("messages", "commands");
  fireEvent.click(pane("messages").querySelector('[data-seq="23"]')!);
  expect(useBoard.getState().selection).toMatchObject({
    turn: 1,
    seq: 23,
    src: "messages",
  });
  expect(flashed("commands")).toEqual(["toolu_shot"]);
  act(() => void vi.advanceTimersByTime(1600));
  expect(flashed("commands")).toEqual([]);
});

test("a command clicked: messages lands on the note before it, shown though notes are off", () => {
  two("commands", "messages");
  expect(pane("messages").querySelector('[data-seq="6"]')).toBeNull(); // notes are off
  fireEvent.click(pane("commands").querySelector('[data-call="toolu_edit1"]')!);
  expect(
    pane("messages").querySelector('[data-seq="6"]')?.textContent,
  ).toContain("Let me fix the greeting.");
  expect(flashed("messages")).toEqual(["6"]);
});

test("a file clicked in files: diffs highlights every change of it; diffs back to files", () => {
  two("files", "diffs");
  fireEvent.click(
    pane("files").querySelector('[data-path="/Users/dev/demo/hello.py"]')!,
  );
  expect(
    Array.from(pane("diffs").querySelectorAll(".diff-block.selected")).map(
      (e) => e.getAttribute("data-call"),
    ),
  ).toEqual(["toolu_edit1", "toolu_sed"]);
  expect(flashed("diffs")).toEqual(["toolu_sed"]);
  // a change clicked in diffs selects its file in the files pane
  fireEvent.click(pane("diffs").querySelector('[data-call="toolu_write1"]')!);
  expect(pane("files").querySelector(".files-detail strong")?.textContent).toBe(
    "test_hello.py",
  );
});

test("a turn without file changes: diffs says so", () => {
  two("turns", "diffs");
  fireEvent.click(pane("turns").querySelector('.turn-line[data-turn="2"]')!);
  expect(screen.getByTestId("strip").textContent).toContain(
    "no file changes in turn 2",
  );
});

test("g selects the focused pane's entry like a click", () => {
  two("commands", "messages");
  act(() => paneAction("sync", "f"));
  // the newest command is toolu_sed in turn 3
  expect(useBoard.getState().selection).toMatchObject({
    turn: 3,
    call: "toolu_sed",
    src: "commands",
  });
});

test("tasks: the task a clicked line started flashes, even when finished ones are hidden", () => {
  const t = two("tasks", "commands", web as ServerFrame[]);
  void t;
  // bg1 failed and is hidden by default; its start line is 7 in web.jsonl
  expect(pane("tasks").querySelector('[data-task="bg1"]')).toBeNull();
  act(() =>
    useBoard.setState({
      selection: { turn: 1, seq: 7, origin: "leaf:s", src: "commands" },
    }),
  );
  expect(pane("tasks").querySelector('[data-task="bg1"]')?.className).toContain(
    "flash",
  );
});

test("to-dos: the items that changed in the selected turn flash", () => {
  two("turns", "todos");
  fireEvent.click(pane("turns").querySelector('.turn-line[data-turn="2"]')!);
  expect(pane("todos").querySelector(".todo")?.className).toContain("flash");
});

test("tiles follow the selection, and a click in a tile selects", () => {
  const t = new FakeTransport(frames as ServerFrame[]);
  attach(t);
  t.connect();
  useUi.setState({
    tree: {
      split: "right",
      size: 0.5,
      first: { view: "turns" },
      second: { view: "commands" },
    },
    focused: "f",
  });
  const TILE = { w: 300, h: 150 };
  render(<Shell sizes={{ f: TILE, s: TILE }} />);
  const tileText = () =>
    pane("commands").querySelector(".commands-tile")!.textContent!;
  expect(tileText()).toContain("sed -i");
  // a click on turn 1 in the turns tile: the commands tile shows turn 1's commands
  fireEvent.click(pane("turns").querySelector('.turn-line[data-turn="1"]')!);
  expect(useBoard.getState().selection?.turn).toBe(1);
  expect(tileText()).toContain("turn 1 · f for live");
  expect(tileText()).toContain("python -m pytest -q");
  expect(tileText()).not.toContain("sed -i");
  // f: every pane follows again, the tile shows the newest
  act(() => paneAction("follow", "f"));
  expect(tileText()).not.toContain("for live");
  expect(tileText()).toContain("sed -i");
});

test("a pane that shows one current state keeps following; a tile shows no paused marker", () => {
  two("turns", "cost");
  fireEvent.click(pane("turns").querySelector('.turn-line[data-turn="1"]')!);
  expect(
    document.querySelector('.leaf[data-path="s"] .paused-marker'),
  ).toBeNull();
  expect(
    document.querySelector('.leaf[data-path="f"] .paused-marker'),
  ).toBeTruthy();
});
