// An active pane's loop (a game, an animated chart) runs only while the pane is
// visible and focused, or zoomed in its full view (PLAN 9.2); it stops otherwise.
import { useEffect } from "react";

import type { PaneProps } from "../panes/types";

export function loopShouldRun(
  p: Pick<PaneProps, "visible" | "focused" | "mode" | "zoomed">,
): boolean {
  return p.visible && (p.focused || (p.mode === "full" && p.zoomed));
}

/** Call `step` on every animation frame while the loop should run. */
export function useActiveLoop(
  p: Pick<PaneProps, "visible" | "focused" | "mode" | "zoomed">,
  step: (t: number) => void,
): void {
  const run = loopShouldRun(p);
  useEffect(() => {
    if (!run) return;
    let id = requestAnimationFrame(function frame(t) {
      step(t);
      id = requestAnimationFrame(frame);
    });
    return () => cancelAnimationFrame(id);
  }, [run, step]);
}
