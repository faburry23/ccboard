import { act } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import { BoardContext } from "../../shell/context";
import { Shell } from "../../shell/Shell";
import { useBoard } from "../../store/store";
import type { ServerFrame } from "../../store/types";
import { useUi } from "../../store/ui";
import { FULL, TILE, reset, showPane, texts } from "../../test/board";
import { render } from "@testing-library/react";

afterEach(reset);

// the sample's shape (crates/core/src/protocol/system.rs)
const sample = (load: number): ServerFrame => ({
  type: "system",
  sub: "main",
  sample: {
    cpu_per_core: [20, 40, 60, 80],
    mem: { used: 8 * 1024 ** 3, total: 16 * 1024 ** 3 },
    swap: { used: 0, total: 2 * 1024 ** 3 },
    load: [load, 1.5, 1.2],
    // a share of one core, as sysinfo counts it: 50 % of one of four cores
    claude: { cpu: 50, rss: 300 * 1024 ** 2 },
  },
});

test("tile: CPU and memory gauges, Claude's CPU and memory", () => {
  const t = showPane("system", TILE);
  expect(document.querySelector(".pane-body")?.textContent).toContain(
    "waiting",
  );
  act(() => t.push(sample(2)));
  expect(
    texts(".system-tile .sys-row").map((t) => t.replace(/\s+/g, " ")),
  ).toEqual(["CPU 50 %", "memory 8.0GB / 16.0GB", "claude 13 % CPU · 300.0MB"]);
  expect(
    Array.from(document.querySelectorAll(".system-tile .gauge")).map((g) =>
      g.getAttribute("aria-label"),
    ),
  ).toEqual(["50 %", "50 %"]);
});

test("full: per core, swap, load and the history", () => {
  const t = showPane("system", FULL);
  act(() => t.push(sample(2)));
  act(() => t.push(sample(3)));
  expect(document.querySelectorAll(".sys-core").length).toBe(4);
  expect(document.querySelector(".system-full")?.textContent).toContain(
    "3.00  1.50  1.20",
  );
  expect(document.querySelector(".system-full")?.textContent).toContain(
    "last 2 s",
  );
  expect(useBoard.getState().systemHistory.length).toBe(2);
  // samples are not news: the edge stays quiet and no unread dot appears
  expect(document.querySelector('[data-view="system"]')?.className).toContain(
    "edge-quiet",
  );
});

test("samples are asked for only while a system pane is on screen", () => {
  const sent: string[] = [];
  useUi.setState({
    tree: {
      split: "right",
      size: 0.5,
      first: { view: "commands" },
      second: { view: "system" },
    },
    focused: "f",
  });
  render(
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f.type),
        copy: () => {},
        history: async () => [],
      }}
    >
      <Shell />
    </BoardContext.Provider>,
  );
  act(() => useBoard.setState({ connection: "open" }));
  expect(sent.filter((x) => x.startsWith("system"))).toEqual(["system_on"]);
  act(() => useUi.setState({ zoomed: "f" })); // the system pane is zoomed away
  act(() => useUi.setState({ zoomed: null }));
  act(() => useUi.setState({ windowVisible: false }));
  expect(sent.filter((x) => x.startsWith("system"))).toEqual([
    "system_on",
    "system_off",
    "system_on",
    "system_off",
  ]);
});

test("full: the sparklines grow with the pane (9.8b)", () => {
  const heights = (size: { w: number; h: number }) => {
    const t = showPane("system", size);
    act(() => t.push(sample(2)));
    const out = Array.from(
      document.querySelectorAll<HTMLCanvasElement>(".system-full .sparkline"),
    ).map((c) => c.style.height);
    reset();
    return out;
  };
  const normal = heights(FULL);
  const big = heights({ w: 1600, h: 1000 });
  expect(normal).toEqual(["88px", "88px", "88px"]); // 700 / 8
  expect(big).toEqual(["125px", "125px", "125px"]); // 1000 / 8
});

test("by priority, as many blocks as fit; '…' when one is left out (9.8c)", () => {
  const blocksAt = (size: { w: number; h: number }) => {
    const t = showPane("system", size);
    act(() => t.push(sample(2)));
    const out = {
      blocks: Array.from(
        document.querySelectorAll(".pane-body [data-block]"),
      ).map((b) => b.getAttribute("data-block")),
      more: document.querySelector(".pane-counters .more") != null,
    };
    reset();
    return out;
  };
  expect(blocksAt({ w: 200, h: 90 })).toEqual({
    blocks: ["gauges", "claude"],
    more: true,
  });
  expect(blocksAt(TILE)).toEqual({ blocks: ["gauges", "claude"], more: true });
  const all = ["gauges", "claude", "swapload", "cores", "sparks"];
  expect(blocksAt(FULL)).toEqual({ blocks: all, more: false });
  expect(blocksAt({ w: 1600, h: 1000 })).toEqual({ blocks: all, more: false });
  // a full view without room for the sparklines leaves them out
  expect(blocksAt({ w: 500, h: 260 })).toEqual({
    blocks: ["gauges", "claude", "swapload", "cores"],
    more: true,
  });
});
