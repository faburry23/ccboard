import { act, fireEvent, render, waitFor } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import claims from "../../../../tests/fixtures/frames/claims.json";
import frames from "../../../../tests/fixtures/frames/mixed.json";
import { BoardContext } from "../../shell/context";
import { Shell, paneAction } from "../../shell/Shell";
import type { ServerFrame } from "../../store/types";
import { useUi } from "../../store/ui";
import { attach } from "../../transport/connect";
import { FakeTransport } from "../../transport/fake";
import { FULL, TILE, counted, reset, showPane, texts } from "../../test/board";

afterEach(reset);

test("at tile size: the full view, the head; the title's counter", () => {
  showPane("tests", TILE, claims as ServerFrame[]);
  expect(document.querySelector(".pane")?.getAttribute("data-mode")).toBe(
    "full",
  );
  expect(document.querySelector(".tests-head")?.textContent).toContain(
    "last: 8 passed · 2 runs, 1 green",
  );
  expect(document.querySelector(".pane-counters")?.textContent).toBe("8 ✓");
});

test("full: head, a block per run with failing names, expand", () => {
  showPane("tests", FULL, claims as ServerFrame[]);
  expect(document.querySelector(".tests-head")?.textContent).toContain(
    "last: 8 passed · 2 runs, 1 green",
  );
  const failed = () => document.querySelector(".run-block.bad")!;
  expect(failed().textContent).toContain("pytest 5 passed 3 failed 1.0s");
  expect(failed().textContent).toContain("$ uv run pytest -q");
  expect(failed().textContent).toContain("✗ tests/test_a.py::test_x");
  fireEvent.doubleClick(failed());
  expect(failed().querySelector(".call-output")?.textContent).toContain(
    "failed",
  );
  expect(texts(".turn-bar")).toEqual(["turn 2", "turn 3"]);
});

test("full: the newest claim shows while its turn is the current one", () => {
  const t = showPane("tests", FULL, claims as ServerFrame[]);
  expect(document.querySelector(".tests-head")?.textContent).not.toContain(
    "last claim",
  );
  act(() =>
    t.push({
      type: "state",
      sub: "main",
      slice: "turns",
      delta: { op: "remove", key: "4" },
    }),
  );
  act(() =>
    t.push({
      type: "state",
      sub: "main",
      slice: "turns",
      delta: { op: "remove", key: "3" },
    }),
  );
  expect(document.querySelector(".tests-head")?.textContent).toContain(
    "last claim: unverified · claims tests pass · last run failed: 3 failed (heuristic)",
  );
});

test("the filter marks and counts what a run shows (PAN-15)", () => {
  showPane("tests", FULL, [
    {
      type: "state",
      sub: "main",
      slice: "tests",
      delta: {
        op: "upsert",
        key: "toolu_tz",
        value: {
          call_id: "toolu_tz",
          turn: 9,
          seq: 900,
          // the second line of the command is never drawn
          command: "pytest zork\necho zork",
          framework: "pytest",
          passed: 1,
          failed: 7,
          skipped: 0,
          errors: 0,
          // five names show until the run opens
          failing: Array.from({ length: 7 }, (_, i) =>
            i === 0 || i === 6 ? `test_zork_${i}` : `test_${i}`,
          ),
          parsed: true,
          ok: false,
          is_error: false,
        },
      },
    } as ServerFrame,
  ]);
  let c = counted("zork");
  expect(c.box).toBe("2 matches");
  expect(c.box).toBe(c.marks);
  act(
    () =>
      void fireEvent.doubleClick(
        document.querySelector('[data-call="toolu_tz"]')!,
      ),
  );
  c = counted("zork");
  expect(c.box).toBe("3 matches");
  expect(c.box).toBe(c.marks);
});

test("an old run opened reads its output from the log; Y copies it (PAN-9)", async () => {
  const asked: number[] = [];
  const copied: string[] = [];
  const t = new FakeTransport(frames as ServerFrame[]);
  attach(t);
  t.connect();
  useUi.setState({ tree: { view: "tests" }, focused: "" });
  render(
    <BoardContext.Provider
      value={{
        send: () => {},
        copy: (text) => void copied.push(text),
        history: async (turn) => {
          asked.push(turn);
          return [
            {
              kind: "ToolResult",
              turn: 4,
              seq: 901,
              tool_use_id: "toolu_old",
              content: "collected 3 items\n3 passed in 0.2s",
            },
          ];
        },
      }}
    >
      <Shell sizes={{ "": FULL }} />
    </BoardContext.Provider>,
  );
  // a run whose result is older than the board's events
  act(() =>
    t.push({
      type: "state",
      sub: "main",
      slice: "tests",
      delta: {
        op: "upsert",
        key: "toolu_old",
        value: {
          call_id: "toolu_old",
          turn: 4,
          seq: 900,
          command: "pytest",
          framework: "pytest",
          passed: 3,
          failed: 0,
          skipped: 0,
          errors: 0,
          failing: [],
          parsed: true,
          ok: true,
          is_error: false,
        },
      },
    } as ServerFrame),
  );
  const block = () => document.querySelector('[data-call="toolu_old"]')!;
  fireEvent.doubleClick(block());
  await waitFor(() =>
    expect(block().querySelector(".call-output")?.textContent).toContain(
      "3 passed in 0.2s",
    ),
  );
  expect(asked).toEqual([4]);
  fireEvent.click(block());
  act(() => paneAction("copy_more", ""));
  expect(copied).toEqual(["collected 3 items\n3 passed in 0.2s"]);
});
