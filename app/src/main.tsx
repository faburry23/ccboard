import React from "react";
import ReactDOM from "react-dom/client";

import App from "./App";
import { BoardContext, type BoardApi } from "./shell/context";
import type { BoardEvent } from "./store/types";
import { attach } from "./transport/connect";
import { inApp, liveSubscribe } from "./transport/live";
import { WsTransport, takeToken, wsUrl } from "./transport/ws";

const transport = new WsTransport({
  url: wsUrl(),
  token: takeToken(),
  subscribe: liveSubscribe(),
  // web page panes' webviews left from before (a reload, a lost connection): gone; the
  // panes on the board show theirs again once the connection is open (step 4.3)
  then: inApp()
    ? [
        {
          type: "shell",
          action: "page",
          args: { id: "all", op: "close_all" },
        },
      ]
    : [],
});
attach(transport);
transport.connect();

const api: BoardApi = {
  send: (frame) => transport.send(frame),
  copy: (text) => void navigator.clipboard?.writeText(text),
  history: (turn) =>
    new Promise<BoardEvent[]>((resolve) => {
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
        const mine = f.events.filter((e) => e.turn === turn);
        if (f.events.length > 0 && mine.length === 0) return; // another turn's answer
        gathered.push(...mine);
        if (!f.more) done(gathered);
      });
      const timer = setTimeout(() => done([]), 10_000);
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
