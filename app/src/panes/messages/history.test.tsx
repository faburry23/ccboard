// History on demand (additions.md 3): a selected turn older than the events the board
// keeps is asked for, shown alone under a "history from turn N" bar, and End/f/the bar
// go back to live.
import { act, render, screen, waitFor } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import frames from "../../../../tests/fixtures/frames/mixed.json";
import "..";
import { BoardContext } from "../../shell/context";
import { Shell, paneAction } from "../../shell/Shell";
import { useBoard } from "../../store/store";
import type { BoardEvent, ServerFrame } from "../../store/types";
import { useUi } from "../../store/ui";
import { reset } from "../../test/board";
import { attach } from "../../transport/connect";
import { FakeTransport } from "../../transport/fake";

afterEach(reset);

test("an older turn is loaded, shown detached, and End goes back to live", async () => {
  const t = new FakeTransport(frames as ServerFrame[]);
  attach(t);
  t.connect();
  const all = useBoard.getState().events;
  // the board kept only turn 3 (older events fell out of the ring)
  act(() => useBoard.setState({ events: all.filter((e) => e.turn === 3) }));
  const asked: number[] = [];
  const history = async (turn: number): Promise<BoardEvent[]> => {
    asked.push(turn);
    return all.filter((e) => e.turn === turn);
  };
  useUi.setState({ tree: { view: "messages" }, focused: "" });
  render(
    <BoardContext.Provider value={{ send: () => {}, copy: () => {}, history }}>
      <Shell sizes={{ "": { w: 900, h: 600 } }} />
    </BoardContext.Provider>,
  );
  expect(screen.queryByText(/Fix the greeting/)).toBeNull();
  act(() =>
    useBoard.setState({
      selection: { turn: 1, origin: "leaf:x", src: "turns" },
    }),
  );
  await waitFor(() =>
    expect(screen.getByText(/history from turn 1/)).toBeTruthy(),
  );
  expect(asked).toEqual([1]);
  expect(screen.getByText("Fix the greeting and run the tests")).toBeTruthy();
  expect(screen.queryByText("also update the README")).toBeNull();
  act(() => paneAction("catch_up", ""));
  expect(screen.queryByText(/history from turn/)).toBeNull();
  expect(screen.getByText("also update the README")).toBeTruthy();
});
