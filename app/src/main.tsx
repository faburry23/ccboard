import React from "react";
import ReactDOM from "react-dom/client";

import App from "./App";
import { BoardContext, type BoardApi } from "./shell/context";
import { useUi } from "./store/ui";
import { attach } from "./transport/connect";
import { requestHistory } from "./transport/history";
import { inApp, liveSubscribe } from "./transport/live";
import { WsTransport, takeToken, wsUrl } from "./transport/ws";

const transport = new WsTransport({
  url: wsUrl(),
  token: takeToken(),
  // the lock is a setting, not known yet: the strip puts it back (FLW-4)
  subscribe: liveSubscribe(null),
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

// no pane until the saved layout is known (Shell; the owner, 2026-12-03)
useUi.setState({ layoutWait: true });

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <BoardContext.Provider value={api}>
      <App />
    </BoardContext.Provider>
  </React.StrictMode>,
);
