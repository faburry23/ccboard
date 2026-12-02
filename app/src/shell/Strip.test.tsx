import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import frames from "../../../tests/fixtures/frames/mixed.json";
import { BoardContext } from "./context";
import { Shell } from "./Shell";
import type { ClientFrame, ServerFrame } from "../store/types";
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
