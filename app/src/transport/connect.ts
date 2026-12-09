// Wire a transport to the store: every frame goes through applyFrame.
import { applyFrame } from "../store/apply";
import { type BoardState, useBoard } from "../store/store";
import type { Transport } from "./transport";

/** A new connection subscribes to the live session again (the strip puts the window's
 * saved lock back once its session is listed, FLW-4), and the hub sends the running
 * sessions right after its welcome (none when none runs; review BRD-12). Reset here, as
 * the connection opens and before any of its frames: done in Shell's effect, it ran after
 * the hub's first list had arrived and wiped it, so the next list, with a new session in
 * it, became the baseline and nothing asked (owner's note 22). */
const FRESH: Partial<BoardState> = {
  replaying: null,
  pinned: null,
  ended: null,
  live: [],
  liveKnown: false,
  liveChange: null,
  asking: null,
  returnTo: null,
  settingsLoaded: false,
};

export function attach(t: Transport, now: () => number = Date.now): () => void {
  const offFrame = t.onFrame((frame) =>
    useBoard.setState((s) => applyFrame(s, frame, now())),
  );
  const offState = t.onState((connection) =>
    useBoard.setState(
      connection === "open" ? { connection, ...FRESH } : { connection },
    ),
  );
  return () => {
    offFrame();
    offState();
  };
}
