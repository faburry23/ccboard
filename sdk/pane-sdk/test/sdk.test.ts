import { expect, test } from "vitest";

import { EVENTS_MAX, connect, render, windowChannel } from "../src/index";
import { fakeBoard, tick } from "./fake";

test("connect says hello, resolves on init, answers pings", async () => {
  const board = fakeBoard();
  const waiting = connect(board.channel);
  expect(board.sent).toEqual([{ ccboard: 1, type: "hello" }]);
  board.init();
  const pane = await waiting;
  expect(pane.id).toBe("letter-count");
  expect(pane.props.mode).toBe("full");
  expect(pane.slices.turns).toEqual({ entries: [{ turn: 1 }] });
  expect(pane.status?.state).toBe("working");
  board.say({ type: "ping" });
  expect(board.sent.at(-1)).toEqual({ ccboard: 1, type: "pong" });
});

test("props, slices, events and status reach their callbacks; messages of others do not", async () => {
  const board = fakeBoard();
  const waiting = connect(board.channel);
  board.init();
  const pane = await waiting;
  const seen: string[] = [];
  pane.onProps((p) => seen.push(`props ${p.mode}`));
  pane.onSlice<{ entries: unknown[] }>("turns", (t) => seen.push(`turns ${t.entries.length}`));
  pane.onEvents((e) => seen.push(`events ${e.length}`));
  const off = pane.onStatus((s) => seen.push(`status ${s?.state}`));
  expect(pane.props.size).toEqual({ w: 600, h: 400 }); // 9.8: the pane's size
  board.say({ type: "props", props: { ...pane.props, mode: "tile" } });
  board.say({ type: "slice", name: "turns", value: { entries: [1, 2] } });
  board.say({ type: "slice", name: "cost", value: {} });
  board.say({ type: "events", events: [{ kind: "UserPrompt", turn: 2, seq: 9 }] });
  board.say({ type: "status", status: { state: "your_turn", doing: "" } });
  off();
  board.say({ type: "status", status: { state: "working", doing: "" } });
  board.say({ type: "props" }); // no props: ignored
  expect(seen).toEqual([
    "props tile",
    "turns 2",
    "events 1",
    "status your_turn",
  ]);
  expect(pane.events.length).toBe(1);
  expect(pane.slices.cost).toEqual({});
});

test("calls: select and copy are sent; history, query and settings wait for the reply", async () => {
  const board = fakeBoard();
  const waiting = connect(board.channel);
  board.init();
  const pane = await waiting;
  pane.select({ turn: 3 });
  pane.copy("hi");
  pane.found({ index: -1, total: 4 });
  pane.found(null);
  expect(board.sent.slice(1)).toEqual([
    { ccboard: 1, type: "select", sel: { turn: 3 } },
    { ccboard: 1, type: "copy", text: "hi" },
    { ccboard: 1, type: "found", found: { index: -1, total: 4 } },
    { ccboard: 1, type: "found", found: null },
  ]);
  const rows = pane.query("SELECT 1", [], 5);
  const q = board.sent.at(-1)!;
  expect(q).toMatchObject({ type: "query", sql: "SELECT 1", limit: 5 });
  board.say({ type: "reply", req: q.req, value: { columns: ["1"], rows: [[1]] } });
  expect(await rows).toEqual({ columns: ["1"], rows: [[1]] });
  const refused = pane.query("SELECT 2");
  board.say({ type: "reply", req: board.sent.at(-1)!.req, error: "no permission" });
  await expect(refused).rejects.toThrow("no permission");
  const saved = pane.settings.set("color", "red");
  board.say({ type: "reply", req: board.sent.at(-1)!.req, value: true });
  await saved;
  expect(board.sent.at(-1)).toMatchObject({ type: "settings.set", key: "color", value: "red" });
  const color = pane.settings.get<string>("color");
  board.say({ type: "reply", req: board.sent.at(-1)!.req, value: "red" });
  expect(await color).toBe("red");
});

test("render draws the view for the mode, again after a change, once per burst", async () => {
  const board = fakeBoard();
  const waiting = connect(board.channel);
  board.init();
  const pane = await waiting;
  const root = document.createElement("div");
  let draws = 0;
  const stop = render(
    pane,
    {
      tile: (el) => void (el.textContent = `tile ${++draws}`),
      full: (el) => void (el.textContent = `full ${++draws}`),
    },
    root,
  );
  expect(root.textContent).toBe("full 1");
  for (let i = 0; i < 5; i++)
    board.say({ type: "events", events: [{ kind: "x", turn: 1, seq: i }] });
  await tick();
  expect(root.textContent).toBe("full 2");
  board.say({ type: "props", props: { ...pane.props, mode: "tile" } });
  await tick();
  expect(root.textContent).toBe("tile 3");
  stop();
  board.say({ type: "events", events: [] });
  await tick();
  expect(draws).toBe(3);
});

test("a pane keeps the newest EVENTS_MAX events, as the board does (PAN-16)", async () => {
  const board = fakeBoard();
  const waiting = connect(board.channel);
  board.init();
  const pane = await waiting;
  const batch = (from: number) =>
    Array.from({ length: 1000 }, (_, i) => ({ kind: "Notice", turn: 1, seq: from + i }));
  for (let k = 0; k < 7; k++) board.say({ type: "events", events: batch(k * 1000) });
  expect(pane.events.length).toBe(EVENTS_MAX);
  expect(pane.events[0].seq).toBe(2000);
  expect(pane.events.at(-1)?.seq).toBe(6999);
});

test("the page's channel hears the board only, not another frame or window (PAN-25)", () => {
  const parent = {} as Window;
  const page = new EventTarget() as EventTarget & { parent: Window };
  page.parent = parent;
  const heard: unknown[] = [];
  const off = windowChannel(page as unknown as Window).listen((m) => heard.push(m));
  const from = (source: unknown, data: unknown) =>
    page.dispatchEvent(new MessageEvent("message", { data, source: source as Window }));
  from({} as Window, { ccboard: 1, type: "ping" }); // another frame
  from(null, { ccboard: 1, type: "ping" }); // the page itself
  from(parent, { ccboard: 1, type: "ping" }); // the board
  off();
  from(parent, { ccboard: 1, type: "ping" }); // after off: nothing
  expect(heard).toEqual([{ ccboard: 1, type: "ping" }]);
});
