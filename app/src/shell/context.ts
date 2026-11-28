// What the shell offers panes and screens without them touching the transport.
import { createContext, useContext } from "react";

import type { ClientFrame } from "../store/types";

export interface BoardApi {
  send(frame: ClientFrame): void;
  copy(text: string): void;
}

export const BoardContext = createContext<BoardApi>({
  send: () => {},
  copy: (text) => void navigator.clipboard?.writeText(text),
});

export const useBoardApi = (): BoardApi => useContext(BoardContext);
