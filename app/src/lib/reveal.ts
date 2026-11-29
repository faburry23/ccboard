// A selection made in another pane brings this pane's first entry of that turn into
// view (PLAN 3.2). The turn the pane selected itself does not move it.
import { useCallback, useRef } from "react";

import type { Selection } from "../store/store";

export function useReveal<T extends { turn: number }>(
  items: T[],
  selection: Selection | null,
): { reveal: number | null; mine(turn: number): void } {
  const own = useRef<number | null>(null);
  const mine = useCallback((turn: number) => {
    own.current = turn;
  }, []);
  if (!selection || selection.turn === own.current)
    return { reveal: null, mine };
  const index = items.findIndex((i) => i.turn === selection.turn);
  return { reveal: index >= 0 ? index : null, mine };
}
