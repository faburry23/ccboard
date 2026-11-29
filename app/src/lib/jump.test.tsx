import { act, renderHook } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import type { Selection } from "../store/store";
import { FLASH_MS, landing, useJump } from "./jump";

// turn 2: a prompt (10), a note (11), a call (12), an answer (15)
const items = [
  { turn: 1, seq: 3, kind: "call" },
  { turn: 2, seq: 10, kind: "prompt" },
  { turn: 2, seq: 11, kind: "note" },
  { turn: 2, seq: 12, kind: "call" },
  { turn: 2, seq: 15, kind: "answer" },
  { turn: 3, seq: 20, kind: "call" },
];
const sel = (s: Partial<Selection>): Selection => ({
  turn: 2,
  origin: "leaf:x",
  ...s,
});

test("the last entry at or before the clicked line, else the start of the turn", () => {
  expect(landing(items, sel({ seq: 14, src: "messages" }))).toBe(3);
  expect(landing(items, sel({ seq: 15, src: "messages" }))).toBe(4);
  expect(landing(items, sel({}))).toBe(1);
  expect(landing(items, sel({ seq: 15, src: "turns" }))).toBe(1);
  expect(landing(items, sel({ turn: 9 }))).toBeNull();
  // from messages, commands accepts calls only: the call before the answer
  const calls = (i: { kind: string }, src: string | null) =>
    src !== "messages" || i.kind === "call";
  expect(landing(items, sel({ seq: 15, src: "messages" }), calls)).toBe(3);
});

test("useJump: another pane's selection scrolls and flashes for 1.5 s; its own does not", () => {
  vi.useFakeTimers();
  try {
    const { result, rerender } = renderHook(
      ({ s }: { s: Selection | null }) => useJump(items, s),
      { initialProps: { s: null as Selection | null } },
    );
    rerender({ s: sel({ seq: 12, src: "commands" }) });
    expect(result.current.reveal).toBe(3);
    expect(result.current.flash).toBe(3);
    act(() => void vi.advanceTimersByTime(FLASH_MS + 1));
    expect(result.current.flash).toBeNull();
    const own = { turn: 3, seq: 20 };
    result.current.mine(own);
    rerender({ s: sel(own) });
    expect(result.current.reveal).toBeNull();
  } finally {
    vi.useRealTimers();
  }
});
