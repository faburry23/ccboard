import { act, cleanup, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { register, PANES } from "../panes/registry";
import type { PaneProps } from "../panes/types";
import { Shell } from "../shell/Shell";
import { resetUi, toggleZoom, useUi } from "../store/ui";
import { loopShouldRun, useActiveLoop } from "./activeLoop";

afterEach(() => {
  cleanup();
  resetUi();
  for (const k of Object.keys(PANES)) delete PANES[k];
  vi.useRealTimers();
});

test("the rule", () => {
  expect(
    loopShouldRun({
      visible: true,
      focused: true,
      mode: "tile",
      zoomed: false,
    }),
  ).toBe(true);
  expect(
    loopShouldRun({
      visible: true,
      focused: false,
      mode: "full",
      zoomed: true,
    }),
  ).toBe(true);
  expect(
    loopShouldRun({
      visible: true,
      focused: false,
      mode: "full",
      zoomed: false,
    }),
  ).toBe(false);
  expect(
    loopShouldRun({
      visible: false,
      focused: true,
      mode: "full",
      zoomed: true,
    }),
  ).toBe(false);
});

test("an active pane's loop stops when it is no longer visible", () => {
  vi.useFakeTimers({
    toFake: ["requestAnimationFrame", "cancelAnimationFrame"],
  });
  let frames = 0;
  const step = () => void (frames += 1);
  function Game(p: PaneProps) {
    useActiveLoop(p, step);
    return <p>game</p>;
  }
  register({
    manifest: {
      id: "game",
      title: "Game",
      kind: "active",
      slices: [],
      tileThreshold: { w: 0, h: 0 },
      keys: [],
    },
    Tile: Game,
    Full: Game,
  });
  useUi.setState({
    tree: {
      split: "right",
      size: 0.5,
      first: { view: "game" },
      second: { view: "cost" },
    },
    focused: "f",
  });
  render(<Shell />);
  act(() => void vi.advanceTimersByTime(100));
  expect(frames).toBeGreaterThan(0);
  act(() => toggleZoom("s")); // the other leaf fills the board: the game is hidden
  const stopped = frames;
  act(() => void vi.advanceTimersByTime(100));
  expect(frames).toBe(stopped);
});
