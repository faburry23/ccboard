import { act, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import frames from "../../../tests/fixtures/frames/mixed.json";
import { PANES } from "../panes/registry";
import { BoardContext } from "../shell/context";
import { Shell } from "../shell/Shell";
import { useBoard } from "../store/store";
import type { ClientFrame, ServerFrame, UserPaneInfo } from "../store/types";
import { useUi } from "../store/ui";
import { reset } from "../test/board";
import { attach } from "../transport/connect";
import { FakeTransport } from "../transport/fake";
import "../panes";

afterEach(() => {
  reset();
  delete PANES["letters"];
  delete PANES["clock"];
  vi.restoreAllMocks();
});

const info = (query = false): UserPaneInfo => ({
  manifest: {
    id: "letters",
    title: "Letters",
    kind: "passive",
    slices: ["turns", "events", "status"],
    version: "1.0.0",
    entry: "index.html",
    permissions: { query, network: [] },
  },
  accepted: { query, network: [] },
});

function board(pane: UserPaneInfo) {
  const sent: ClientFrame[] = [];
  const t = new FakeTransport(frames as ServerFrame[]);
  attach(t);
  t.connect();
  act(() => t.push({ type: "panes", panes: [pane] }));
  useUi.setState({ tree: { view: "letters" }, focused: "" });
  render(
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f),
        copy: () => {},
        history: async () => [],
      }}
    >
      <Shell sizes={{ "": { w: 800, h: 500 } }} />
    </BoardContext.Provider>,
  );
  const iframe =
    document.querySelector<HTMLIFrameElement>(".user-pane iframe")!;
  const got: Record<string, unknown>[] = [];
  vi.spyOn(iframe.contentWindow!, "postMessage").mockImplementation(
    (m: unknown) => void got.push(m as Record<string, unknown>),
  );
  const say = (m: Record<string, unknown>) =>
    act(() => {
      window.dispatchEvent(
        new MessageEvent("message", {
          data: { ccboard: 1, ...m },
          source: iframe.contentWindow,
        }),
      );
    });
  return { t, sent, iframe, got, say };
}
const last = (got: Record<string, unknown>[], type: string) =>
  [...got].reverse().find((m) => m.type === type);

test("an installed pane runs sandboxed from its own address, and gets its slices", () => {
  const { t, iframe, got, say } = board(info());
  expect(iframe.getAttribute("src")).toBe("/panes/letters/index.html");
  expect(iframe.getAttribute("sandbox")).toBe("allow-scripts");
  say({ type: "hello" });
  const init = last(got, "init") as {
    slices: { turns: { entries: { turn: number }[] } };
    events: unknown[];
    props: { mode: string };
  };
  expect(init.slices.turns.entries.map((x) => x.turn)).toEqual([1, 2, 3]);
  expect(init.events.length).toBeGreaterThan(10);
  expect(init.props.mode).toBe("full");
  // a new turn: the slice again, and the new events
  act(() =>
    t.push({
      type: "state",
      sub: "main",
      slice: "turns",
      delta: { op: "upsert", key: "4", value: { turn: 4 } },
    }),
  );
  const slice = last(got, "slice") as {
    name: string;
    value: { entries: unknown[] };
  };
  expect(slice.name).toBe("turns");
  expect(slice.value.entries.length).toBe(4);
  act(() =>
    t.push({
      type: "events",
      sub: "main",
      replay: false,
      history: false,
      events: [{ kind: "UserPrompt", turn: 4, seq: 900, text: "aaa" }],
    } as ServerFrame),
  );
  expect((last(got, "events") as { events: { seq: number }[] }).events).toEqual(
    [{ kind: "UserPrompt", turn: 4, seq: 900, text: "aaa" }],
  );
  // a click in the pane selects in every pane
  say({ type: "select", sel: { turn: 2 } });
  expect(useBoard.getState().selection?.turn).toBe(2);
});

