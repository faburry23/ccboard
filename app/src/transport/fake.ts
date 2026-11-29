// A transport that replays recorded frames (tests/fixtures/frames/*.json, made by
// `ccboard dump-frames`), for tests and for working on panes without a server.
import type { Connection } from "../store/store";
import type { ClientFrame, ServerFrame } from "../store/types";
import type { Transport } from "./transport";

export class FakeTransport implements Transport {
  sent: ClientFrame[] = [];
  private frames = new Set<(f: ServerFrame) => void>();
  private states = new Set<(s: Connection) => void>();

  constructor(private recorded: ServerFrame[] = []) {}

  connect(): void {
    this.states.forEach((cb) => cb("open"));
    for (const f of this.recorded) this.push(f);
  }

  /** Deliver one more frame, as if the server sent it. */
  push(frame: ServerFrame): void {
    this.frames.forEach((cb) => cb(frame));
  }

  send(frame: ClientFrame): void {
    this.sent.push(frame);
  }

  onFrame(cb: (f: ServerFrame) => void): () => void {
    this.frames.add(cb);
    return () => this.frames.delete(cb);
  }

  onState(cb: (s: Connection) => void): () => void {
    this.states.add(cb);
    return () => this.states.delete(cb);
  }

  close(): void {
    this.states.forEach((cb) => cb("closed"));
  }
}
