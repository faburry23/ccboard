import { fireEvent } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import risky from "../../../../tests/fixtures/frames/risky.json";
import { useBoard } from "../../store/store";
import type { ServerFrame } from "../../store/types";
import { FULL, TILE, reset, showPane, texts } from "../../test/board";
import { DRIFT_HINT } from ".";

afterEach(reset);

test("at tile size: the full view, the drift entry and the turn bars", () => {
  showPane("errors", TILE);
  expect(document.querySelector(".pane")?.getAttribute("data-mode")).toBe(
    "full",
  );
  expect(document.querySelector(".format-note")?.textContent).toContain(
    DRIFT_HINT,
  );
  expect(texts(".turn-bar")).toEqual(["turn 1", "turn 2"]);
  expect(document.querySelector(".pane-counters")?.textContent).toBe("5");
});

test("full: the drift entry, blocks under turn bars, expand, click selects", () => {
  showPane("errors", FULL);
  expect(document.querySelector(".format-note")?.textContent).toContain(
    DRIFT_HINT,
  );
  expect(texts(".turn-bar")).toEqual(["turn 1", "turn 2"]);
  const failed = document.querySelector('.error-block[data-seq="14"]')!;
  expect(failed.textContent).toContain(
    "✗ failed turn 1 $ python missing.py (exit 2)",
  );
  expect(failed.querySelector(".error-detail")?.textContent).toContain(
    "No such file",
  );
  fireEvent.click(failed);
  expect(useBoard.getState().selection?.turn).toBe(1);
});

test("a danger finding turns the edge red", () => {
  showPane("errors", FULL, risky as ServerFrame[]);
  expect(texts(".error-block")[0]).toContain("☠ danger");
  expect(document.querySelector('[data-view="errors"]')?.className).toContain(
    "edge-alert",
  );
});

test("a broken rules.toml is one entry at the top (step 6.1)", () => {
  showPane("errors", FULL, [
    {
      type: "state",
      sub: "main",
      slice: "errors",
      delta: {
        op: "set",
        value: {
          entries: [],
          counts: {},
          drift: "",
          rules: 'rules.toml: rule "x": bad pattern',
        },
      },
    } as ServerFrame,
  ]);
  expect(texts(".format-note")).toEqual([
    '⚠ your rules rules.toml: rule "x": bad pattern. Your own risk rules are off until the file is fixed; the built-in ones still run.',
  ]);
});
