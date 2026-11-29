// Snake's rules: a grid, the snake moves one cell a step, food makes it longer and
// scores a point, a wall or its own body ends the game. Arrows or WASD turn it (never
// straight back). No drawing here.

export const TICK_MS = 1000 / 8;

export type Dir = "up" | "down" | "left" | "right";
export interface Cell {
  x: number;
  y: number;
}

export interface Snake {
  w: number;
  h: number;
  /** Head first. */
  body: Cell[];
  dir: Dir;
  /** The turn asked for since the last step (applied at the next one). */
  next: Dir;
  food: Cell;
  score: number;
  dead: boolean;
  /** Paused because Claude stopped working; any key resumes. */
  paused: boolean;
}

const MOVE: Record<Dir, Cell> = {
  up: { x: 0, y: -1 },
  down: { x: 0, y: 1 },
  left: { x: -1, y: 0 },
  right: { x: 1, y: 0 },
};
const OPPOSITE: Record<Dir, Dir> = {
  up: "down",
  down: "up",
  left: "right",
  right: "left",
};

const same = (a: Cell, b: Cell) => a.x === b.x && a.y === b.y;

/** A free cell for the food. */
function place(w: number, h: number, body: Cell[], rand: () => number): Cell {
  const free: Cell[] = [];
  for (let y = 0; y < h; y++)
    for (let x = 0; x < w; x++)
      if (!body.some((c) => c.x === x && c.y === y)) free.push({ x, y });
  return free[Math.floor(rand() * free.length)] ?? { x: 0, y: 0 };
}

export function newSnake(
  w: number,
  h: number,
  rand: () => number = Math.random,
): Snake {
  const y = Math.floor(h / 2);
  const x = Math.max(2, Math.floor(w / 4));
  const body = [
    { x, y },
    { x: x - 1, y },
    { x: x - 2, y },
  ];
  return {
    w,
    h,
    body,
    dir: "right",
    next: "right",
    food: place(w, h, body, rand),
    score: 0,
    dead: false,
    paused: false,
  };
}

/** A turn: ignored when it points straight back. Also resumes a pause. */
export function turn(s: Snake, dir: Dir): Snake {
  if (s.paused) return { ...s, paused: false };
  return dir === OPPOSITE[s.dir] ? s : { ...s, next: dir };
}

export function step(s: Snake, rand: () => number = Math.random): Snake {
  if (s.dead || s.paused) return s;
  const dir = s.next;
  const head = {
    x: s.body[0].x + MOVE[dir].x,
    y: s.body[0].y + MOVE[dir].y,
  };
  const eats = same(head, s.food);
  const body = [head, ...(eats ? s.body : s.body.slice(0, -1))];
  const wall = head.x < 0 || head.y < 0 || head.x >= s.w || head.y >= s.h;
  const bites = body.slice(1).some((c) => same(c, head));
  if (wall || bites) return { ...s, dir, dead: true };
  return {
    ...s,
    dir,
    body,
    score: s.score + (eats ? 1 : 0),
    food: eats ? place(s.w, s.h, body, rand) : s.food,
  };
}
