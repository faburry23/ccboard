// A hidden leaf (zoomed away, display: none) is 0 high: the virtualizer yields no rows and
// useSize measures 0 × 0. Neither may undo the pane: the list keeps the rows it last had
// instead of drawing every one, and the leaf keeps its size instead of falling to its
// tile. (Un-zooming a long session waited seconds for the layout of thousands of hidden
// rows, the owner, 2026-12-01.) The virtualizer is stood in for: what it yields is the
// test's to say.
import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

const virtual = {
  rows: [] as { index: number; start: number; end: number; key: string }[],
  total: 0,
  offset: 0,
};
vi.mock("@tanstack/react-virtual", () => ({
  useVirtualizer: () => ({
    getVirtualItems: () => virtual.rows,
    getTotalSize: () => virtual.total,
    scrollOffset: virtual.offset,
    measureElement: () => {},
    scrollToIndex: () => {},
  }),
}));

type Cb = (entries: ResizeObserverEntry[]) => void;
const watched: { cb: Cb; el: Element }[] = [];
class FakeRO {
  constructor(private cb: Cb) {}
  observe(el: Element) {
    watched.push({ cb: this.cb, el });
  }
  unobserve() {}
  disconnect() {}
}
const sizes = new Map<Element, { w: number; h: number }>();
const sizeOf = (el: Element) => sizes.get(el) ?? { w: 0, h: 0 };
/** The element is now w × h, and its observers hear it. */
const resize = (el: Element, w: number, h: number) =>
  act(() => {
    sizes.set(el, { w, h });
    for (const { cb, el: e } of watched) if (e === el) cb([]);
  });

beforeEach(() => {
  vi.stubGlobal("ResizeObserver", FakeRO); // a browser, not the bare test DOM
  for (const k of ["clientWidth", "clientHeight"] as const)
    Object.defineProperty(HTMLElement.prototype, k, {
      configurable: true,
      get(this: HTMLElement) {
        return k === "clientWidth" ? sizeOf(this).w : sizeOf(this).h;
      },
    });
});

afterEach(() => {
  cleanup();
  watched.length = 0;
  sizes.clear();
  vi.unstubAllGlobals();
  delete (HTMLElement.prototype as unknown as Record<string, unknown>)
    .clientWidth;
  delete (HTMLElement.prototype as unknown as Record<string, unknown>)
    .clientHeight;
});

test("a hidden list keeps its last rows instead of drawing every one", async () => {
  const { VirtualList } = await import("./VirtualList");
  const items = Array.from({ length: 2000 }, (_, i) => `row ${i}`);
  const tops: number[] = [];
  const list = () => (
    <VirtualList
      items={items}
      keyOf={(x) => x}
      render={(x) => <span>{x}</span>}
      following={false}
      dividerAt={null}
      onScrollUp={() => {}}
      onBottom={() => {}}
      onTop={(i) => void tops.push(i)}
    />
  );
  // not measured yet: nothing drawn (in the bare test DOM every row would be)
  virtual.rows = [];
  const { container, rerender } = render(list());
  const drawn = () => container.querySelectorAll("[data-index]").length;
  expect(drawn()).toBe(0);
  // measured: a screen of rows
  virtual.rows = Array.from({ length: 15 }, (_, i) => ({
    index: 100 + i,
    start: 4800 + i * 48,
    end: 4848 + i * 48,
    key: String(100 + i),
  }));
  virtual.total = 96_000;
  rerender(list());
  expect(drawn()).toBe(15);
  expect(tops).toEqual([100]); // the first row on screen, for a turn head
  // scrolled so that the first three rows are overscan above the screen
  virtual.offset = 4800 + 3 * 48 + 10;
  rerender(list());
  expect(tops).toEqual([100, 103]);
  virtual.offset = 0;
  // zoomed away: the virtualizer sees 0 px and yields nothing; the rows stay
  virtual.rows = [];
  virtual.total = 0;
  rerender(list());
  expect(drawn()).toBe(15);
  expect(container.querySelector("[data-index='100']")).toBeTruthy();
  // the session switched to a shorter one while hidden: no row past the end
  rerender(
    <VirtualList
      items={items.slice(0, 105)}
      keyOf={(x) => x}
      render={(x) => <span>{x}</span>}
      following={false}
      dividerAt={null}
      onScrollUp={() => {}}
      onBottom={() => {}}
    />,
  );
  expect(drawn()).toBe(5);
  // and to one with nothing yet: no rows, and no spacer the height of the old list
  rerender(
    <VirtualList
      items={[]}
      keyOf={(x) => x}
      render={(x) => <span>{x}</span>}
      following={false}
      dividerAt={null}
      onScrollUp={() => {}}
      onBottom={() => {}}
    />,
  );
  expect(drawn()).toBe(0);
  const spacer = container.querySelector(".vlist > div") as HTMLElement | null;
  expect(spacer?.style.height).toBe("0px");
});

test("a hidden leaf keeps its last size, so a state pane does not fall to its tile", async () => {
  const { useSize } = await import("../layout/Board");
  function Sized() {
    const [ref, size] = useSize<HTMLDivElement>();
    return (
      <div ref={ref}>
        {size.w}×{size.h}
      </div>
    );
  }
  const { container } = render(<Sized />);
  const el = container.firstElementChild as HTMLElement;
  resize(el, 600, 400);
  expect(el.textContent).toBe("600×400");
  resize(el, 0, 0); // display: none
  expect(el.textContent).toBe("600×400");
  resize(el, 500, 300);
  expect(el.textContent).toBe("500×300");
});
