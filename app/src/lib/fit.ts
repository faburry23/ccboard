// Panes that fit their size (PLAN 9.8): a state pane lists its blocks in priority order
// and shows those that fit, from the top; a bigger pane shows more, never a squeezed one.
// When one is left out the title row's counters end with "…".
import { createContext, useContext, useEffect } from "react";

/** The title row above every pane's body, in CSS px: `PaneProps.size` includes it. */
export const TITLE_ROW = 24;

export interface Block {
  key: string;
  /** Its height in px, or its height at a width. */
  h: number | ((w: number) => number);
  /** A block that can show less (a list that scrolls) needs only this much. */
  min?: number;
}

/** The blocks (in priority order) that fit in the pane from the top, with the height
 * each gets: each while what is left holds what it needs (its `min`, else its height),
 * the first always, none after the first that does not; then what is left goes to the
 * blocks shown, in order, up to their height. A list with a `min` thus shows a few rows
 * and scrolls, and the blocks after it still fit (review PAN-11: a long list took the
 * whole pane, or was left out with everything after it). */
export function fitHeights(
  size: { w: number; h: number },
  blocks: Block[],
): Map<string, number> {
  let left = size.h - TITLE_ROW;
  const chosen: { key: string; h: number; got: number }[] = [];
  for (const [i, b] of blocks.entries()) {
    const h = typeof b.h === "function" ? b.h(size.w) : b.h;
    const need = Math.min(h, b.min ?? h);
    if (i > 0 && need > left) break;
    chosen.push({ key: b.key, h, got: need });
    left -= need;
  }
  for (const c of chosen) {
    if (left <= 0) break;
    const more = Math.min(c.h - c.got, left);
    c.got += more;
    left -= more;
  }
  return new Map(chosen.map((c) => [c.key, c.got]));
}

/** The keys of the blocks that fit (`fitHeights`), in priority order. */
export const fit = (
  size: { w: number; h: number },
  blocks: Block[],
): string[] => [...fitHeights(size, blocks).keys()];

/** The pane frame's "…" (9.8c): a pane says whether it left something out. */
export const More = createContext<(more: boolean) => void>(() => {});

/** Put inside a pane's view: the frame's "…" while `when` holds, gone when it does not
 * or the view goes away. A component, so a view can place it after its early returns. */
export function ShowsMore({ when }: { when: boolean }): null {
  const set = useContext(More);
  useEffect(() => set(when), [set, when]);
  useEffect(() => () => set(false), [set]);
  return null;
}

/** Only the blocks that have something to show, in order (an empty one is not "left
 * out": a bigger pane would show nothing more for it). */
export const present = (
  blocks: (Block | null | false | undefined)[],
): Block[] => blocks.filter((b): b is Block => !!b);
