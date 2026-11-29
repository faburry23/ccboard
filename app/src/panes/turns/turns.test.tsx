import { act, fireEvent } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import { useBoard } from "../../store/store";
import { FULL, TILE, reset, showPane } from "../../test/board";

afterEach(reset);

const counts = (sel: string) =>
  Array.from(document.querySelectorAll(`${sel} > span:not(.dim):not(.star)`))
    .map((e) => (e.textContent ?? "").trim())
    .filter(Boolean);

test("at tile size: the full view; a click on a turn selects it", () => {
  showPane("turns", TILE);
  expect(document.querySelector(".pane")?.getAttribute("data-mode")).toBe(
    "full",
  );
  expect(counts('.turn-line[data-turn="1"]')).toEqual(["$5", "✎2", "✗2"]);
  fireEvent.click(document.querySelector('.turn-line[data-turn="2"]')!);
  expect(useBoard.getState().selection?.turn).toBe(2);
});

test("full: one line per turn with the reference's counts; bookmarks; click selects", () => {
  const t = showPane("turns", FULL);
  const line = (n: number) => `.turn-line[data-turn="${n}"]`;
  // the reference's counts for mixed.jsonl: $5 ✎2 •1 ✗2 10.0s / •1 7.1s / $1 3.3s
  expect(counts(line(1))).toEqual(["$5", "✎2", "✗2"]);
  expect(document.querySelector(line(1))?.textContent).toContain("•1");
  expect(document.querySelector(line(1))?.textContent).toContain("10.0s");
  expect(document.querySelector(line(2))?.textContent).toContain("7.1s");
  expect(document.querySelector(line(3))?.textContent).toContain("3.3s");
  act(() => t.push({ type: "marks", sub: "main", turns: [2] }));
  expect(document.querySelector(`${line(2)} .star`)?.textContent).toBe("★");
  fireEvent.click(document.querySelector(line(1))!);
  expect(useBoard.getState().selection?.turn).toBe(1);
});
