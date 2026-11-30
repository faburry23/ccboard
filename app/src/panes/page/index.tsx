// Web page (PLAN 3.5, step 4.3; Appendix D "web pane"): a web page inside the board, for
// documentation or a video. An active pane: the page is unloaded while the pane is hidden
// and never receives session data. In the desktop app the page is a child webview the app
// places over the pane (the `shell` frame's `page` action), so sites that refuse to be
// framed still load; in a browser tab it is a sandboxed iframe. Tile: the address.
// Full: an address field, back, reload, open in the system browser, and the page.
import { useEffect, useRef, useState, type FormEvent } from "react";

import { openUrl } from "../../lib/links";
import { useBoardApi, type BoardApi } from "../../shell/context";
import { useBoard } from "../../store/store";
import { useUi } from "../../store/ui";
import { inApp } from "../../transport/live";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";

const manifest: PaneManifest = {
  timeline: false,
  id: "page",
  title: "Web page",
  kind: "active",
  slices: [],
  tileThreshold: { w: 260, h: 160 },
  keys: [],
};

/** What the address field holds, as an address to load: `https://` added when there is
 * no scheme. Null for anything but http and https, and for the board's own origin (a
 * page there could reach the board). */
export function pageUrl(
  text: string,
  origin: string = window.location.origin,
): string | null {
  const t = text.trim();
  if (!t) return null;
  const withScheme = /^[a-z][a-z0-9+.-]*:/i.test(t) ? t : `https://${t}`;
  let u: URL;
  try {
    u = new URL(withScheme);
  } catch {
    return null;
  }
  if (u.protocol !== "https:" && u.protocol !== "http:") return null;
  if (u.origin === origin) return null;
  return u.href;
}

const hostOf = (url: string) => {
  try {
    return new URL(url).host;
  } catch {
    return url;
  }
};

function Tile(props: PaneProps) {
  const url = String(props.args.url ?? "");
  return (
    <div className="page-tile">
      {url ? (
        <>
          <div>{hostOf(url)}</div>
          <div className="dim">not loaded at this size · z to show it</div>
        </>
      ) : (
        <div className="dim">
          No page · make the pane larger to type an address
        </div>
      )}
    </div>
  );
}

let next = 0;

/** The desktop app's webview over `slot`: shown with the pane, hidden under a menu or a
 * screen, closed (its memory freed) when the pane is hidden or gone. */
function useNativePage(
  api: BoardApi,
  slot: React.RefObject<HTMLDivElement>,
  url: string,
  visible: boolean,
): string {
  const [id] = useState(() => `p${Date.now().toString(36)}${next++}`);
  const covered = useUi((s) => s.menu || s.screen != null);
  // the transport closes every page webview on each new connection: show it again then
  const connection = useBoard((s) => s.connection);
  const send = (args: Record<string, unknown>) =>
    api.send({ type: "shell", action: "page", args: { id, ...args } });
  const sendRef = useRef(send);
  sendRef.current = send;
  useEffect(() => {
    const el = slot.current;
    if (!url || !visible || connection !== "open" || !el) {
      sendRef.current({ op: "close" });
      return;
    }
    if (covered) {
      sendRef.current({ op: "hide" });
      return;
    }
    const place = () => {
      const r = el.getBoundingClientRect();
      sendRef.current({
        op: "show",
        url,
        x: Math.round(r.left),
        y: Math.round(r.top),
        w: Math.max(1, Math.round(r.width)),
        h: Math.max(1, Math.round(r.height)),
      });
    };
    place();
    window.addEventListener("resize", place);
    const ro =
      typeof ResizeObserver === "undefined" ? null : new ResizeObserver(place);
    ro?.observe(el);
    return () => {
      window.removeEventListener("resize", place);
      ro?.disconnect();
    };
  }, [slot, url, visible, covered, connection]);
  // gone from the board: close it
  useEffect(() => () => sendRef.current({ op: "close" }), []);
  return id;
}

