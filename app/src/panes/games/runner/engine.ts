// The runner's rules, a port of ref:src/ccview/ui/play.py: space (or up) jumps,
// obstacles scroll in, the score counts distance, the speed grows with it. One `step` is
// the reference's tick (1/15 s); positions are in cells. No drawing here.

export const TICK_MS = 1000 / 15;
export const RUNNER_COL = 4;
const JUMP_V = 2.6;
const GRAVITY = 0.45;
export const OBSTACLES = ["▲", "▲▲", "█"];

export interface Obstacle {
  x: number;
  glyph: string;
}

export interface Runner {
  y: number;
  vy: number;
  /** Distance run, in cells. */
  x: number;
  speed: number;
  obstacles: Obstacle[];
  score: number;
  dead: boolean;
  /** Paused because Claude stopped working; any key resumes. */
  paused: boolean;
  frame: number;
}

export const newRunner = (): Runner => ({
  y: 0,
  vy: 0,
  x: 0,
  speed: 0.6,
  obstacles: [],
  score: 0,
  dead: false,
  paused: false,
  frame: 0,
});

/** Space or up: resume after a pause, restart after a crash, else jump from the ground. */
export function jump(s: Runner): Runner {
  if (s.paused) return { ...s, paused: false };
  if (s.dead) return newRunner();
  return s.y <= 0 ? { ...s, vy: JUMP_V } : s;
}

/** One tick in a field `width` cells wide; `rand` in [0, 1). */
export function step(
  s: Runner,
  width: number,
  rand: () => number = Math.random,
): Runner {
  const out = { ...s, frame: s.frame + 1 };
  if (s.dead || s.paused) return out;
  out.x = s.x + s.speed;
  out.score = Math.floor(out.x);
  out.speed = Math.min(1.6, 0.6 + out.x / 1500);
  out.vy = s.vy - GRAVITY;
  out.y = Math.max(0, s.y + out.vy);
  if (out.y === 0) out.vy = 0;
  out.obstacles = s.obstacles
    .filter((o) => o.x > -3)
    .map((o) => ({ ...o, x: o.x - out.speed }));
  const last = out.obstacles[out.obstacles.length - 1];
  const gap = 18 + Math.floor(rand() * 23); // 18..40, as the reference
  if (!last || last.x < width - gap)
    out.obstacles.push({
      x: width,
      glyph: OBSTACLES[Math.floor(rand() * OBSTACLES.length)],
    });
  out.dead = out.obstacles.some(
    (o) =>
      o.x - 1 <= RUNNER_COL &&
      RUNNER_COL <= o.x + o.glyph.length - 1 &&
      out.y < 1 + (o.glyph === "█" ? 0.6 : 0),
  );
  return out;
}
