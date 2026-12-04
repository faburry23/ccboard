// The instruments draw again when their size or the theme shown changes, not only their
// values (review BRD-18). The test DOM has no canvas and no ResizeObserver: both are
// stood in for, so the draws can be counted.
import { act, cleanup, render } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import { Gauge } from "./instruments";

let draws = 0;
const ctx = {
  setTransform() {},
  clearRect() {
    draws += 1;
  },
  fillRect() {},
  set fillStyle(_: string) {},
};
let resized: (() => void) | null = null;
class FakeRO {
  constructor(private cb: () => void) {}
  observe() {
    resized = () => this.cb();
  }
  disconnect() {}
}

beforeEach(() => {
  draws = 0;
  vi.stubGlobal("ResizeObserver", FakeRO);
  vi.spyOn(HTMLCanvasElement.prototype, "getContext").mockReturnValue(
    ctx as unknown as CanvasRenderingContext2D,
  );
  document.documentElement.dataset.theme = "dark";
});

afterEach(() => {
  cleanup();
  vi.unstubAllGlobals();
  vi.restoreAllMocks();
  delete document.documentElement.dataset.theme;
});

test("a gauge draws again when the theme shown or its size changes (BRD-18)", async () => {
  render(<Gauge share={0.3} />);
  const first = draws;
  expect(first).toBeGreaterThan(0);
  // the OS switched to light under "system": the page's theme changes, not the choice
  await act(async () => {
    document.documentElement.dataset.theme = "light";
  });
  expect(draws).toBe(first + 1);
  // the pane got wider
  Object.defineProperty(HTMLElement.prototype, "clientWidth", {
    configurable: true,
    get: () => 300,
  });
  await act(async () => resized!());
  expect(draws).toBe(first + 2);
  delete (HTMLElement.prototype as unknown as Record<string, unknown>)
    .clientWidth;
});