test("a query with a req the server cannot read is answered, never left waiting", () => {
  // review PRO-20: the server reads `req` and `limit` as whole numbers; a frame with 2.5
  // did not parse there and the pane's promise never resolved
  const { say, got, sent } = board(info(true));
  say({ type: "query", req: 2.5, sql: "select 1" });
  expect(last(got, "reply")).toMatchObject({ req: 2.5 });
  expect((last(got, "reply") as { error?: string }).error).toMatch(/req/);
  expect(sent.some((f) => f.type === "query")).toBe(false);
  say({ type: "query", req: 9, sql: "select 1", limit: 3.7 });
  expect(sent.find((f) => f.type === "query")).toMatchObject({
    req: 9,
    limit: 3,
  });
});

test("query is refused without the permission, asked for with it", () => {
  const refused = board(info(false));
  refused.say({ type: "query", req: 7, sql: "select 1" });
  expect(last(refused.got, "reply")).toMatchObject({
    req: 7,
    error: "this pane may not query the database (permissions.query)",
  });
  expect(refused.sent.some((f) => f.type === "query")).toBe(false);
  reset();
  delete PANES["letters"];
  const allowed = board(info(true));
  allowed.say({ type: "query", req: 8, sql: "select 1" });
  expect(allowed.sent.find((f) => f.type === "query")).toMatchObject({
    pane: "letters",
    req: 8,
    sql: "select 1",
  });
  act(() =>
    allowed.t.push({
      type: "query",
      pane: "letters",
      req: 8,
      result: { columns: ["1"], rows: [[1]] },
    }),
  );
  expect(last(allowed.got, "reply")).toMatchObject({
    req: 8,
    value: { columns: ["1"], rows: [[1]] },
  });
  // delivered answers are forgotten: a pane asking every second must not grow the store
  expect(useBoard.getState().queryReplies).toEqual({});
});

test("settings are the pane's own, 64 KB at most", () => {
  const { sent, got, say } = board(info());
  say({ type: "settings.set", req: 1, key: "color", value: "red" });
  expect(sent.filter((f) => f.type === "settings_put").pop()).toEqual({
    type: "settings_put",
    values: { "pane:letters": { color: "red" } },
  });
  say({ type: "settings.get", req: 2, key: "color" });
  expect(last(got, "reply")).toMatchObject({ req: 2, value: "red" });
  say({ type: "settings.set", req: 3, key: "big", value: "x".repeat(70_000) });
  expect(last(got, "reply")).toMatchObject({
    req: 3,
    error: "a pane's settings hold 64 KB at most",
  });
});

test("a pane that stops answering shows failed · reload", () => {
  vi.useFakeTimers();
  try {
    board(info());
    act(() => void vi.advanceTimersByTime(16_000));
    expect(document.querySelector(".user-pane-failed")?.textContent).toBe(
      "letters failed · reload",
    );
  } finally {
    vi.useRealTimers();
  }
});

test("ccboard pane dev: the board shows that pane alone and reloads it on a change", () => {
  window.history.replaceState(null, "", "/?pane=letters");
  try {
    const { t, sent, iframe } = board(info());
    act(() => t.connect()); // a connection: the pane alone, the saved layout left alone
    expect(useUi.getState().tree).toEqual({ view: "letters" });
    expect(sent.some((f) => f.type === "layout_get")).toBe(false);
    act(() => t.push({ type: "pane_reload", id: "letters" }));
    const now = document.querySelector(".user-pane iframe");
    expect(now).not.toBe(iframe); // a new iframe: the page loaded again
  } finally {
    window.history.replaceState(null, "", "/");
  }
});

