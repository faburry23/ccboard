import { act, fireEvent } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import risky from "../../../../tests/fixtures/frames/risky.json";
import { useBoard } from "../../store/store";
import type { ServerFrame } from "../../store/types";
import { FULL, TILE, counted, reset, showPane, texts } from "../../test/board";
import { DRIFT_HINT, GROUP_ORDER } from ".";

afterEach(reset);

test("at tile size: the full view, the drift entry, lines with their turn", () => {
  showPane("errors", TILE);
  expect(document.querySelector(".pane")?.getAttribute("data-mode")).toBe(
    "full",
  );
  expect(document.querySelector(".format-note")?.textContent).toContain(
    DRIFT_HINT,
  );
  // no bars: every line says its turn, in log order (the owner, 2026-12-01)
  expect(texts(".turn-bar")).toEqual([]);
  const turns = texts(".error-block").map((t) => /turn (\d+)/.exec(t)?.[1]);
  expect(turns).toEqual([...turns].sort((a, b) => Number(a) - Number(b)));
  expect(new Set(turns)).toEqual(new Set(["1", "2"]));
  expect(document.querySelector(".pane-counters")?.textContent).toBe("5");
});

test("full: the drift entry, blocks with their turn, expand, click selects", () => {
  showPane("errors", FULL);
  expect(document.querySelector(".format-note")?.textContent).toContain(
    DRIFT_HINT,
  );
  expect(texts(".turn-bar")).toEqual([]);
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
          dropped: 0,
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

test("counts per kind come from the entries; dropped ones are said (review B.3)", () => {
  const entry = (id: number, kind: string, turn: number) => ({
    id,
    kind,
    turn,
    seq: 10 + id,
    title: `t${id}`,
    detail: "",
    call_id: null,
  });
  showPane("errors", FULL, [
    {
      type: "state",
      sub: "main",
      slice: "errors",
      snapshot: {
        entries: [entry(3, "failed", 4), entry(4, "denied", 4)],
        dropped: 3,
        drift: "",
        rules: "",
      },
    } as ServerFrame,
    {
      type: "state",
      sub: "main",
      slice: "errors",
      delta: { op: "upsert", key: "5", value: entry(5, "failed", 5) },
    } as ServerFrame,
  ]);
  expect(document.querySelector(".errors-head")?.textContent).toContain(
    "✗ failed 2 · ⊘ denied 1",
  );
  expect(document.querySelector(".older-note")?.textContent).toBe(
    "3 older entries not shown (the export has everything)",
  );
  expect(document.querySelector(".pane-counters")?.textContent).toBe("3");
});

test("a loop finding is amber and says loop (phase 9.2e)", async () => {
  const { KINDS } = await import(".");
  expect(KINDS.loop).toEqual(["↻ loop", true]);
});

test("the drift entry shows the shapes and copies a block for docs/LOG_FORMAT.md (phase 9.5a)", async () => {
  const { act } = await import("@testing-library/react");
  const { driftMarkdown } = await import(".");
  const t = showPane("errors", FULL);
  const shapes = {
    "block:hologram": ['{"type": string, "data": string}'],
  };
  act(() =>
    t.push({
      type: "skipped",
      sub: "main",
      counts: { "block:hologram": 2 },
      shapes,
    }),
  );
  fireEvent.click(document.querySelector(".format-note button")!);
  expect(document.querySelector(".drift-shapes")?.textContent).toBe(
    'block:hologram{"type": string, "data": string}',
  );
  expect(driftMarkdown({ "block:hologram": 2 }, shapes)).toBe(
    '#### `block:hologram` (seen 2 times; keys and types only)\n\n```\n{"type": string, "data": string}\n```',
  );
});

test("groups by kind, worst first; c clears what is shown, d shows it again, new ones show (2026-12-01)", () => {
  const t = showPane("errors", FULL);
  const groups = () =>
    Array.from(document.querySelectorAll(".error-group")).map((g) =>
      g.getAttribute("data-group"),
    );
  const before = groups();
  expect(before.length).toBeGreaterThan(1);
  const order = (k: string | null) => GROUP_ORDER.indexOf(k ?? "");
  expect(before.map(order)).toEqual(
    [...before.map(order)].sort((a, b) => a - b),
  );
  expect(document.querySelector(".pane-counters")?.textContent).toBe("5");
  act(() => void fireEvent.keyDown(window, { key: "c" }));
  expect(document.querySelectorAll(".error-block").length).toBe(0);
  expect(document.querySelector(".pane-counters")?.textContent ?? "").toBe("");
  expect(document.querySelector(".errors-head")?.textContent).toContain(
    "5 cleared",
  );
  // a new entry is the only thing on screen
  act(() =>
    t.push({
      type: "state",
      sub: "main",
      slice: "errors",
      delta: {
        op: "upsert",
        key: "9",
        value: {
          id: 9,
          kind: "failed",
          turn: 3,
          seq: 99,
          title: "$ make",
          detail: "",
          call_id: null,
        },
      },
    } as ServerFrame),
  );
  expect(texts(".error-block").length).toBe(1);
  expect(document.querySelector(".pane-counters")?.textContent).toBe("1");
  act(() => void fireEvent.keyDown(window, { key: "d" }));
  expect(texts(".error-block").length).toBe(6);
});

test("the counter counts the marks: title as drawn, detail, never the kind (PAN-6)", () => {
  showPane("errors", FULL, [
    {
      type: "state",
      sub: "main",
      slice: "errors",
      delta: {
        op: "upsert",
        key: "90",
        value: {
          id: 90,
          kind: "failed",
          turn: 9,
          seq: 900,
          // the header draws 160 characters: the second "zork" is cut off
          title: `zork ${"x".repeat(170)} zork`,
          detail: "zork in the detail",
          call_id: null,
        },
      },
    } as ServerFrame,
  ]);
  const c = counted("zork");
  expect(c.box).toBe("2 matches");
  expect(c.box).toBe(c.marks);
});
