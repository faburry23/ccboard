// The capped slices (calls, diffs) keep the newest 5,000 entries; `dropped` counts the
// older ones they let go (additions.md 9.2). A pane over such a slice says so on a line
// at the top, and a jump to a turn older than its oldest entry says so in a notice and
// leaves the pane where it is.
import { useEffect } from "react";

import type { Selection } from "../store/store";
import type { SliceName } from "../store/types";
import { notify } from "./notice";
import { useRest } from "./slice";

/** How many entries the slice dropped since the session started. */
export function useDropped(name: SliceName): number {
  return Number(useRest(name).dropped ?? 0);
}

/** The selected turn is older than every entry the slice still keeps. */
export function olderThanKept(
  items: { turn: number }[],
  dropped: number,
  sel: Selection | null,
): boolean {
  return (
    dropped > 0 && sel != null && items.length > 0 && sel.turn < items[0].turn
  );
}

export const tooOld = (turn: number) =>
  `turn ${turn} is older than this pane keeps (the export has everything)`;

/** The notice for a jump to a turn older than the slice keeps (panes with no notice of
 * their own for a missing turn). */
export function useTooOld(
  items: { turn: number }[],
  dropped: number,
  sel: Selection | null,
  visible: boolean,
): void {
  useEffect(() => {
    if (visible && sel && olderThanKept(items, dropped, sel))
      notify(tooOld(sel.turn));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sel]);
}

/** "N older entries not shown (the export has everything)", when some were dropped. */
export function OlderNote({ dropped }: { dropped: number }) {
  return dropped > 0 ? (
    <div className="dim older-note">
      {dropped.toLocaleString("en")} older {dropped === 1 ? "entry" : "entries"}{" "}
      not shown (the export has everything)
    </div>
  ) : null;
}
