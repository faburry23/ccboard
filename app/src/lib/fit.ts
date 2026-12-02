// Panes that fit their size (PLAN 9.8): a state pane lists its blocks in priority order
// and shows those that fit, from the top; a bigger pane shows more, never a squeezed one.

/** The title row above every pane's body, in CSS px: `PaneProps.size` includes it. */
export const TITLE_ROW = 24;

export interface Block {
  key: string;
  /** Its height in px, or its height at a width. */
  h: number | ((w: number) => number);
  /** A block that can show less (a list that scrolls) needs only this much. */
  min?: number;
}

/** The keys of the blocks (in priority order) that fit in the pane from the top: each
 * while what is left holds it, the first always, none after the first that does not. */
export function fit(size: { w: number; h: number }, blocks: Block[]): string[] {
  let left = size.h - TITLE_ROW;
  const out: string[] = [];
  for (const [i, b] of blocks.entries()) {
    const h = typeof b.h === "function" ? b.h(size.w) : b.h;
    const need = Math.min(h, b.min ?? h);
    if (i > 0 && need > left) break;
    out.push(b.key);
    left -= Math.min(h, Math.max(need, left));
  }
  return out;
}
