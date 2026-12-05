import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import frames from "../../../tests/fixtures/frames/mixed.json";
import { BoardContext } from "./context";
import { type Hit, openHit } from "./Search";
import { Shell } from "./Shell";
import type { ClientFrame, ServerFrame } from "../store/types";
import { useBoard } from "../store/store";
import { useUi } from "../store/ui";
import { attach } from "../transport/connect";
import { FakeTransport } from "../transport/fake";
import { reset } from "../test/board";
import "../panes/index";

afterEach(() => {
  reset();
  vi.useRealTimers();
});

/** A fixed "now": a test never reads the clock. */
const NOW = 1_800_000_000_000;

function board() {
  const t = new FakeTransport(frames as ServerFrame[]);
  attach(t);
  t.connect();
  useUi.setState({ tree: { view: "commands" }, focused: "" });
  const sent: ClientFrame[] = [];
  render(
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f),
        copy: () => {},
        history: async () => [],
      }}
    >
      <Shell sizes={{ "": { w: 900, h: 600 } }} />
    </BoardContext.Provider>,
  );
  return { t, sent };
}

const live = (sessions: unknown[]): ServerFrame =>
  ({ type: "live", sessions }) as ServerFrame;

test("one running session: no rows; several: one row each, a click follows it (3.2)", () => {
  vi.useFakeTimers({
    now: NOW,
    toFake: ["Date", "setInterval", "clearInterval"],
  });
  const { t, sent } = board();
  act(() =>
    t.push(live([{ id: "mixed", cwd: "/Users/dev/demo", state: "your_turn" }])),
  );
  expect(screen.queryByLabelText("running sessions")).toBeNull();
  act(() =>
    t.push(
      live([
        {
          id: "other",
          cwd: "/Users/dev/api",
          state: "working",
          since: NOW - 65_000,
        },
        { id: "mixed", cwd: "/Users/dev/demo", state: "your_turn" },
      ]),
    ),
  );
  const rows = Array.from(document.querySelectorAll(".strip-row"));
  expect(rows.map((r) => r.getAttribute("data-session"))).toEqual([
    "other",
    "mixed",
  ]);
  expect(rows[0].textContent).toBe("◐ WORKING · 1m05s · api");
  expect(rows[1].textContent).toBe("✓ YOUR TURN · demo · on the board");
  expect(rows[1].className).toContain("current");
  // the one on the board: nothing; another: the board follows it
  fireEvent.click(rows[1]);
  expect(sent.filter((f) => f.type === "subscribe")).toEqual([]);
  fireEvent.click(rows[0]);
  expect(sent.filter((f) => f.type === "subscribe")).toEqual([
    {
      type: "subscribe",
      sub: "main",
      project: null,
      session: "other",
      history: "all",
    },
  ]);
  // the pinned session is gone: the rows go, and the board follows live again
  act(() => t.push(live([])));
  expect(screen.queryByLabelText("running sessions")).toBeNull();
  const subs = sent.filter((f) => f.type === "subscribe");
  expect(subs[subs.length - 1]).toEqual({
    type: "subscribe",
    sub: "main",
    project: null,
    history: "all",
  });
});

const two = live([
  { id: "other", cwd: "/Users/dev/api", state: "working" },
  { id: "mixed", cwd: "/Users/dev/demo", state: "your_turn" },
]);

test("a reconnect forgets the running sessions until the server lists them (BRD-12)", () => {
  const { t } = board();
  act(() => t.push(two));
  expect(document.querySelectorAll(".strip-row").length).toBe(2);
  // the server comes back with nothing running: it sends no `live` at all
  act(() => useBoard.setState({ connection: "closed" }));
  act(() => useBoard.setState({ connection: "open" }));
  expect(useBoard.getState().live).toEqual([]);
  expect(document.querySelectorAll(".strip-row").length).toBe(0);
});

const archived = {
  id: "archived1",
  started: "2026-11-24T10:00:01Z",
  last_update: null,
  project: "/Users/dev/old",
  title: "An old session",
  turns: 2,
  cost: 0,
  size: 1024,
};

for (const from of ["search", "sessions"] as const) {
  test(`a replay opened from ${from} is not ended when a session pinned before it ends (BRD-28)`, () => {
    const { t, sent } = board();
    act(() => t.push(two));
    fireEvent.click(
      document.querySelector('.strip-row[data-session="other"]')!,
    );
    expect(useBoard.getState().pinned).toBe("other");
    if (from === "search") {
      const hit: Hit = {
        started: archived.started,
        session_id: archived.id,
        project: archived.project,
        turn: 1,
        kind: "prompt",
        line: "x",
      };
      act(() => openHit(hit, (f) => void sent.push(f)));
    } else {
      act(() => void fireEvent.keyDown(window, { key: "s" }));
      act(() => t.push({ type: "sessions", rows: [archived] } as ServerFrame));
      fireEvent.click(document.querySelector('[data-session="archived1"]')!);
    }
    expect(useBoard.getState().pinned).toBeNull();
    const before = sent.length;
    // the session pinned before the replay ends: nothing to do with the replay
    act(() =>
      t.push(
        live([{ id: "mixed", cwd: "/Users/dev/demo", state: "your_turn" }]),
      ),
    );
    expect(useBoard.getState().replaying).toMatchObject({
      session: "archived1",
    });
    expect(sent.slice(before).filter((f) => f.type === "subscribe")).toEqual(
      [],
    );
  });
}

test("back to live forgets a pinned session (BRD-28)", () => {
  const { t } = board();
  act(() => t.push(two));
  act(() =>
    useBoard.setState({
      pinned: "other",
      replaying: { session: "archived1", speed: 1 },
    }),
  );
  fireEvent.click(screen.getByText("back to live"));
  expect(useBoard.getState()).toMatchObject({ pinned: null, replaying: null });
});

test("a row clicked during a replay ends the replay (BRD-12)", () => {
  const { t } = board();
  act(() => t.push(two));
  act(() => useBoard.setState({ replaying: { session: "mixed", speed: 1 } }));
  fireEvent.click(document.querySelector('.strip-row[data-session="other"]')!);
  expect(useBoard.getState().replaying).toBeNull();
  expect(useBoard.getState().pinned).toBe("other");
});
