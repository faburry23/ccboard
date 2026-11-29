// The WebSocket transport: the token from the page's URL (moved to sessionStorage and
// taken out of the address bar), hello, subscribe, ping every 20 s, and reconnect with
// backoff (1, 2, 4, 8, 15 s).
import type { Connection } from "../store/store";
import type { ClientFrame, ServerFrame } from "../store/types";
import type { Transport } from "./transport";

export const BACKOFF = [1000, 2000, 4000, 8000, 15000];
export const PING_EVERY = 20_000;
const TOKEN_KEY = "ccboard-token";

/** The token: from `?token=` (then removed from the address bar), else from sessionStorage. */
export function takeToken(
  loc: Location = window.location,
  store: Storage = window.sessionStorage,
): string {
  const url = new URL(loc.href);
  const fromUrl = url.searchParams.get("token");
  if (fromUrl) {
    store.setItem(TOKEN_KEY, fromUrl);
    url.searchParams.delete("token");
    window.history.replaceState(null, "", url.pathname + url.search + url.hash);
    return fromUrl;
  }
  return store.getItem(TOKEN_KEY) ?? "";
}

export interface WsOptions {
  url: string;
  token: string;
  subscribe: ClientFrame;
  /** Frames sent after subscribe on every connection (the app: close stale page webviews). */
  then?: ClientFrame[];
  /** For tests: a WebSocket class and timers. */
  socket?: typeof WebSocket;
  setTimer?: (fn: () => void, ms: number) => unknown;
  clearTimer?: (t: unknown) => void;
}

export class WsTransport implements Transport {
  private ws: WebSocket | null = null;
  private frames = new Set<(f: ServerFrame) => void>();
  private states = new Set<(s: Connection) => void>();
  private attempt = 0;
  private stopped = false;
  private ping: unknown = null;
  private retry: unknown = null;

  constructor(private o: WsOptions) {}

  connect(): void {
    if (this.stopped) return;
    const Socket = this.o.socket ?? WebSocket;
    this.emitState("connecting");
    const ws = new Socket(this.o.url);
    this.ws = ws;
    ws.onopen = () => {
      this.attempt = 0;
      ws.send(
        JSON.stringify({
          type: "hello",
          v: 1,
          token: this.o.token,
          client: "board",
        }),
      );
      ws.send(JSON.stringify(this.o.subscribe));
      for (const f of this.o.then ?? []) ws.send(JSON.stringify(f));
      this.emitState("open");
      this.schedulePing();
    };
    ws.onmessage = (m) => {
      try {
        const frame = JSON.parse(String(m.data)) as ServerFrame;
        if (frame && typeof frame.type === "string")
          this.frames.forEach((cb) => cb(frame));
      } catch {
        // not JSON: ignored, like an unknown frame
      }
    };
    ws.onclose = (e) => this.lost(e.code);
    ws.onerror = () => ws.close();
  }

  private timer(fn: () => void, ms: number): unknown {
    return (this.o.setTimer ?? ((f, t) => setTimeout(f, t)))(fn, ms);
  }

  private clear(t: unknown): void {
    if (t != null) (this.o.clearTimer ?? ((x) => clearTimeout(x as number)))(t);
  }

  private schedulePing(): void {
    this.clear(this.ping);
    this.ping = this.timer(() => {
      this.send({ type: "ping" });
      this.schedulePing();
    }, PING_EVERY);
  }

  private lost(code?: number): void {
    this.clear(this.ping);
    this.ws = null;
    if (code === 4403) {
      // the token is wrong for good (the server restarted): retrying cannot help
      this.stopped = true;
      this.emitState("refused");
      return;
    }
    this.emitState("closed");
    if (this.stopped) return;
    const wait = BACKOFF[Math.min(this.attempt, BACKOFF.length - 1)];
    this.attempt += 1;
    this.retry = this.timer(() => this.connect(), wait);
  }

  send(frame: ClientFrame): void {
    if (this.ws && this.ws.readyState === 1)
      this.ws.send(JSON.stringify(frame));
  }

  onFrame(cb: (f: ServerFrame) => void): () => void {
    this.frames.add(cb);
    return () => this.frames.delete(cb);
  }

  onState(cb: (s: Connection) => void): () => void {
    this.states.add(cb);
    return () => this.states.delete(cb);
  }

  private emitState(s: Connection): void {
    this.states.forEach((cb) => cb(s));
  }

  close(): void {
    this.stopped = true;
    this.clear(this.ping);
    this.clear(this.retry);
    this.ws?.close();
  }
}

/** The server's WebSocket address for the page it served. */
export function wsUrl(loc: Location = window.location): string {
  const scheme = loc.protocol === "https:" ? "wss:" : "ws:";
  return `${scheme}//${loc.host}/ws`;
}
