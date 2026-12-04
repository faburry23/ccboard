// Runner (PLAN 3.5, step 5.1): the reference's `ccview play`. Space or up jumps; any
// obstacle hit ends the run; space plays again. When Claude stops working the game
// pauses once and says why in large type; any key resumes it. A tap jumps. The best
// score is kept in the settings (`games.runner.best`).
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
import {
  RUNNER_COL,
  TICK_MS,
  jump,
  newRunner,
  step,
  type Runner,
} from "./engine";

const BEST = "games.runner.best";
const CELL_W = 10;
const CELL_H = 18;

const manifest: PaneManifest = {
  timeline: false,
  id: "runner",
  title: "Runner",
  kind: "active",
  slices: ["status"],
  tileThreshold: { w: 300, h: 160 },
};

function Tile() {
  const [best] = useBest(BEST);
  return <GameTile name="Runner" best={best} />;
}

function draw(
  s: Runner,
  ctx: CanvasRenderingContext2D,
  w: number,
  h: number,
): void {
  const fg = token("--fg", "#e6e9ef");
  const dim = token("--fg-dim", "#818996");
  const bad = token("--state-approval", "#ff5c5c");
  ctx.font = `15px ${token("--font-mono", "monospace")}`;
  ctx.textBaseline = "bottom";
  const ground = h - CELL_H;
  ctx.fillStyle = dim;
  const cols = Math.ceil(w / CELL_W);
  for (let i = 0; i < cols; i++)
    ctx.fillText(
      (i + Math.floor(s.x)) % 7 ? "─" : "┬",
      i * CELL_W,
      ground + CELL_H,
    );
  ctx.fillStyle = s.dead ? bad : fg;
  for (const o of s.obstacles)
    for (let k = 0; k < o.glyph.length; k++)
      ctx.fillText(o.glyph[k], (Math.floor(o.x) + k) * CELL_W, ground);
  const glyph = s.dead ? "✖" : Math.floor(s.frame / 3) % 2 ? "ᗤ" : "ᗧ";
  ctx.fillText(glyph, RUNNER_COL * CELL_W, ground - Math.round(s.y) * CELL_H);
}

function Full(props: PaneProps) {
  const [best, record] = useBest(BEST);
  const [game, setGame] = useState(newRunner);
  const field = useRef<HTMLDivElement>(null);
  const width = () =>
    Math.max(20, Math.floor((field.current?.clientWidth ?? 400) / CELL_W));
  const tick = useCallback(() => {
    setGame((g) => {
      const next = step(g, width());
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
  const canvas = useCanvas((ctx, w, h) => draw(game, ctx, w, h));
  const press = () => setGame(jump);
  const onKey = (key: string) => {
    if (game.paused) setGame((g) => ({ ...g, paused: false }));
    else if (key === " " || key === "ArrowUp" || key === "Enter") press();
    else if (key === "r") setGame(newRunner());
  };
  const message = game.paused
    ? `${stateMessage(state)} · space to keep playing`
    : game.dead
      ? "✖ crashed · space to play again"
      : null;
  return (
    <GameFrame
      focused={props.focused}
      onKey={onKey}
      onPointer={(e) => e.type === "pointerdown" && press()}
      label="Runner: space jumps"
    >
      <div className="game-score" data-score={game.score}>
        score {game.score} · best {Math.max(best, game.score)}
      </div>
      <div className="game-field" ref={field}>
        <canvas ref={canvas} />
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
