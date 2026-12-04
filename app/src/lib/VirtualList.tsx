// A long list that renders only the rows on screen (@tanstack/react-virtual) and keeps
// the scroll at the bottom while following. Scrolling up pauses; reaching the bottom
// follows again. Rows before `dividerAt` and after are split by "── new ──".
import { useVirtualizer } from "@tanstack/react-virtual";
import { useEffect, useRef, type ReactNode } from "react";

/** In a browser the list is virtual; the test DOM has no layout (and no ResizeObserver),
 * so there every row is drawn. */
const VIRTUAL = typeof ResizeObserver !== "undefined";

export interface VirtualListProps<T> {
  items: T[];
  render: (item: T, index: number) => ReactNode;
  keyOf: (item: T, index: number) => string;
  following: boolean;
  dividerAt: number | null;
  onScrollUp(): void;
  onBottom(): void;
  estimate?: number;
  /** Bring this row into view (a selection made in another pane). */
  reveal?: number | null;
  /** What asked for the reveal (the selection): a new one scrolls again even to the same
   * row, which the user may have scrolled away from (review BRD-4). */
  revealKey?: unknown;
  /** This row flashes (the target of that selection). */
  flash?: number | null;
  /** Told the index of the first row on screen whenever it changes (a sticky turn head). */
  onTop?: (index: number) => void;
  /** Where the revealed row goes: the top (a jump from another pane), or just into view
   * (stepping with the arrows). */
  revealAlign?: "start" | "auto";
}

export function VirtualList<T>({
  items,
  render,
  keyOf,
  following,
  dividerAt,
  onScrollUp,
  onBottom,
  estimate = 48,
  reveal = null,
  revealKey,
  flash = null,
  onTop,
  revealAlign = "start",
}: VirtualListProps<T>) {
  const parent = useRef<HTMLDivElement>(null);
  const last = useRef(0);
  const v = useVirtualizer({
    count: items.length,
    getScrollElement: () => parent.current,
    estimateSize: () => estimate,
    overscan: 8,
  });
  useEffect(() => {
    if (following && items.length > 0)
      v.scrollToIndex(items.length - 1, { align: "end" });
  }, [following, items.length, v]);
  useEffect(() => {
    if (reveal != null && reveal >= 0)
      v.scrollToIndex(reveal, { align: revealAlign });
  }, [reveal, revealKey, revealAlign, v]);
  const onScroll = () => {
    const el = parent.current;
    if (!el) return;
    const atBottom = el.scrollTop + el.clientHeight >= el.scrollHeight - 4;
    if (el.scrollTop < last.current && !atBottom) onScrollUp();
    else if (atBottom) onBottom();
    last.current = el.scrollTop;
  };
  // A hidden leaf (zoomed away, display: none) measures 0 high and the virtualizer
  // yields no rows: keep the rows it last gave, so nothing is drawn or laid out while
  // hidden, and nothing has to be torn down when the leaf comes back. (Drawing every
  // row there, as before, made un-zooming a long session wait seconds for the layout
  // of thousands of hidden rows.)
  const live = v.getVirtualItems();
  const kept = useRef<{ rows: typeof live; total: number }>({
    rows: live,
    total: 0,
  });
  if (live.length > 0 || !VIRTUAL)
    kept.current = { rows: live, total: v.getTotalSize() };
  // the items may have shrunk while hidden (a session switch): no row past the end
  const rows = kept.current.rows.filter((r) => r.index < items.length);
  // the first row actually on screen: `rows` starts with the overscan above it (the
  // owner, 2026-12-01: the turn head lagged a few entries behind)
  const offset = v.scrollOffset ?? 0;
  const top = (rows.find((r) => r.end > offset) ?? rows[0])?.index;
  useEffect(() => {
    if (top != null) onTop?.(top);
  }, [top, onTop]);
  // without layout at all (the test DOM) every row is drawn
  const all = !VIRTUAL && rows.length === 0 && items.length > 0;
  const row = (item: T, i: number) => (
    <div
      key={keyOf(item, i)}
      data-index={i}
      className={i === flash ? "flash" : undefined}
      ref={all ? undefined : v.measureElement}
    >
      {dividerAt === i ? <div className="new-divider">── new ──</div> : null}
      {render(item, i)}
    </div>
  );
  return (
    <div ref={parent} className="vlist" onScroll={onScroll} data-testid="vlist">
      {all ? (
        items.map(row)
      ) : (
        <div
          style={{
            // no spacer once the items are gone (a session switch while hidden)
            height: items.length ? kept.current.total : 0,
            position: "relative",
          }}
        >
          <div style={{ transform: `translateY(${rows[0]?.start ?? 0}px)` }}>
            {rows.map((r) => row(items[r.index], r.index))}
          </div>
        </div>
      )}
    </div>
  );
}
