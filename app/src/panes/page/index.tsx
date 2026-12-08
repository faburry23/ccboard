// Web page (PLAN 3.5, step 4.3; Appendix D "web pane"): a web page inside the board, for
// documentation or a video. An active pane: the page is unloaded while the pane is hidden
// and never receives session data. In the desktop app the page is a child webview the app
// places over the pane (the `shell` frame's `page` action), so sites that refuse to be
// framed still load; in a browser tab it is a sandboxed iframe. Tile: the address.
// Full: an address field, back, reload, open in the system browser, and the page.
//
// Turned off by the owner on 2026-12-08 (Decisions log): YouTube no longer plays in an
// embedded webview, and a whole site in a small pane is not usable. The code stays and
// its tests still run; PAGE_PANE = true brings it back (and with it TODO's 4.3, B.15).
import { useEffect, useRef, useState, type FormEvent } from "react";

import { openUrl } from "../../lib/links";
import { useBoardApi, type BoardApi } from "../../shell/context";
import { useBoard } from "../../store/store";
import { useUi } from "../../store/ui";
import { inApp } from "../../transport/live";
import { definePane } from "../definePane";
import type { PaneManifest, PaneModule, PaneProps } from "../types";

/** The Web page pane is offered and works; false: a notice only, no webview. */
export const PAGE_PANE = false;

const manifest: PaneManifest = {
  timeline: false,
  id: "page",
  title: "Web page",
  kind: "active",
  slices: [],
  tileThreshold: { w: 260, h: 160 },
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
  return youtubeWatch(u) ?? u.href;
}

/** YouTube refuses an embedded player opened on its own (no Referer naming the embedding
 * site: "video player configuration error", error 153), so `/embed/<id>` becomes the
 * watch page, which plays (review B.15d). */
function youtubeWatch(u: URL): string | null {
  const host = u.hostname.replace(/^www\./, "");
  if (host !== "youtube.com" && host !== "youtube-nocookie.com") return null;
  const m = /^\/embed\/([A-Za-z0-9_-]+)\/?$/.exec(u.pathname);
  if (!m) return null;
  const watch = new URL("https://www.youtube.com/watch");
  watch.searchParams.set("v", m[1]);
  const start = u.searchParams.get("start");
  if (start && /^\d+$/.test(start)) watch.searchParams.set("t", `${start}s`);
  return watch.href;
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
  useKeptPage(props, url);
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

/** The webview's id, kept in the leaf's args so the tile and the full view share it. */
function usePageId(props: PaneProps): string {
  const [fresh] = useState(() => `p${Date.now().toString(36)}${next++}`);
  const saved = typeof props.args.page === "string" ? props.args.page : null;
  const { args, setArgs } = props;
  useEffect(() => {
    if (saved == null && inApp()) setArgs({ ...args, page: fresh });
  }, [saved, fresh, args, setArgs]);
  return saved ?? fresh;
}

/** Webviews whose close is waiting one tick: a tile or a full view that mounts for the
 * same id in between keeps the page loaded (review B.15c: zoom in and out switches the
 * pane between tile and full, and a new webview loads the whole page again). */
const closing = new Map<string, number>();

function keep(id: string): void {
  window.clearTimeout(closing.get(id));
  closing.delete(id);
}

function closeSoon(id: string, close: () => void): void {
  keep(id);
  closing.set(
    id,
    window.setTimeout(() => {
      closing.delete(id);
      close();
    }, 0),
  );
}

/** The tile in the app: the page stays loaded but hidden (it is closed when the leaf is
 * hidden or gone, as the full view does). */
function useKeptPage(props: PaneProps, url: string): void {
  const api = useBoardApi();
  const id = usePageId(props);
  const app = inApp() && url !== "";
  const send = (op: string) =>
    api.send({ type: "shell", action: "page", args: { id, op } });
  const sendRef = useRef(send);
  sendRef.current = send;
  useEffect(() => {
    if (!app) return;
    keep(id);
    sendRef.current(props.visible ? "hide" : "close");
    return () => closeSoon(id, () => sendRef.current("close"));
  }, [app, id, props.visible]);
}

/** The desktop app's webview over `slot`: shown with the pane, hidden under a menu or a
 * screen, closed (its memory freed) when the pane is hidden or gone. */
function useNativePage(
  api: BoardApi,
  id: string,
  slot: React.RefObject<HTMLDivElement>,
  url: string,
  visible: boolean,
): void {
  const covered = useUi((s) => s.menu || s.screen != null);
  // the transport closes every page webview on each new connection: show it again then
  const connection = useBoard((s) => s.connection);
  const send = (args: Record<string, unknown>) =>
    api.send({ type: "shell", action: "page", args: { id, ...args } });
  const sendRef = useRef(send);
  sendRef.current = send;
  useEffect(() => keep(id), [id]);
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
    // one `show` per animation frame at most, and none when nothing moved: a divider
    // drag or a window resize fires the observer many times a frame, and each `show` is
    // a call on the app's main thread (review B.15c)
    let last = "";
    let frame: number | null = null;
    const send = () => {
      frame = null;
      const r = el.getBoundingClientRect();
      const box = {
        x: Math.round(r.left),
        y: Math.round(r.top),
        w: Math.max(1, Math.round(r.width)),
        h: Math.max(1, Math.round(r.height)),
      };
      const key = JSON.stringify(box);
      if (key === last) return;
      last = key;
      sendRef.current({ op: "show", url, ...box });
    };
    const place = () => {
      if (frame == null) frame = window.requestAnimationFrame(send);
    };
    send();
    window.addEventListener("resize", place);
    const ro =
      typeof ResizeObserver === "undefined" ? null : new ResizeObserver(place);
    ro?.observe(el);
    return () => {
      if (frame != null) window.cancelAnimationFrame(frame);
      window.removeEventListener("resize", place);
      ro?.disconnect();
    };
  }, [slot, url, visible, covered, connection]);
  // gone from the board, or now a tile: close it unless the tile keeps it
  useEffect(
    () => () => closeSoon(id, () => sendRef.current({ op: "close" })),
    [id],
  );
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
  const id = usePageId(props);
  useNativePage(api, id, slot, app ? url : "", props.visible);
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
    delete rest.url; // the webview's id stays: the next address reuses it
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
          placeholder="an address: https://www.youtube.com/watch?v=…"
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

/** The pane itself, registered when PAGE_PANE is on (its tests register it). */
export const pagePane: PaneModule = { manifest, Tile, Full };

function Off() {
  return (
    <div className="page-tile dim">
      The Web page pane is turned off. Pane menu → Change pane to… puts another
      here.
    </div>
  );
}

/** While it is off: the same id and title, so a saved layout that has it still opens,
 * with a notice in its place and no page loaded. */
const offPane: PaneModule = {
  manifest: { ...manifest, off: true },
  Tile: Off,
  Full: Off,
};

export default definePane(PAGE_PANE ? pagePane : offPane);
