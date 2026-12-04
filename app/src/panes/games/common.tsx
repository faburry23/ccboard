// What the games share (PLAN 3.5, step 5.1): the tile card, the high score kept in the
// settings, the pause when Claude stops working, a fixed-step loop that runs only while
// the pane is visible and focused or zoomed, and a frame that keeps keys in the game.
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type KeyboardEvent,
  type ReactNode,
} from "react";

import { useActiveLoop } from "../../lib/activeLoop";
import { useBoardApi } from "../../shell/context";
import { useBoard } from "../../store/store";
import type { LiveState } from "../../store/types";
import type { PaneProps } from "../types";

/** What a paused game shows in large type, by Claude's state (the reference's words). */
export function stateMessage(state: LiveState | undefined): string {
  switch (state) {
    case "your_turn":
      return "✓ YOUR TURN";
    case "needs_approval":
      return "⚠ NEEDS YOUR APPROVAL";
    case "needs_input":
      return "⚠ NEEDS YOUR INPUT";
    case "working":
      return "paused";
    default:
      return "claude is not running";
  }
}

/** Calls `stop` once each time Claude goes from working to anything else. */
export function useClaudeStops(stop: () => void): LiveState | undefined {
  const state = useBoard((s) => s.status?.state);
  const was = useRef(state);
  const stopRef = useRef(stop);
  stopRef.current = stop;
  useEffect(() => {
    if (was.current === "working" && state !== "working") stopRef.current();
    was.current = state;
  }, [state]);
  return state;
}

/** The high score under `key` in the settings, and a way to beat it. Without a database
 * (recording off) it lasts until the board reloads. */
export function useBest(key: string): [number, (score: number) => void] {
  const api = useBoardApi();
  const saved = useBoard((s) => Number(s.settings[key] ?? 0) || 0);
  const [best, setBest] = useState(saved);
  // the best so far beside the state, so `record` sends from outside an updater, which
  // must stay pure (StrictMode runs updaters twice; review PAN-22)
  const bestRef = useRef(saved);
  useEffect(() => {
    bestRef.current = Math.max(bestRef.current, saved);
    setBest(bestRef.current);
  }, [saved]);
  const record = useCallback(
    (score: number) => {
      if (score <= bestRef.current) return;
      bestRef.current = score;
      setBest(score);
      api.send({ type: "settings_put", values: { [key]: score } });
    },
    [api, key],
  );
  return [best, record];
}

/** Runs `tick` every `ms` of play time while the pane's loop may run (PLAN 9.2). */
export function useFixedStep(
  props: PaneProps,
  ms: number,
  tick: () => void,
): void {
  const last = useRef<number | null>(null);
  const left = useRef(0);
  const step = useCallback(
    (t: number) => {
      // a long gap (the loop was stopped) is not played back
      const dt = last.current == null ? 0 : Math.min(250, t - last.current);
      last.current = t;
      left.current += dt;
      while (left.current >= ms) {
        left.current -= ms;
        tick();
      }
    },
    [ms, tick],
  );
  useActiveLoop(props, step);
}

/** The tile: the game's name, the high score, and an invitation while Claude works. */
export function GameTile({ name, best }: { name: string; best: number }) {
  const working = useBoard((s) => s.status?.state === "working");
  return (
    <div className="game-tile">
      <div>
        <strong>{name}</strong> · best {best}
      </div>
      <div className="dim">
        {working
          ? "Claude is working, play while you wait"
          : "focus or zoom (z) to play"}
      </div>
    </div>
  );
}

/** Keys that still belong to the board while a game has the focus: Escape, Tab, and
 * anything with Ctrl, Alt or Cmd (focus moves, the pane menu). */
const boardKeeps = (e: KeyboardEvent) =>
  e.key === "Escape" || e.key === "Tab" || e.ctrlKey || e.altKey || e.metaKey;

/** The game's frame: takes the focus with the pane, and keeps every other key in the
 * game (PLAN 3.5: keys reach the game only while it has focus, and never leave it). */
export function GameFrame({
  focused,
  onKey,
  onPointer,
  children,
  label,
}: {
  focused: boolean;
  onKey(key: string): void;
  onPointer?(e: React.PointerEvent<HTMLDivElement>): void;
  children: ReactNode;
  label: string;
}) {
  const ref = useRef<HTMLDivElement>(null);
  useEffect(() => {
    if (focused) ref.current?.focus({ preventScroll: true });
  }, [focused]);
  return (
    <div
      ref={ref}
      className="game"
      tabIndex={0}
      role="application"
      aria-label={label}
      onKeyDown={(e) => {
        if (boardKeeps(e)) return;
        e.preventDefault();
        e.stopPropagation();
        onKey(e.key);
      }}
      onPointerDown={onPointer}
      onPointerUp={onPointer}
    >
      {children}
    </div>
  );
}

/** A canvas filling its parent at the screen's pixel density; `draw` gets the context
 * and the size in CSS px. Nothing is drawn where there is no 2D context (tests). */
export function useCanvas(
  draw: (ctx: CanvasRenderingContext2D, w: number, h: number) => void,
): React.RefObject<HTMLCanvasElement> {
  const ref = useRef<HTMLCanvasElement>(null);
  useEffect(() => {
    const c = ref.current;
    if (!c) return;
    const w = c.clientWidth;
    const h = c.clientHeight;
    const dpr = window.devicePixelRatio || 1;
    if (c.width !== Math.round(w * dpr)) c.width = Math.round(w * dpr);
    if (c.height !== Math.round(h * dpr)) c.height = Math.round(h * dpr);
    const ctx = typeof c.getContext === "function" ? c.getContext("2d") : null;
    if (!ctx) return;
    ctx.setTransform(dpr, 0, 0, dpr, 0, 0);
    ctx.clearRect(0, 0, w, h);
    draw(ctx, w, h);
  });
  return ref;
}

/** A theme colour from the page's CSS tokens. */
export function token(name: string, fallback: string): string {
  if (typeof getComputedStyle !== "function") return fallback;
  return (
    getComputedStyle(document.documentElement).getPropertyValue(name).trim() ||
    fallback
  );
}