test("a session switch starts the pane again from the new session (PAN-3, PAN-7)", () => {
  const { t, got, say } = board(info());
  say({ type: "hello" });
  const first = last(got, "init") as { session: { id: string } };
  expect(first.session.id).toBe("mixed");
  // another session, whose log lines start low again, below the old session's last seq
  act(() =>
    t.push({
      type: "session",
      sub: "main",
      switched: true,
      session: { id: "other", path: "other.jsonl", cwd: "/Users/dev/api" },
      meta: {},
    } as unknown as ServerFrame),
  );
  // every pane starts afresh (PAN-7): a new iframe, which says hello again
  const frame = document.querySelector<HTMLIFrameElement>(".user-pane iframe")!;
  const now: Record<string, unknown>[] = [];
  vi.spyOn(frame.contentWindow!, "postMessage").mockImplementation(
    (m: unknown) => void now.push(m as Record<string, unknown>),
  );
  act(() => {
    window.dispatchEvent(
      new MessageEvent("message", {
        data: { ccboard: 1, type: "hello" },
        source: frame.contentWindow,
      }),
    );
  });
  const again = last(now, "init") as {
    session: { id: string };
    events: unknown[];
  };
  expect(again.session.id).toBe("other");
  expect(again.events).toEqual([]);
  act(() =>
    t.push({
      type: "events",
      sub: "main",
      replay: false,
      history: false,
      events: [
        { kind: "UserPrompt", turn: 1, seq: 2, text: "hi", queued: false },
      ],
    } as unknown as ServerFrame),
  );
  const fresh = last(now, "events") as { events: { seq: number }[] };
  expect(fresh.events.map((e) => e.seq)).toEqual([2]);
});

test("the clock (an active pane) hidden for 15 s is not failed when it shows again (PAN-4)", () => {
  vi.useFakeTimers();
  try {
    const clock: UserPaneInfo = {
      manifest: { ...info().manifest, id: "clock", kind: "active" },
      accepted: { query: false, network: [] },
    };
    const t = new FakeTransport(frames as ServerFrame[]);
    attach(t);
    t.connect();
    act(() => t.push({ type: "panes", panes: [clock] }));
    useUi.setState({
      tree: {
        split: "right",
        size: 0.5,
        first: { view: "clock" },
        second: { view: "commands" },
      },
      focused: "s",
    });
    render(
      <BoardContext.Provider
        value={{ send: () => {}, copy: () => {}, history: async () => [] }}
      >
        <Shell sizes={{ f: { w: 400, h: 500 }, s: { w: 400, h: 500 } }} />
      </BoardContext.Provider>,
    );
    expect(document.querySelector(".user-pane iframe")).not.toBeNull();
    // commands zoomed: the clock is hidden, its iframe gone, for 15 s
    act(() => useUi.setState({ zoomed: "s" }));
    expect(document.querySelector(".user-pane iframe")).toBeNull();
    act(() => void vi.advanceTimersByTime(15_000));
    act(() => useUi.setState({ zoomed: null }));
    expect(document.querySelector(".user-pane iframe")).not.toBeNull();
    expect(document.querySelector(".user-pane-failed")).toBeNull();
  } finally {
    vi.useRealTimers();
  }
});

test("a failed pane that answers again is not failed (PAN-4)", () => {
  vi.useFakeTimers();
  try {
    const { say } = board(info());
    act(() => void vi.advanceTimersByTime(16_000));
    expect(document.querySelector(".user-pane-failed")).not.toBeNull();
    say({ type: "pong" });
    expect(document.querySelector(".user-pane-failed")).toBeNull();
  } finally {
    vi.useRealTimers();
  }
});

test("a user pane's found message is the filter box's count (PAN-25)", () => {
  const { say } = board(info());
  say({ type: "hello" });
  act(() => useUi.setState({ filters: { "": "x" }, filterOpen: "" }));
  say({ type: "found", found: { index: -1, total: 3 } });
  expect(document.querySelector('[aria-label="matches"]')?.textContent).toBe(
    "3 matches",
  );
  say({ type: "found", found: null }); // no count
  expect(document.querySelector('[aria-label="matches"]')).toBeNull();
});
