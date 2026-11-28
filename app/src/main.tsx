import React from "react";
import ReactDOM from "react-dom/client";

import App from "./App";
import { BoardContext, type BoardApi } from "./shell/context";
import type { BoardEvent } from "./store/types";
import { attach } from "./transport/connect";
import { WsTransport, takeToken, wsUrl } from "./transport/ws";

const transport = new WsTransport({
  url: wsUrl(),
  token: takeToken(),
  subscribe: { type: "subscribe", sub: "main", project: null, history: "all" },
});
attach(transport);
transport.connect();

const api: BoardApi = {
  send: (frame) => transport.send(frame),
  copy: (text) => void navigator.clipboard?.writeText(text),
  history: (turn) =>
    new Promise<BoardEvent[]>((resolve) => {
      const off = transport.onFrame((f) => {
        if (f.type === "events" && f.history) {
          off();
          resolve(f.events.filter((e) => e.turn === turn));
        }
      });
      transport.send({ type: "history", sub: "main", turn });
    }),
};

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <BoardContext.Provider value={api}>
      <App />
    </BoardContext.Provider>
  </React.StrictMode>,
);
