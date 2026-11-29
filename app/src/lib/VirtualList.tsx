// A long list that renders only the rows on screen (@tanstack/react-virtual) and keeps
// the scroll at the bottom while following. Scrolling up pauses; reaching the bottom
// follows again. Rows before `dividerAt` and after are split by "── new ──".
import { useVirtualizer } from "@tanstack/react-virtual";
import { useEffect, useRef, type ReactNode } from "react";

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
  /** This row flashes (the target of that selection). */
  flash?: number | null;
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
  flash = null,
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
      v.scrollToIndex(reveal, { align: "start" });
  }, [reveal, v]);
  const onScroll = () => {
    const el = parent.current;
    if (!el) return;
    const atBottom = el.scrollTop + el.clientHeight >= el.scrollHeight - 4;
    if (el.scrollTop < last.current && !atBottom) onScrollUp();
    else if (atBottom) onBottom();
    last.current = el.scrollTop;
  };
  const rows = v.getVirtualItems();
  // without a measured height (tests, a hidden leaf) every row is drawn
  const all = rows.length === 0 && items.length > 0;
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
        <div style={{ height: v.getTotalSize(), position: "relative" }}>
          <div style={{ transform: `translateY(${rows[0]?.start ?? 0}px)` }}>
            {rows.map((r) => row(items[r.index], r.index))}
          </div>
        </div>
      )}
    </div>
  );
}
