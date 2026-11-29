import { act, render } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import frames from "../../../../tests/fixtures/frames/mixed.json";
import { BoardContext } from "../../shell/context";
import { Shell } from "../../shell/Shell";
import { useBoard } from "../../store/store";
import type { ClientFrame, ServerFrame } from "../../store/types";
import { useUi } from "../../store/ui";
import { FULL, TILE, reset } from "../../test/board";
import { attach } from "../../transport/connect";
import { FakeTransport } from "../../transport/fake";

afterEach(reset);

// store::search::history's rows (crates/core/src/store/search.rs, Change)
const reply = (path: string): ServerFrame => ({
  type: "file_history",
  sub: "main",
  path,
  rows: [
    {
      session_id: "old2",
      project: "/Users/dev/demo",
      started: "2026-11-20T09:00:00Z",
      turn: 4,
      seq: 80,
      path,
      call_id: "c2",
      added: 5,
      removed: 1,
      prompt: "Rename the greeting",
    },
    {
      session_id: "old1",
      project: "/Users/dev/demo",
      started: "2026-11-02T09:00:00Z",
      turn: 1,
      seq: 9,
      path,
      call_id: "c1",
      added: 12,
      removed: 0,
      prompt: "Create hello.py",
    },
  ],
});

function board(size: { w: number; h: number }) {
  const sent: ClientFrame[] = [];
  const t = new FakeTransport(frames as ServerFrame[]);
  attach(t);
  t.connect();
  useUi.setState({ tree: { view: "history" }, focused: "" });
  render(
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f),
        copy: () => {},
        history: async () => [],
      }}
    >
      <Shell sizes={{ "": size }} />
    </BoardContext.Provider>,
  );
  return { t, sent };
}

test("tile: asks for the newest changed file's history; count and newest", () => {
  const { t, sent } = board(TILE);
  const ask = sent.find((f) => f.type === "file_history");
  expect(ask).toEqual({
    type: "file_history",
    sub: "main",
    path: "/Users/dev/demo/hello.py",
    limit: 50,
  });
  act(() => t.push(reply("/Users/dev/demo/hello.py")));
  expect(document.querySelector(".history-tile")?.textContent).toContain(
    "2 changes in 2 sessions",
  );
  expect(document.querySelector(".history-tile")?.textContent).toContain(
    "newest 2026-11-20 · Rename the greeting",
  );
});

test("full: a selected file is asked for; the table", () => {
  const { t, sent } = board(FULL);
  act(() =>
    useBoard.setState({
      selection: {
        turn: 1,
        file: "/Users/dev/demo/test_hello.py",
        origin: "leaf:x",
      },
    }),
  );
  expect(sent.filter((f) => f.type === "file_history").pop()?.path).toBe(
    "/Users/dev/demo/test_hello.py",
  );
  act(() => t.push(reply("/Users/dev/demo/test_hello.py")));
  const rows = Array.from(
    document.querySelectorAll(".history-table tbody tr"),
  ).map((r) => r.textContent);
  expect(rows).toEqual([
    "2026-11-20demo4+5 −1Rename the greeting",
    "2026-11-02demo1+12 −0Create hello.py",
  ]);
});
