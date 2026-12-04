// Snake (PLAN 3.5, step 5.1): arrows or WASD turn, food makes the snake longer and
// scores; a wall or its own body ends the game, space plays again. It pauses once when
// Claude stops working, like the runner; any key resumes. A swipe turns it. The best
// score is kept in the settings (`games.snake.best`).
import { useCallback, useEffect, useRef, useState } from "react";

import { definePane } from "../../definePane";
import type { PaneManifest, PaneProps } from "../../types";
import {
  GameFrame,
  GameTile,
  stateMessage,
  token,
  useBest,
  useCanvas,
  useClaudeStops,
  useFixedStep,
} from "../common";
import { TICK_MS, newSnake, step, turn, type Dir, type Snake } from "./engine";

const BEST = "games.snake.best";
const CELL = 14;

const KEYS: Record<string, Dir> = {
  ArrowUp: "up",
  ArrowDown: "down",
  ArrowLeft: "left",
  ArrowRight: "right",
  w: "up",
  s: "down",
  a: "left",
  d: "right",
};

const manifest: PaneManifest = {
  timeline: false,
  id: "snake",
  title: "Snake",
  kind: "active",
  slices: ["status"],
  tileThreshold: { w: 300, h: 200 },
};

function Tile() {
  const [best] = useBest(BEST);
  return <GameTile name="Snake" best={best} />;
}

function draw(s: Snake, ctx: CanvasRenderingContext2D): void {
  ctx.strokeStyle = token("--border", "#333");
  ctx.strokeRect(0.5, 0.5, s.w * CELL - 1, s.h * CELL - 1);
  ctx.fillStyle = token("--state-input", "#ffb64c");
  ctx.fillRect(s.food.x * CELL + 3, s.food.y * CELL + 3, CELL - 6, CELL - 6);
  ctx.fillStyle = s.dead
    ? token("--state-approval", "#ff5c5c")
    : token("--state-yours", "#3dd68c");
  for (const c of s.body)
    ctx.fillRect(c.x * CELL + 1, c.y * CELL + 1, CELL - 2, CELL - 2);
}

function Full(props: PaneProps) {
  const [best, record] = useBest(BEST);
  const field = useRef<HTMLDivElement>(null);
  const grid = () => ({
    w: Math.max(8, Math.floor((field.current?.clientWidth ?? 280) / CELL)),
    h: Math.max(6, Math.floor((field.current?.clientHeight ?? 196) / CELL)),
  });
  const [game, setGame] = useState(() => newSnake(20, 14));
  const fresh = () => {
    const { w, h } = grid();
    return newSnake(w, h);
  };
  // the grid the pane has room for, measured again until the game has started: a pane
  // mounted hidden (zoomed away) measures 0 and got the smallest grid (review PAN-21)
  const started = useRef(false);
  useEffect(() => {
    if (!props.visible || started.current) return;
    setGame(fresh());
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [props.visible, props.size.w, props.size.h]);
  const tick = useCallback(() => {
    started.current = true;
    setGame((g) => {
      const next = step(g);
      return next;
    });
  }, []);
  // a game over records its score, once, outside the state updater (review PAN-22)
  useEffect(() => {
    if (game.dead) record(game.score);
  }, [game.dead, game.score, record]);
  useFixedStep(props, TICK_MS, tick);
  const state = useClaudeStops(() =>
    setGame((g) => (g.dead ? g : { ...g, paused: true })),
  );
  const canvas = useCanvas((ctx) => draw(game, ctx));
  const onKey = (key: string) => {
    if (game.paused) return setGame((g) => ({ ...g, paused: false }));
    if (game.dead) {
      if (key === " " || key === "Enter") {
        started.current = false;
        setGame(fresh());
      }
      return;
    }
    const dir = KEYS[key] ?? KEYS[key.toLowerCase()];
    if (dir) setGame((g) => turn(g, dir));
  };
  const start = useRef<{ x: number; y: number } | null>(null);
  const onPointer = (e: React.PointerEvent<HTMLDivElement>) => {
    if (e.type === "pointerdown") {
      start.current = { x: e.clientX, y: e.clientY };
      return;
    }
    const from = start.current;
    start.current = null;
    if (!from) return;
    const [dx, dy] = [e.clientX - from.x, e.clientY - from.y];
    if (Math.max(Math.abs(dx), Math.abs(dy)) < 20) {
      if (game.dead || game.paused) onKey(" ");
      return;
    }
    onKey(
      Math.abs(dx) > Math.abs(dy)
        ? dx > 0
          ? "ArrowRight"
          : "ArrowLeft"
        : dy > 0
          ? "ArrowDown"
          : "ArrowUp",
    );
  };
  const message = game.paused
    ? `${stateMessage(state)} · any key to keep playing`
    : game.dead
      ? "✖ game over · space to play again"
      : null;
  return (
    <GameFrame
      focused={props.focused}
      onKey={onKey}
      onPointer={onPointer}
      label="Snake: arrows turn"
    >
      <div className="game-score" data-score={game.score}>
        score {game.score} · best {Math.max(best, game.score)}
      </div>
      <div className="game-field" ref={field}>
        <canvas
          ref={canvas}
          style={{ width: game.w * CELL, height: game.h * CELL }}
        />
        {message ? (
          <div
            className={`game-message${game.paused && state === "your_turn" ? " good" : ""}`}
          >
            {message}
          </div>
        ) : null}
      </div>
    </GameFrame>
  );
}

export default definePane({ manifest, Tile, Full });
