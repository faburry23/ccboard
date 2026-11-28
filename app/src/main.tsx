import React from "react";
import ReactDOM from "react-dom/client";

import App from "./App";
import { attach } from "./transport/connect";
import { WsTransport, takeToken, wsUrl } from "./transport/ws";

const transport = new WsTransport({
  url: wsUrl(),
  token: takeToken(),
  subscribe: { type: "subscribe", sub: "main", project: null, history: "all" },
});
attach(transport);
transport.connect();

ReactDOM.createRoot(document.getElementById("root") as HTMLElement).render(
  <React.StrictMode>
    <App />
  </React.StrictMode>,
);
