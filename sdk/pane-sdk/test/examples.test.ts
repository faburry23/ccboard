// The example panes (examples/panes, step 8.3) run against a fake board.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, test, vi } from "vitest";

// @ts-expect-error plain JavaScript
import * as clock from "../../../examples/panes/clock/main.js";
// @ts-expect-error plain JavaScript
import * as sql from "../../../examples/panes/letter-count-sql/main.js";
// @ts-expect-error plain JavaScript
import * as plot from "../../../examples/panes/plot/main.js";
import { fakeBoard, tick } from "./fake";

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));
const props = (extra: Record<string, unknown>) => ({
  mode: "full",
  visible: true,
  focused: false,
  zoomed: false,
  selection: null,
  filter: "",
  following: true,
  ...extra,
});
const reply = (board: ReturnType<typeof fakeBoard>, type: string, value: unknown) => {
  const asked = [...board.sent].reverse().find((m) => m.type === type)!;
  board.say({ type: "reply", req: asked.req, value });
};

test("letter-count is the tutorial", () => {
  for (const f of ["manifest.json", "index.html", "main.js"])
    expect(readFileSync(here(`../../../examples/panes/letter-count/${f}`), "utf8")).toBe(
      readFileSync(here(`./tutorial/${f}`), "utf8"),
    );
});

test("letter-count-sql asks the database for this session and draws the rows", async () => {
  const board = fakeBoard();
  const root = document.createElement("div");
  const started = sql.start(root, board.channel);
  board.init();
  await tick();
  const q = board.sent.find((m) => m.type === "query")!;
  expect(q.params).toEqual(["a", "s1"]);
  expect(String(q.sql)).toContain("FROM answers WHERE session_id = ?");
  board.say({ type: "reply", req: q.req, value: { columns: ["turn", "letters"], rows: [[1, 4], [2, 1]] } });
  await started;
  await tick();
  expect(Array.from(root.querySelectorAll(".row")).map((r) => r.textContent)).toEqual([
    "turn 14",
    "turn 21",
  ]);
  // without the permission, the reason shows
  board.say({ type: "slice", name: "turns", value: { entries: [] } });
  await tick();
  const again = [...board.sent].reverse().find((m) => m.type === "query")!;
  board.say({ type: "reply", req: again.req, error: "this pane may not query the database" });
  await tick();
  await tick();
  expect(root.textContent).toBe("this pane may not query the database");
});

test("clock: its timer runs only while the pane is on screen", async () => {
  const board = fakeBoard();
  const root = document.createElement("div");
  const started = clock.start(root, board.channel);
  board.init();
  const c = await started;
  expect(c.running()).toBe(true);
  board.say({ type: "props", props: props({ visible: false }) });
  expect(c.running()).toBe(false);
  board.say({ type: "props", props: props({ visible: true, mode: "full", focused: true }) });
  expect(c.running()).toBe(true);
  await tick();
  expect(root.textContent).toContain("visible true · focused true");
  board.say({ type: "props", props: props({ visible: false }) }); // stop it for the next test
});

test("plot: the series from the slices, the pick from the settings, a dot selects", async () => {
  const board = fakeBoard();
  const root = document.createElement("div");
  const started = plot.start(root, board.channel);
  board.init({
    slices: {
      turns: { entries: [{ turn: 1, duration_ms: 10000 }, { turn: 2, duration_ms: 4000 }] },
      cost: { per_turn: { "1": { output: 300 }, "2": { output: 50 } } },
    },
  });
  await tick();
  reply(board, "settings.get", "tokens");
  await started;
  expect(root.querySelector("select")?.value).toBe("tokens");
  expect(root.querySelectorAll("circle").length).toBe(2);
  (root.querySelector("circle") as SVGElement).dispatchEvent(new MouseEvent("click"));
  expect([...board.sent].reverse().find((m) => m.type === "select")).toMatchObject({
    sel: { turn: 1 },
  });
  const select = root.querySelector("select")!;
  select.value = "duration";
  select.dispatchEvent(new Event("change"));
  expect([...board.sent].reverse().find((m) => m.type === "settings.set")).toMatchObject({
    key: "series",
    value: "duration",
  });
  expect(plot.pointsOf({ turns: { entries: [{ turn: 3, duration_ms: 2000 }] } })).toEqual([[3, 2]]);
});

test("plot: a running turn is not plotted at 0; an unknown saved pick does not throw (PAN-17)", async () => {
  const turns = { entries: [{ turn: 1, duration_ms: null }, { turn: 2, duration_ms: 3000 }] };
  expect(plot.SERIES.duration[1]({ turns })).toEqual([[2, 3]]);
  const board = fakeBoard();
  const root = document.createElement("div");
  const started = plot.start(root, board.channel);
  board.init({ slices: { turns } });
  await tick();
  reply(board, "settings.get", "context"); // an old pick: no such series now
  await started;
  expect(Object.keys(plot.SERIES)).toContain(root.querySelector("select")?.value);
});

test("clock: hidden for 15 s, it ticks nothing, and runs again when shown (phase 9's done-when)", async () => {
  vi.useFakeTimers();
  try {
    const board = fakeBoard();
    const root = document.createElement("div");
    const started = clock.start(root, board.channel);
    board.init();
    const c = await started;
    const before = c.ticks();
    board.say({ type: "props", props: props({ visible: false }) });
    vi.advanceTimersByTime(15_000);
    expect(c.running()).toBe(false);
    expect(c.ticks()).toBe(before); // nothing ran while hidden
    board.say({ type: "props", props: props({ visible: true, mode: "full", focused: true }) });
    expect(c.running()).toBe(true);
    vi.advanceTimersByTime(2_000);
    expect(c.ticks()).toBe(before + 2);
    board.say({ type: "props", props: props({ visible: false }) }); // stop it for the next test
  } finally {
    vi.useRealTimers();
  }
});
