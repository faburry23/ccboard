import { act, renderHook } from "@testing-library/react";
import { expect, test, vi } from "vitest";

import type { Selection } from "../store/store";
import { FLASH_MS, landing, landingNear, useJump } from "./jump";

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
  // nothing of that turn: the last entry before it (the owner, 2026-12-01: the pane
  // stayed put on a turn with no changes); nothing before it either: null
  expect(landingNear(items, sel({ turn: 9 }))).toBe(5);
  expect(landingNear(items, sel({ turn: 1 }))).toBeNull();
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
    // a turn this pane has nothing of: it lands on the last entry before it and says so
    rerender({ s: sel({ turn: 9 }) });
    expect(result.current.reveal).toBe(5);
    expect(result.current.missing).toBe(true);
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

test("useJump: a later selection from elsewhere with the same content lands (BRD-10)", () => {
  const { result, rerender } = renderHook(
    ({ s }: { s: Selection | null }) => useJump(items, s),
    { initialProps: { s: null as Selection | null } },
  );
  // this pane clicks turn 3's bar: its own selection, nothing moves
  result.current.mine({ turn: 3 });
  const own = sel({ turn: 3 });
  rerender({ s: own });
  expect(result.current.reveal).toBeNull();
  rerender({ s: own }); // the same selection again: still its own
  expect(result.current.reveal).toBeNull();
  // then turn 3 picked in another pane (or by ] and [): this pane lands on it
  rerender({ s: sel({ turn: 3, origin: "leaf:y" }) });
  expect(result.current.reveal).toBe(5);
});

test("a list not in log order (errors, grouped by kind) lands by seq, not by place (PAN-23)", () => {
  // turn 5: a danger at seq 20 listed first, a failure at seq 10 after it
  const grouped = [
    { turn: 5, seq: 20, kind: "danger" },
    { turn: 5, seq: 10, kind: "failed" },
    { turn: 3, seq: 4, kind: "danger" },
    { turn: 3, seq: 2, kind: "failed" },
  ];
  // a line after both: the newest of them, the danger
  expect(landing(grouped, sel({ turn: 5, seq: 25, src: "commands" }))).toBe(0);
  // the start of the turn: its first by seq
  expect(landing(grouped, sel({ turn: 5 }))).toBe(1);
  // nothing of turn 6: the newest entry before it, by turn then seq
  expect(landingNear(grouped, sel({ turn: 6 }))).toBe(0);
});
