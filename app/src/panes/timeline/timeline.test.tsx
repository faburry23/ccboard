import { fireEvent } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import { useBoard } from "../../store/store";
import { FULL, TILE, reset, showPane, texts } from "../../test/board";

afterEach(reset);

test("at tile size: the full view, one row per turn", () => {
  showPane("timeline", TILE);
  expect(document.querySelector(".pane")?.getAttribute("data-mode")).toBe(
    "full",
  );
  expect(texts(".tl-row .tl-d")).toEqual(["13.0s", "8.0s", "3.3s"]);
});

test("full: totals, a legend, one bar per turn scaled to the longest; click selects", () => {
  showPane("timeline", FULL);
  expect(document.querySelector(".tl-head")?.textContent).toContain(
    "claude 24.3s · you 2.0s · 3 turns",
  );
  expect(texts(".tl-row .tl-d")).toEqual(["13.0s", "8.0s", "3.3s"]);
  // turn 1 is the longest: its work fills the bar; turn 3 is a quarter of it
  const sum = (n: number) =>
    Array.from(
      document.querySelectorAll<HTMLElement>(
        `[data-turn="${n}"] .tl-seg:not(.tl-wait)`,
      ),
    )
      .map((e) => parseFloat(e.style.width))
      .reduce((a, b) => a + b, 0);
  expect(Math.round(sum(1))).toBe(100);
  expect(Math.round(sum(3))).toBe(25);
  fireEvent.click(document.querySelector('[data-turn="2"]')!);
  expect(useBoard.getState().selection?.turn).toBe(2);
});
