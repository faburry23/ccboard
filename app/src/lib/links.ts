// Links to the web. In a browser tab they open in a new tab; in the desktop app, whose
// webview opens no new windows, a click asks the server to open the system browser
// (the `shell` frame, PLAN Appendix B).
import type { MouseEvent } from "react";

import type { BoardApi } from "../shell/context";
import { inApp } from "../transport/live";

export function openUrl(api: BoardApi, url: string): void {
  api.send({ type: "shell", action: "open_url", args: { url } });
}

/** The props of an `<a>` to `url`. */
export function linkProps(api: BoardApi, url: string) {
  return {
    target: "_blank",
    rel: "noreferrer noopener",
    onClick: (e: MouseEvent) => {
      if (!inApp()) return;
      e.preventDefault();
      openUrl(api, url);
    },
  };
}
