import { act, fireEvent } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import claims from "../../../../tests/fixtures/frames/claims.json";
import type { ServerFrame } from "../../store/types";
import { FULL, TILE, reset, showPane, texts } from "../../test/board";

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
