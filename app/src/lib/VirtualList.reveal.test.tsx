// A selection that lands on the row the list revealed before scrolls to it again: the
// user may have scrolled away, or following may have taken the list to the bottom
// (review BRD-4). The virtualizer is stood in for, so the scrolls asked can be counted.
import { cleanup, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

const scrolls: number[] = [];
// one instance for every render, as the real hook keeps
const virtualizer = {
  getVirtualItems: () => [],
  getTotalSize: () => 0,
  scrollOffset: 0,
  measureElement: () => {},
  scrollToIndex: (i: number) => void scrolls.push(i),
};
vi.mock("@tanstack/react-virtual", () => ({
  useVirtualizer: () => virtualizer,
}));

afterEach(() => {
  cleanup();
  scrolls.length = 0;
});

test("a new selection on the same row reveals it again; a render alone does not (BRD-4)", async () => {
  const { VirtualList } = await import("./VirtualList");
  const items = Array.from({ length: 50 }, (_, i) => `row ${i}`);
  const list = (key: unknown) => (
    <VirtualList
      items={items}
      keyOf={(it) => it}
      render={(it) => <div>{it}</div>}
      following={false}
      dividerAt={null}
      onScrollUp={() => {}}
      onBottom={() => {}}
      reveal={10}
      revealKey={key}
    />
  );
  const first = { turn: 5 };
  const r = render(list(first));
  expect(scrolls).toEqual([10]);
  r.rerender(list(first)); // the same selection: nothing to do
  expect(scrolls).toEqual([10]);
  r.rerender(list({ turn: 5 })); // a new click on turn 5
  expect(scrolls).toEqual([10, 10]);
});
