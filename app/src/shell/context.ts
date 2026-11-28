// What the shell offers panes and screens without them touching the transport.
import { createContext, useContext } from "react";

import type { BoardEvent, ClientFrame } from "../store/types";

export interface BoardApi {
  send(frame: ClientFrame): void;
  copy(text: string): void;
  /** The events of one turn, from the server. */
  history(turn: number): Promise<BoardEvent[]>;
}

export const BoardContext = createContext<BoardApi>({
  send: () => {},
  copy: (text) => void navigator.clipboard?.writeText(text),
  history: async () => [],
});

export const useBoardApi = (): BoardApi => useContext(BoardContext);
