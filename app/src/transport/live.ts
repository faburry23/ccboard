// What "live" means for this page. In a browser tab: the session of the server's project
// folder. In the desktop app, which has no folder of its own, the window's address says
// `follow=any`: the newest live session anywhere (Decisions log, step 4.1). The app's
// address also says `app=1`: links and saved files then go through the server's `shell`
// frame (the system browser, a save dialog), because the app's webview opens neither.
import type { ClientFrame } from "../store/types";

// A window locked onto a session (FLW-4) goes back to that one, ended or not.
export function liveSubscribe(
  lock: string | null,
  loc: Location = window.location,
): ClientFrame {
  if (lock != null)
    return {
      type: "subscribe",
      sub: "main",
      project: null,
      session: lock,
      history: "all",
    };
  const any = new URL(loc.href).searchParams.get("follow") === "any";
  return any
    ? {
        type: "subscribe",
        sub: "main",
        project: null,
        any: true,
        history: "all",
      }
    : { type: "subscribe", sub: "main", project: null, history: "all" };
}

/** The page is the desktop app's window. */
export function inApp(loc: Location = window.location): boolean {
  return new URL(loc.href).searchParams.get("app") === "1";
}

/** `ccboard pane dev` opens the board with `pane=<id>`: that pane alone, and the saved
 * layout left as it was (step 8.2). */
export function devPane(loc: Location = window.location): string | null {
  return new URL(loc.href).searchParams.get("pane");
}
