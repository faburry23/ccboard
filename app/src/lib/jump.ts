// Where a selection made in another pane lands in this one (additions.md 1.3, the
// reference's EventPane.goto): the last entry of that turn at or before the clicked
// line that the pane accepts; with no line, or from the turns pane, the start of the
// turn. The target is scrolled into view and flashed for 1.5 s. The pane's own
// selections do not move it.
import { useEffect, useRef, useState } from "react";

import type { Selection } from "../store/store";

export const FLASH_MS = 1500;

export interface Jumpable {
  turn: number;
  /** The entry's log line; panes with one entry per turn have none. */
  seq?: number;
}

/** The index the selection lands on, or null when this pane has nothing of that turn. */
export function landing<T extends Jumpable>(
  items: T[],
  sel: Selection,
  accepts: (item: T, src: string | null) => boolean = () => true,
  exact?: (item: T, sel: Selection) => boolean,
): number | null {
  if (exact) {
    for (let i = items.length - 1; i >= 0; i--)
      if (exact(items[i], sel)) return i;
  }
  // by log line, not by place: a list grouped by kind (errors) is not in log order
  // (review PAN-23); in a list that is, the same entries as before
  const seqOf = (i: number) => items[i].seq ?? 0;
  let first: number | null = null;
  let best: number | null = null;
  for (let i = 0; i < items.length; i++) {
    const it = items[i];
    if (it.turn !== sel.turn) continue;
    if (first == null || seqOf(i) < seqOf(first)) first = i;
    if (sel.seq == null || sel.src === "turns") continue;
    if (
      (it.seq ?? 0) <= sel.seq &&
      accepts(it, sel.src ?? null) &&
      (best == null || seqOf(i) >= seqOf(best))
    )
      best = i;
  }
  return best ?? first;
}

export interface Jump {
  /** Scroll here (the VirtualList's `reveal`). */
  reveal: number | null;
  /** The entry flashing now, by index. */
  flash: number | null;
  /** Another pane selected a turn this pane has nothing of. */
  missing: boolean;
  /** Call before this pane makes a selection, so it does not jump to itself. */
  mine(sel: Omit<Selection, "origin">): void;
}

export function useJump<T extends Jumpable>(
  items: T[],
  selection: Selection | null,
  accepts?: (item: T, src: string | null) => boolean,
  exact?: (item: T, sel: Selection) => boolean,
): Jump {
  // what this pane is about to select (`mine`), and the selection that turned out to be
  // it: a later selection with the same content, made elsewhere, is not this pane's own
  // (review BRD-10: commands did not move to turn 5 picked in turns after its own click)
  const own = useRef<string | null>(null);
  const ownSel = useRef<Selection | null>(null);
  const keyOf = (s: Omit<Selection, "origin"> | null) =>
    s ? `${s.turn}:${s.seq ?? ""}:${s.call ?? ""}:${s.file ?? ""}` : null;
  if (
    selection != null &&
    own.current != null &&
    keyOf(selection) === own.current
  ) {
    ownSel.current = selection;
    own.current = null;
  }
  const fromHere = selection != null && selection === ownSel.current;
  const strict =
    selection && !fromHere ? landing(items, selection, accepts, exact) : null;
  const index =
    strict ?? (selection && !fromHere ? landingNear(items, selection) : null);
  // a new selection flashes for FLASH_MS; the target follows the entries if they change
  const [flashing, setFlashing] = useState(false);
  useEffect(() => {
    if (!selection) return;
    setFlashing(true);
    const t = setTimeout(() => setFlashing(false), FLASH_MS);
    return () => clearTimeout(t);
  }, [selection]);
  return {
    reveal: index,
    flash: flashing ? index : null,
    missing: selection != null && !fromHere && strict == null,
    mine: (sel) => {
      own.current = keyOf(sel);
    },
  };
}

/** The entry a pane's keys act on (`g`, Enter, `y`): the one it landed on for a selection
 * made elsewhere, else the one clicked here, else the newest. (Found 2026-12-01: `g` after
 * a click in the turns pane selected the newest entry, not the landed one.) */
export function currentOf<T>(
  items: T[],
  landed: number | null,
  cursor: T | undefined,
): T | undefined {
  return (
    (landed != null ? items[landed] : undefined) ??
    cursor ??
    items[items.length - 1]
  );
}

/** With nothing of the selected turn, the last entry before it (the previous turn with
 * something), so the pane still moves to where that turn would be; null when none. */
export function landingNear<T extends Jumpable>(
  items: T[],
  sel: Selection,
): number | null {
  // the newest by turn and log line, wherever the list puts it (review PAN-23)
  let best: number | null = null;
  items.forEach((it, i) => {
    if (it.turn >= sel.turn) return;
    const b = best == null ? null : items[best];
    if (
      b == null ||
      it.turn > b.turn ||
      (it.turn === b.turn && (it.seq ?? 0) >= (b.seq ?? 0))
    )
      best = i;
  });
  return best;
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
