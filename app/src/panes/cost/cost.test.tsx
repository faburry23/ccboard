import { act } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import type { ServerFrame } from "../../store/types";
import { FULL, TILE, reset, showPane } from "../../test/board";

afterEach(reset);

// the cost slice's shape (crates/core/src/state/cost.rs) with usage and an estimate
const live: ServerFrame = {
  type: "state",
  sub: "main",
  slice: "cost",
  delta: {
    op: "set",
    value: {
      saved: {
        total_usd: 4.0,
        lines_added: 12,
        lines_removed: 3,
        model_usage: {
          "claude-opus-5-5": {
            inputTokens: 1200,
            outputTokens: 34000,
            cacheReadInputTokens: 2_500_000,
            cacheCreationInputTokens: 90000,
            costUSD: 4.0,
          },
        },
        api_ms: 95000,
        wall_ms: 600000,
      },
      since_saved: 0.21,
      total_usd: 4.21,
      context: 124000,
      window: 200000,
      context_share: 0.62,
      turns_to_compact: 7,
      per_turn: {
        "1": {
          input: 10,
          output: 900,
          cache_read: 0,
          cache_create: 20000,
          calls: 3,
        },
        "2": {
          input: 5,
          output: 4200,
          cache_read: 20000,
          cache_create: 8000,
          calls: 6,
        },
      },
    },
  },
};

test("tile: the saved total, then with usage the gauge and the forecast", () => {
  const t = showPane("cost", TILE);
  expect(document.querySelector(".cost-total")?.textContent).toBe("$0.50");
  act(() => t.push(live));
  expect(document.querySelector(".cost-total")?.textContent).toBe("≈ $4.21");
  expect(document.querySelector(".context-now")?.textContent).toContain(
    "124.0k / 200.0k (62%)",
  );
  expect(document.querySelector(".gauge")?.getAttribute("aria-label")).toBe(
    "62 %",
  );
  expect(document.querySelector(".context-now")?.textContent).toContain(
    "≈ 7 turns to auto-compact at this rate",
  );
  // a tile always leaves the full view's blocks out: "…" (9.8c)
  expect(document.querySelector(".pane-counters")?.textContent).toBe(
    "≈ $4.21 · 62 %…",
  );
});

test("full: the /cost lines, models, context and tokens per turn", () => {
  const t = showPane("cost", FULL);
  act(() => t.push(live));
  const text = document.querySelector(".cost-full")!.textContent!;
  expect(text).toContain(
    "Total cost:≈ $4.21 ($4.00 saved by Claude Code + ≈$0.21 since)",
  );
  expect(text).toContain("Total duration (API):1m35s");
  expect(text).toContain("Total duration (wall):10m00s");
  expect(text).toContain("12 added, 3 removed");
  expect(document.querySelector(".cost-models tbody tr")?.textContent).toBe(
    "opus-5-51.2k34.0k2.5M90.0k$4.00",
  );
  expect(document.querySelector(".sparkline")?.getAttribute("aria-label")).toBe(
    "output tokens per turn",
  );
  const rows = Array.from(
    document.querySelectorAll(".cost-turns tbody tr"),
  ).map((r) => r.textContent);
  expect(rows).toEqual([
    "1390020.0kFix the greeting and run the tests",
    "264.2k8.0kWhat does this screenshot show?",
  ]);
});

/** The blocks shown, in order, and whether the title row says a bigger pane shows more. */
const blocksAt = (size: { w: number; h: number }) => {
  const t = showPane("cost", size);
  act(() => t.push(live));
  const out = {
    blocks: Array.from(
      document.querySelectorAll(".pane-body [data-block]"),
    ).map((b) => b.getAttribute("data-block")),
    more: document.querySelector(".pane-counters .more") != null,
  };
  reset();
  return out;
};

test("by priority, as many blocks as fit; '…' when one is left out (9.8c)", () => {
  expect(blocksAt({ w: 200, h: 90 })).toEqual({
    blocks: ["total"],
    more: true,
  });
  expect(blocksAt(TILE)).toEqual({ blocks: ["total", "context"], more: true });
  const all = ["total", "context", "models", "spark", "time", "lines", "turns"];
  expect(blocksAt(FULL)).toEqual({ blocks: all, more: false });
  expect(blocksAt({ w: 1600, h: 1000 })).toEqual({ blocks: all, more: false });
  // a full view a little too short for the newest turns' table leaves it out
  expect(blocksAt({ w: 600, h: 300 })).toEqual({
    blocks: ["total", "context", "models", "spark", "time", "lines"],
    more: true,
  });
});
