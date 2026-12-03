// A turn's events on demand (additions 3): one `history` request and its answer.
import type { BoardEvent } from "../store/types";
import type { Transport } from "./transport";

/** Ask the server for one turn's events; gives nothing after `wait` ms without an answer. */
export function requestHistory(
  transport: Transport,
  turn: number,
  wait = 10_000,
): Promise<BoardEvent[]> {
  return new Promise<BoardEvent[]>((resolve) => {
    // the answer for this turn (another request may be answered first), gathered
    // from its chunks until one says no more follow (a turn larger than one chunk
    // lost its later chunks before, review 2026-12-02); a server that never answers
    // gives nothing after 10 s instead of a promise that hangs
    const gathered: BoardEvent[] = [];
    const done = (events: BoardEvent[]) => {
      clearTimeout(timer);
      off();
      resolve(events);
    };
    const off = transport.onFrame((f) => {
      if (f.type !== "events" || !f.history) return;
      // the answer names its turn (review PRO-9); a server from before that is matched by
      // its events' turn, and an empty answer from it by luck
      if (f.turn !== undefined && f.turn !== turn) return; // another turn's answer
      const mine = f.events.filter((e) => e.turn === turn);
      if (f.turn === undefined && f.events.length > 0 && mine.length === 0)
        return;
      gathered.push(...mine);
      if (!f.more) done(gathered);
    });
    const timer = setTimeout(() => done([]), wait);
    transport.send({ type: "history", sub: "main", turn });
  });
}
