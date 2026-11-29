// The one way the board talks to the core: frames over a WebSocket (PLAN 4.1). Panes
// never use this; the shell sends what they ask for.
import type { Connection } from "../store/store";
import type { ClientFrame, ServerFrame } from "../store/types";

export interface Transport {
  /** Start (and keep) the connection. */
  connect(): void;
  /** Send a frame (dropped while not connected). */
  send(frame: ClientFrame): void;
  /** Every frame from the server. */
  onFrame(cb: (frame: ServerFrame) => void): () => void;
  /** Connection changes. */
  onState(cb: (state: Connection) => void): () => void;
  /** Stop for good. */
  close(): void;
}
