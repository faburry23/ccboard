import { describe, expect, test } from "vitest";

import type { BoardEvent, ServerFrame } from "../store/types";
import { FakeTransport } from "./fake";
import { requestHistory } from "./history";

const ev = (turn: number, seq: number): BoardEvent => ({
  kind: "UserPrompt",
  turn,
  seq,
  text: `t${turn}`,
});

const answer = (turn: number, events: BoardEvent[]): ServerFrame =>
  ({
    type: "events",
    sub: "main",
    events,
    replay: false,
    history: true,
    more: false,
    turn,
  }) as ServerFrame;

describe("history on demand", () => {
  test("an empty answer for one turn never resolves another turn's request", async () => {
    // review PRO-9 = BRD-7: the empty answer to turn 3 resolved turn 5's request with []
    const t = new FakeTransport();
    const three = requestHistory(t, 3, 1_000);
    const five = requestHistory(t, 5, 1_000);
    t.push(answer(3, []));
    t.push(answer(5, [ev(5, 40), ev(5, 41)]));
    expect(await three).toEqual([]);
    expect((await five).map((e) => e.seq)).toEqual([40, 41]);
  });
});
