import { renderHook } from "@testing-library/react";
import { type ReactNode } from "react";
import { afterEach, expect, test } from "vitest";

import { resetBoard, useBoard } from "../store/store";
import { resetUi } from "../store/ui";
import { Needle } from "./find";
import { useNewDivider } from "./follow";

afterEach(() => {
  resetBoard();
  resetUi();
});

/** The hook in a leaf whose filter is `filter`, with `count` entries shown and `top` the
 * first row on screen (0 when a step does not say). */
function divider(top?: number) {
  return renderHook(
    ({
      count,
      following,
      top,
    }: {
      count: number;
      following: boolean;
      filter: string;
      top?: number;
    }) => useNewDivider(count, following, top ?? 0),
    {
      initialProps: {
        count: 10,
        following: true,
        filter: "",
        ...(top != null ? { top } : {}),
      } as { count: number; following: boolean; filter: string; top?: number },
      wrapper: ({ children }: { children: ReactNode }) => (
        <Needle.Provider value={filterNow}>{children}</Needle.Provider>
      ),
    },
  );
}
let filterNow = "";

test("paused, a new entry gets the divider above it", () => {
  const h = divider();
  h.rerender({ count: 10, following: false, filter: "" });
  h.rerender({ count: 11, following: false, filter: "" });
  expect(h.result.current).toBe(10);
});

test("no divider during a replay (additions 4, BRD-11)", () => {
  useBoard.setState({ replaying: { session: "s1", speed: 1 } });
  const h = divider();
  h.rerender({ count: 10, following: false, filter: "" });
  h.rerender({ count: 11, following: false, filter: "" });
  expect(h.result.current).toBeNull();
});

test("clearing a filter is not new entries (BRD-11)", () => {
  filterNow = "make";
  const h = divider();
  h.rerender({ count: 3, following: false, filter: "make" }); // filtered, paused
  filterNow = "";
  h.rerender({ count: 10, following: false, filter: "" }); // Escape: the whole list
  expect(h.result.current).toBeNull();
  h.rerender({ count: 11, following: false, filter: "" }); // then one really new
  expect(h.result.current).toBe(10);
  filterNow = "";
});

test("with the first row on screen known, the divider stays until it scrolls off the top (BRD-11)", () => {
  const h = divider(0);
  h.rerender({ count: 10, following: false, filter: "", top: 0 });
  h.rerender({ count: 12, following: false, filter: "", top: 0 });
  expect(h.result.current).toBe(10);
  // following again, the divider still on screen: it stays
  h.rerender({ count: 12, following: true, filter: "", top: 3 });
  expect(h.result.current).toBe(10);
  // scrolled past it: gone
  h.rerender({ count: 12, following: true, filter: "", top: 11 });
  expect(h.result.current).toBeNull();
});

test("a lingering divider gives way to the next pause's new entries (BRD-11)", () => {
  const h = divider(0);
  h.rerender({ count: 10, following: false, filter: "", top: 0 });
  h.rerender({ count: 12, following: false, filter: "", top: 0 });
  h.rerender({ count: 12, following: true, filter: "", top: 0 }); // lingers at 10
  expect(h.result.current).toBe(10);
  h.rerender({ count: 12, following: false, filter: "", top: 0 }); // paused again
  h.rerender({ count: 15, following: false, filter: "", top: 0 });
  expect(h.result.current).toBe(12);
});
