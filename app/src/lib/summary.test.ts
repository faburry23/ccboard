import { expect, test } from "vitest";

import frames from "../../../tests/fixtures/frames/mixed.json";
import { applyFrame } from "../store/apply";
import { initialState, type BoardState } from "../store/store";
import type { ServerFrame } from "../store/types";
import { MAX_LINES, boardText } from "./summary";

const board = (list: ServerFrame[]): BoardState =>
  list.reduce<BoardState>(
    (s, f) => ({ ...s, ...applyFrame(s, f, 1000) }),
    initialState(),
  );

test("the board as text: state, commands, files, tests, cost; nothing for empty slices (phase 9.4d)", () => {
  const s = board(frames as ServerFrame[]);
  const text = boardText(s, s.status?.since ?? 0);
  const lines = text.split("\n");
  expect(lines[0]).toMatch(/^NOT RUNNING · 0s · demo · turn \d+$/);
  expect(text).toContain("Last commands:");
  // the last five Bash commands, with their status and duration
  expect(text).toContain("  ✗ $ python missing.py (300ms)");
  expect(text).toContain("  ⊘ $ rm -rf build (400ms)");
  expect(text).not.toContain("pytest -q ("); // the sixth from the end
  expect(
    lines.filter((l) => l.startsWith("  ") && l.includes("$ ")).length,
  ).toBe(5);
  expect(text).toContain("Files changed: 2");
  expect(text).toContain("  hello.py");
  expect(text).toContain("Tests (last run, pytest): 1 passed, 0 failed");
  expect(text).toContain("Cost: $0.50 · context 0%");
  // no question open, no approval, no findings in this session: those parts are left out
  expect(text).not.toMatch(/Question:|Approval needed|Findings:/);
  expect(lines.length).toBeLessThanOrEqual(MAX_LINES);
});

test("an empty board is one line", () => {
  expect(boardText(initialState(), 0)).toBe("NOT RUNNING");
});