function Full(props: PaneProps) {
  const api = useBoardApi();
  const app = inApp();
  const url = String(props.args.url ?? "");
  const [draft, setDraft] = useState(url);
  const [wrong, setWrong] = useState(false);
  // the browser tab's back: the addresses typed before (a framed page's own history
  // cannot be reached from the board)
  const [earlier, setEarlier] = useState<string[]>([]);
  const [reloads, setReloads] = useState(0);
  const slot = useRef<HTMLDivElement>(null);
  const field = useRef<HTMLInputElement>(null);
  const id = useNativePage(api, slot, app ? url : "", props.visible);
  useEffect(() => setDraft(url), [url]);
  const go = (to: string) => {
    if (to === url) return;
    if (url) setEarlier((e) => [...e.slice(-49), url]);
    props.setArgs({ ...props.args, url: to });
  };
  const submit = (e: FormEvent) => {
    e.preventDefault();
    const to = pageUrl(draft);
    setWrong(to == null);
    if (to) go(to);
  };
  const back = () => {
    if (app) {
      api.send({ type: "shell", action: "page", args: { id, op: "back" } });
      return;
    }
    const prev = earlier[earlier.length - 1];
    if (!prev) return;
    setEarlier((e) => e.slice(0, -1));
    props.setArgs({ ...props.args, url: prev });
  };
  // review B.15b: the page goes (its webview closes), the field is ready for a new one
  const clear = () => {
    if (url) setEarlier((e) => [...e.slice(-49), url]);
    const rest = { ...props.args };
    delete rest.url;
    props.setArgs(rest);
    setDraft("");
    setWrong(false);
    field.current?.focus();
  };
  const reload = () => {
    if (app)
      api.send({ type: "shell", action: "page", args: { id, op: "reload" } });
    else setReloads((n) => n + 1);
  };
  return (
    <div className="page-full">
      <form className="page-bar" onSubmit={submit}>
        <button
          type="button"
          onClick={back}
          disabled={!app && earlier.length === 0}
          aria-label="back"
          title="back"
        >
          ←
        </button>
        <button
          type="button"
          onClick={reload}
          disabled={!url}
          aria-label="reload"
          title="reload"
        >
          ⟳
        </button>
        <input
          ref={field}
          aria-label="address"
          value={draft}
          placeholder="an address: https://www.youtube.com/embed/…"
          spellCheck={false}
          onChange={(e) => {
            setDraft(e.target.value);
            setWrong(false);
          }}
          onKeyDown={(e) => e.stopPropagation()} // typing is not board keys
        />
        <button
          type="button"
          onClick={clear}
          disabled={!url}
          aria-label="close page"
          title="close the page"
        >
          ✕
        </button>
        <button
          type="button"
          onClick={props.toggleZoom}
          aria-label={props.zoomed ? "every pane" : "zoom"}
          title={
            props.zoomed
              ? "back to every pane"
              : "zoom (a click inside the page sends your keys to the page)"
          }
        >
          {props.zoomed ? "⤡" : "⤢"}
        </button>
        <button
          type="button"
          onClick={() => url && openUrl(api, url)}
          disabled={!url}
          aria-label="open in the system browser"
          title="open in the system browser"
          hidden={!app}
        >
          ↗
        </button>
        {!app && url ? (
          <a
            href={url}
            target="_blank"
            rel="noreferrer noopener"
            aria-label="open in a new tab"
            title="open in a new tab"
          >
            ↗
          </a>
        ) : null}
      </form>
      {wrong ? (
        <div className="status-error">
          not an http or https address (or the board itself)
        </div>
      ) : null}
      <div className="page-slot" ref={slot} data-page={id}>
        {!url ? (
          <div className="dim">
            Type an address and press Enter. Pages that refuse to be framed load
            in the desktop app, not in a browser tab.
          </div>
        ) : !app && props.visible ? (
          <iframe
            key={reloads}
            title={hostOf(url)}
            src={url}
            // its own origin, never the board's (pageUrl refuses that one)
            sandbox="allow-scripts allow-same-origin allow-popups allow-forms allow-presentation"
            allow="autoplay; encrypted-media; fullscreen; picture-in-picture"
            referrerPolicy="no-referrer"
          />
        ) : null}
      </div>
    </div>
  );
}

export default definePane({ manifest, Tile, Full });
