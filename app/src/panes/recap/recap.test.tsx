import { act, fireEvent } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import risky from "../../../../tests/fixtures/frames/risky.json";
import { useBoard } from "../../store/store";
import type { ServerFrame } from "../../store/types";
import { FULL, TILE, reset, showPane, texts } from "../../test/board";

afterEach(reset);

test("tile: the last turn's card", () => {
  showPane("recap", TILE);
  const card = document.querySelector(".recap-tile .recap-card")!;
  expect(card.textContent).toContain("turn 3");
  expect(card.textContent).toContain("also update the README");
  expect(card.textContent).toContain("$1");
  expect(card.textContent).toContain("✎ hello.py +1 −1");
});

test("full: a card per turn with counts, files, tests and flags; click selects", () => {
  const t = showPane("recap", FULL);
  expect(texts(".recap-card strong")).toEqual(["turn 1", "turn 2", "turn 3"]);
  const one = () => document.querySelector('.recap-card[data-turn="1"]')!;
  expect(one().textContent).toContain("$5 ✗1 failed");
  expect(one().textContent).toContain("hello.py +1 −1, test_hello.py +2 −0");
  expect(one().textContent).toContain("tests: 1 passed");
  expect(one().className).toContain("errors");
  // the findings slice as the server sends it (recorded from risky.jsonl)
  const findings = (risky as ServerFrame[]).find(
    (f) => f.type === "state" && f.slice === "findings",
  )!;
  act(() => t.push(findings));
  const two = document.querySelector('.recap-card[data-turn="1"]')!;
  expect(two.textContent).toContain(
    "☠ force-push rewrites the remote's history",
  );
  fireEvent.click(document.querySelector('.recap-card[data-turn="2"]')!);
  expect(useBoard.getState().selection?.turn).toBe(2);
});
