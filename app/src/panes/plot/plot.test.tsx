import { act, fireEvent, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { useUi } from "../../store/ui";
import { FULL, TILE, reset, showPane } from "../../test/board";
import { points, sparkPath } from ".";

// uPlot draws on a canvas jsdom does not have: a stand-in keeps what it was given
const charts: { label: string; data: number[][] }[] = [];
vi.mock("./chartLib", () => ({
  loadUPlot: async () =>
    class {
      entry: { label: string; data: number[][] };
      constructor(opts: { series: { label: string }[] }, data: number[][]) {
        this.entry = { label: opts.series[1].label, data };
        charts.push(this.entry);
      }
      setData(d: number[][]) {
        this.entry.data = d;
      }
      setSize() {}
      destroy() {}
    },
}));

afterEach(() => {
  reset();
  charts.length = 0;
});

const turnFrame = (turn: number, duration_ms: number) => ({
  type: "state" as const,
  sub: "main",
  slice: "turns",
  delta: {
    op: "upsert" as const,
    key: String(turn),
    value: { turn, duration_ms, cost_usd: 0.01 * turn },
  },
});

test("series from the slices", () => {
  const turns = [
    { turn: 2, duration_ms: 7100, cost_usd: null },
    { turn: 1, duration_ms: 10000, cost_usd: 0.2 },
  ];
  const cost = {
    context: 0,
    per_turn: { "1": { output: 30 }, "3": { output: 5 } },
  };
  expect(points("duration", turns, cost, [])).toEqual([
    [1, 2],
    [10, 7.1],
  ]);
  expect(points("cost", turns, cost, [])).toEqual([[1], [0.2]]);
  expect(points("tokens", turns, cost, [])).toEqual([
    [1, 3],
    [30, 5],
  ]);
  expect(points("context", turns, cost, [[2, 900]])).toEqual([[2], [900]]);
  expect(sparkPath([0, 10], 100, 20)).toBe("M0.0,20.0 L100.0,0.0");
});

test("picking a series charts it, keeps the pick, and a new turn updates it", async () => {
  const t = showPane("plot", FULL);
  fireEvent.change(screen.getByLabelText("series"), {
    target: { value: "duration" },
  });
  expect(useUi.getState().tree).toEqual({
    view: "plot",
    args: { series: "duration" },
  });
  await vi.waitFor(() => expect(charts.length).toBeGreaterThan(0));
  const chart = charts[charts.length - 1];
  expect(chart.label).toBe("duration per turn");
  expect(chart.data).toEqual([
    [1, 2, 3],
    [10, 7.1, 3.3],
  ]);
  act(() => t.push(turnFrame(4, 2000)));
  expect(chart.data).toEqual([
    [1, 2, 3, 4],
    [10, 7.1, 3.3, 2],
  ]);
});

test("the tile: the current value and a sparkline", () => {
  showPane("plot", TILE);
  act(() =>
    useUi.setState({ tree: { view: "plot", args: { series: "duration" } } }),
  );
  expect(document.querySelector(".plot-now")?.textContent).toBe("3.3 s");
  expect(document.querySelector(".spark path")?.getAttribute("d")).toMatch(
    /^M0/,
  );
});
