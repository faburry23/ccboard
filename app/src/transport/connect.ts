// Wire a transport to the store: every frame goes through applyFrame.
import { applyFrame } from "../store/apply";
import { useBoard } from "../store/store";
import type { Transport } from "./transport";

export function attach(t: Transport, now: () => number = Date.now): () => void {
  const offFrame = t.onFrame((frame) =>
    useBoard.setState((s) => applyFrame(s, frame, now())),
  );
  const offState = t.onState((connection) => useBoard.setState({ connection }));
  return () => {
    offFrame();
    offState();
  };
}
