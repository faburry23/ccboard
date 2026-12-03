import React from "react";
import ReactDOM from "react-dom/client";

import App from "./App";
import { BoardContext, type BoardApi } from "./shell/context";
import { attach } from "./transport/connect";
import { requestHistory } from "./transport/history";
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
  history: (turn) => requestHistory(transport, turn),
};

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <BoardContext.Provider value={api}>
      <App />
    </BoardContext.Provider>
  </React.StrictMode>,
);
