// A selection made in another pane brings this pane's entry for it into view (PLAN 3.2):
// the entry `exact` says matches the selection (its call or file) when there is one,
// else the first of that turn. The turn the pane selected itself does not move it.
import { useCallback, useRef } from "react";

import type { Selection } from "../store/store";

export function useReveal<T extends { turn: number }>(
  items: T[],
  selection: Selection | null,
  exact?: (item: T, sel: Selection) => boolean,
): { reveal: number | null; mine(turn: number): void } {
  const own = useRef<number | null>(null);
  const mine = useCallback((turn: number) => {
    own.current = turn;
  }, []);
  if (!selection || selection.turn === own.current)
    return { reveal: null, mine };
  const sel = selection;
  const hit = exact ? findLast(items, (i) => exact(i, sel)) : -1;
  const index = hit >= 0 ? hit : items.findIndex((i) => i.turn === sel.turn);
  return { reveal: index >= 0 ? index : null, mine };
}

function findLast<T>(items: T[], ok: (item: T) => boolean): number {
  for (let i = items.length - 1; i >= 0; i--) if (ok(items[i])) return i;
  return -1;
}

/** Whether an entry is the one selected: by file when the pane knows files (every change of
 * that file), else by call, else by turn. */
export function isSelected(
  sel: Selection | null,
  turn: number,
  call?: string | null,
  files?: string[],
): boolean {
  if (!sel) return false;
  if (sel.file && files) return files.includes(sel.file);
  if (sel.call) return sel.call === call;
  return sel.turn === turn;
}
