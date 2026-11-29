// A leaf's edge (PLAN 3.2): accent when the pane's data arrived in the last 5 s, red
// when the pane says it holds danger or something that needs the user; and the unread
// dot: data arrived since the pane was last focused. Idle looks idle: the only timer
// is the one that ends the 5 s.
import { useEffect, useState } from "react";

import type { PaneModule } from "../panes/types";
import { useBoard } from "../store/store";

export const RECENT_MS = 5000;

export type Edge = "quiet" | "recent" | "alert";

/** When the pane's slices last changed (0 when never). */
function useLastChange(module: PaneModule | undefined): number {
  return useBoard((s) =>
    Math.max(
      0,
      ...(module?.manifest.slices ?? []).map((n) => s.changed[n] ?? 0),
    ),
  );
}

export function useEdge(
  module: PaneModule | undefined,
  focused: boolean,
  now: () => number = Date.now,
): { edge: Edge; unread: boolean } {
  const last = useLastChange(module);
  const alert = useBoard((s) => module?.alert?.(s) ?? false);
  const [recent, setRecent] = useState(false);
  useEffect(() => {
    const left = last + RECENT_MS - now();
    if (left <= 0) {
      setRecent(false);
      return;
    }
    setRecent(true);
    const t = setTimeout(() => setRecent(false), left);
    return () => clearTimeout(t);
  }, [last, now]);
  const [seen, setSeen] = useState(() => now());
  useEffect(() => {
    if (focused) setSeen(now());
  }, [focused, last, now]);
  const edge: Edge = alert ? "alert" : recent ? "recent" : "quiet";
  return { edge, unread: !focused && last > seen };
}
