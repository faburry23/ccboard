import { act, fireEvent, render } from "@testing-library/react";
import { StrictMode } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { BoardContext } from "../../shell/context";
import { Shell } from "../../shell/Shell";
import { useBoard } from "../../store/store";
import type { ClientFrame, LiveState } from "../../store/types";
import { toggleZoom, useUi } from "../../store/ui";
import { FULL, TILE, reset } from "../../test/board";
import "..";
import * as runner from "./runner/engine";
import * as snake from "./snake/engine";

beforeEach(() => {
  // jsdom draws nothing; the games draw only where there is a 2D context
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(null);
  vi.useFakeTimers({
    toFake: ["requestAnimationFrame", "cancelAnimationFrame"],
  });
});
afterEach(() => {
  reset();
  vi.useRealTimers();
  vi.restoreAllMocks();
});

const status = (state: LiveState) =>
  act(() => useBoard.setState({ status: { state, doing: "" } }));

function board(view: string, size = FULL, other = "cost") {
  const sent: ClientFrame[] = [];
  useUi.setState({
    tree: {
      split: "right",
      size: 0.5,
      first: { view },
      second: { view: other },
    },
    focused: "f",
  });
  render(
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f),
        copy: () => {},
        history: async () => [],
      }}
    >
      <Shell sizes={{ f: size, s: size }} />
    </BoardContext.Provider>,
  );
  return sent;
}
const game = () => document.querySelector<HTMLElement>(".game")!;
const score = () =>
  Number(document.querySelector(".game-score")?.getAttribute("data-score"));
const message = () =>
  document.querySelector(".game-message")?.textContent ?? null;
const play = (ms: number) => act(() => void vi.advanceTimersByTime(ms));
const key = (k: string) =>
  act(() => void fireEvent.keyDown(game(), { key: k }));

test("runner rules: it runs, jumps, crashes into an obstacle", () => {
  let s = runner.newRunner();
  s = runner.jump(s);
  s = runner.step(s, 60, () => 0.99);
  expect(s.y).toBeGreaterThan(0);
  expect(s.score).toBe(0);
  for (let i = 0; i < 10; i++) s = runner.step(s, 60, () => 0.99);
  expect(s.score).toBeGreaterThan(5);
  // an obstacle at the runner's column on the ground: the run ends
  const hit = runner.step(
    {
      ...runner.newRunner(),
      obstacles: [{ x: runner.RUNNER_COL + 1, glyph: "▲" }],
    },
    60,
  );
  expect(hit.dead).toBe(true);
  expect(runner.jump(hit)).toEqual(runner.newRunner()); // space plays again
});

test("snake rules: it eats and grows, never turns straight back, dies at a wall", () => {
  let s = snake.newSnake(10, 6, () => 0);
  s = { ...s, food: { x: s.body[0].x + 1, y: s.body[0].y } };
  s = snake.step(s, () => 0);
  expect([s.score, s.body.length]).toEqual([1, 4]);
  expect(snake.turn(s, "left").next).toBe("right");
  for (let i = 0; i < 10 && !s.dead; i++) s = snake.step(s, () => 0);
  expect(s.dead).toBe(true);
});

test("the runner plays while focused, keeps its keys, and stops when hidden", () => {
  board("runner");
  play(1000);
  const ran = score();
  expect(ran).toBeGreaterThan(5);
  key("z"); // a board key (zoom) stays in the game
  expect(useUi.getState().zoomed).toBeNull();
  act(() => toggleZoom("s")); // the other pane fills the board: the game is hidden
  const stopped = score();
  play(1000);
  expect(score()).toBe(stopped);
});

test("Claude stops working: the game pauses once and says why; any key resumes", () => {
  status("working");
  board("runner");
  play(300);
  status("your_turn");
  expect(message()).toBe("✓ YOUR TURN · space to keep playing");
  const at = score();
  play(1000);
  expect(score()).toBe(at);
  key("x");
  expect(message()).toBeNull();
  play(500);
  expect(score()).toBeGreaterThan(at);
});

test("the best score is saved in the settings and read back", () => {
  const sent = board("snake");
  act(() => useBoard.setState({ settings: { "games.snake.best": 7 } }));
  expect(document.querySelector(".game-score")?.textContent).toContain(
    "best 7",
  );
  play(10_000); // the snake runs into the wall with 0 points: nothing to save
  expect(message()).toContain("game over");
  expect(sent.some((f) => f.type === "settings_put")).toBe(false);
});

test("a new best is sent to the settings", () => {
  const sent = board("runner");
  play(4000); // runs until the first obstacle ends it, with some distance
  expect(message()).toContain("crashed");
  const put = sent.find((f) => f.type === "settings_put");
  expect(put?.values).toEqual({ "games.runner.best": score() });
});

test("the tile: name, best, and an invitation while Claude works", () => {
  status("working");
  board("snake", TILE);
  expect(document.querySelector(".game-tile")?.textContent).toContain(
    "Claude is working, play while you wait",
  );
});

test("snake mounted hidden takes the grid it has room for once shown (PAN-21)", () => {
  // a hidden leaf measures 0 × 0; shown, the field is 400 × 300
  let shown = false;
  for (const k of ["clientWidth", "clientHeight"] as const)
    Object.defineProperty(HTMLElement.prototype, k, {
      configurable: true,
      get: () => (shown ? (k === "clientWidth" ? 400 : 300) : 0),
    });
  try {
    useUi.setState({ zoomed: "s" }); // the snake's leaf is zoomed away at mount
    board("snake");
    const width = () =>
      parseFloat(
        document.querySelector<HTMLCanvasElement>(".game-field canvas")!.style
          .width,
      );
    const small = width();
    shown = true;
    act(() => toggleZoom("s")); // back: every pane, the snake's too
    expect(width()).toBeGreaterThan(small);
  } finally {
    for (const k of ["clientWidth", "clientHeight"] as const)
      delete (HTMLElement.prototype as unknown as Record<string, unknown>)[k];
  }
});

test("a new best is sent once, even where updaters run twice (StrictMode; PAN-22)", () => {
  const sent: ClientFrame[] = [];
  useUi.setState({
    tree: {
      split: "right",
      size: 0.5,
      first: { view: "runner" },
      second: { view: "cost" },
    },
    focused: "f",
  });
  render(
    <StrictMode>
      <BoardContext.Provider
        value={{
          send: (f) => void sent.push(f),
          copy: () => {},
          history: async () => [],
        }}
      >
        <Shell sizes={{ f: FULL, s: FULL }} />
      </BoardContext.Provider>
    </StrictMode>,
  );
  play(4000);
  expect(message()).toContain("crashed");
  expect(sent.filter((f) => f.type === "settings_put")).toEqual([
    { type: "settings_put", values: { "games.runner.best": score() } },
  ]);
});
