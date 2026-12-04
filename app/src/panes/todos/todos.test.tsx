import { act, fireEvent } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import { paneAction } from "../../shell/Shell";
import { useBoard } from "../../store/store";
import type { ServerFrame } from "../../store/types";
import { FULL, TILE, counted, reset, showPane, texts } from "../../test/board";
import { EMPTY_HINT } from ".";

afterEach(reset);

const list = (carried = false): ServerFrame => ({
  type: "state",
  sub: "main",
  slice: "todos",
  delta: {
    op: "set",
    value: {
      source: "Tasks",
      carried,
      done: 1,
      turn: 4,
      items: [
        {
          id: "3",
          subject: "Write docs",
          status: "pending",
          priority: null,
          active_form: null,
          changed_turn: 2,
        },
        {
          id: "1",
          subject: "Parse",
          status: "completed",
          priority: 2,
          active_form: null,
          changed_turn: 1,
        },
        {
          id: "2",
          subject: "Render",
          status: "in_progress",
          priority: 1,
          active_form: "Rendering",
          changed_turn: 4,
        },
      ],
    },
  },
});

test("at tile size: the full view, the checklist", () => {
  showPane("todos", TILE, [list()]);
  expect(document.querySelector(".pane")?.getAttribute("data-mode")).toBe(
    "full",
  );
  expect(texts(".todo .todo-text")).toEqual(["Rendering", "Write docs"]);
});

test("full: the checklist by priority, finished on d, number order on o", () => {
  const t = showPane("todos", FULL, [list()]);
  expect(texts(".todo .todo-text")).toEqual(["Rendering", "Write docs"]);
  expect(document.querySelector(".todo-head")?.textContent).toContain(
    "1 finished hidden, d shows them",
  );
  act(() => paneAction("toggle_done", ""));
  expect(texts(".todo .todo-text")).toEqual([
    "Rendering",
    "Parse",
    "Write docs",
  ]);
  act(() => paneAction("todo_sort", ""));
  expect(texts(".todo .todo-text")).toEqual([
    "Write docs",
    "Parse",
    "Rendering",
  ]);
  fireEvent.click(document.querySelectorAll(".todo")[0]);
  expect(useBoard.getState().selection?.turn).toBe(2);
  act(() => t.push(list(true)));
  expect(document.querySelector(".todo-head")?.textContent).toContain(
    "carried over",
  );
});

test("full: no list yet says how to get one", () => {
  showPane("todos", FULL, [
    {
      type: "state",
      sub: "main",
      slice: "todos",
      delta: {
        op: "set",
        value: { items: [], source: "Tasks", carried: false, done: 0, turn: 0 },
      },
    },
  ]);
  expect(document.querySelector(".todo-empty")?.textContent).toBe(EMPTY_HINT);
});

test("the counter counts the marks: the text each line shows (PAN-6)", () => {
  showPane("todos", FULL, [
    {
      type: "state",
      sub: "main",
      slice: "todos",
      delta: {
        op: "set",
        value: {
          source: "Tasks",
          carried: false,
          done: 0,
          turn: 4,
          items: [
            {
              id: "1",
              // in progress: the line shows the active form, not the subject
              subject: "zork the docs",
              status: "in_progress",
              priority: null,
              active_form: "Zorking the docs",
              changed_turn: 2,
            },
          ],
        },
      },
    } as ServerFrame,
  ]);
  const c = counted("zork");
  expect(c.box).toBe("1 match");
  expect(c.box).toBe(c.marks);
});
