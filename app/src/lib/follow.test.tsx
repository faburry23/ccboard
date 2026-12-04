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

/** The hook in a leaf whose filter is `filter`, with `count` entries shown. */
function divider() {
  return renderHook(
    ({
      count,
      following,
    }: {
      count: number;
      following: boolean;
      filter: string;
    }) => useNewDivider(count, following),
    {
      initialProps: { count: 10, following: true, filter: "" },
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
