import { renderHook } from "@testing-library/react";
import { expect, test } from "vitest";

import { useReveal } from "./reveal";

test("another pane's selection reveals the turn's first entry; our own does not", () => {
  const items = [{ turn: 1 }, { turn: 2 }, { turn: 2 }, { turn: 3 }];
  const { result, rerender } = renderHook(
    ({ turn }: { turn: number | null }) =>
      useReveal(items, turn == null ? null : { turn, origin: "leaf:s" }),
    { initialProps: { turn: null as number | null } },
  );
  expect(result.current.reveal).toBeNull();
  rerender({ turn: 2 });
  expect(result.current.reveal).toBe(1);
  result.current.mine(3);
  rerender({ turn: 3 });
  expect(result.current.reveal).toBeNull();
  rerender({ turn: 9 });
  expect(result.current.reveal).toBeNull(); // nothing of that turn here
});
