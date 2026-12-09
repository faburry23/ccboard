// @ccboard/pane-sdk: the bridge between your pane's page and the ccboard board, typed
// (docs/USER_PANES.md). `connect()` says hello, waits for the board's `init`, answers its
// pings, and gives you a `Pane`: the props and data now, callbacks when they change, and
// the calls (select, copy, history, query, settings).

/** The events a pane keeps, the newest first to go: as many as the board keeps. */
export const EVENTS_MAX = 5000;

/** Claude's state (PLAN Appendix B). */
export type LiveState =
  | "working"
  | "your_turn"
  | "needs_approval"
  | "needs_input"
  | "not_running";

export interface Status {
  state: LiveState;
  detail?: string | null;
  since?: number | null;
  doing: string;
}

/** What is selected on the board (a turn, and maybe the entry in it). */
export interface Selection {
  turn: number;
  call?: string | null;
  file?: string | null;
  seq?: number | null;
  src?: string | null;
  origin?: string;
}

/** The board's PaneProps as data (PLAN 9.2). */
export interface Props {
  mode: "tile" | "full";
  /** The pane's size in CSS px, its title row included (9.8). */
  size: { w: number; h: number };
  visible: boolean;
  focused: boolean;
  zoomed: boolean;
  selection: Selection | null;
  filter: string;
  /** The pane shows the latest entries (not paused); `following` before 0.2.0. */
  atLatest: boolean;
}

/**
 * One event (PLAN Appendix A): the common fields, `kind` (the variant's name, such as
 * "Notice"), and the variant's fields. A variant's own kind is `<variant>_kind`:
 * `notice_kind`, `context_kind`, `background_kind`, `finding_kind`.
 */
export interface BoardEvent {
  kind: string;
  turn: number;
  seq: number;
  ts?: string | null;
  [field: string]: unknown;
}

export interface SessionInfo {
  id: string;
  path?: string;
  cwd?: string | null;
  project?: string | null;
  title?: string | null;
  [field: string]: unknown;
}

/** A list slice as a pane gets it: its entries in order and its other fields. */
export interface ListSlice<T = Record<string, unknown>> {
  entries: T[];
  [field: string]: unknown;
}

/** The answer to `query`. */
export interface Rows {
  columns: string[];
  rows: unknown[][];
}

/** How the SDK talks to the board: in a page, `parent.postMessage` and `message` events.
 * Tests pass a fake. */
export interface Channel {
  post(message: Record<string, unknown>): void;
  listen(handler: (message: unknown) => void): () => void;
}

/** The page's own channel to the board. */
export function windowChannel(win: Window = window): Channel {
  return {
    post: (m) => win.parent.postMessage(m, "*"),
    listen: (handler) => {
      const on = (e: MessageEvent) => {
        if (e.source === win.parent) handler(e.data);
      };
      win.addEventListener("message", on);
      return () => win.removeEventListener("message", on);
    },
  };
}

type Handler<T> = (value: T) => void;

export interface Pane {
  /** The pane's id. */
  readonly id: string;
  /** The props now. */
  readonly props: Props;
  /** The slices now, by name (only those the manifest lists). */
  readonly slices: Record<string, unknown>;
  /** The events so far, the newest EVENTS_MAX of them (when the manifest lists
   * `events`). */
  readonly events: BoardEvent[];
  readonly status: Status | null;
  readonly session: SessionInfo | null;
  /** Called when the props change (mode, visibility, selection...). Returns an unsubscribe. */
  onProps(cb: Handler<Props>): () => void;
  /** Called with a slice's new value whenever it changes. */
  onSlice<T = unknown>(name: string, cb: Handler<T>): () => void;
  /** Called with new events as they arrive. */
  onEvents(cb: Handler<BoardEvent[]>): () => void;
  onStatus(cb: Handler<Status | null>): () => void;
  /** Called after any change at all (props, a slice, events, status). */
  onChange(cb: () => void): () => void;
  /** Select something in every pane. */
  select(sel: Omit<Selection, "origin">): void;
  copy(text: string): void;
  /** What the filter box's counter shows: the match you show as current (0-based, -1 for
   * none) of how many your pane holds for `props.filter`; null for no counter. */
  found(found: { index: number; total: number } | null): void;
  /** The events of an older turn. */
  history(turn: number): Promise<BoardEvent[]>;
  /** Read-only SQL on the database (needs `permissions.query`, accepted at install). */
  query(sql: string, params?: string[], limit?: number): Promise<Rows>;
  /** This pane's own settings, 64 KB in all. */
  settings: {
    get<T = unknown>(key: string): Promise<T | undefined>;
    all(): Promise<Record<string, unknown>>;
    set(key: string, value: unknown): Promise<void>;
  };
}

/** Connect to the board: resolves when the board answered with `init`. */
export function connect(channel: Channel = windowChannel()): Promise<Pane> {
  return new Promise((resolve) => {
    const listeners = {
      props: new Set<Handler<Props>>(),
      events: new Set<Handler<BoardEvent[]>>(),
      status: new Set<Handler<Status | null>>(),
      change: new Set<() => void>(),
      slice: new Map<string, Set<Handler<unknown>>>(),
    };
    const waiting = new Map<
      number,
      { ok: (v: unknown) => void; fail: (e: Error) => void }
    >();
    let next = 1;
    const send = (m: Record<string, unknown>) =>
      channel.post({ ccboard: 1, ...m });
    const ask = <T>(m: Record<string, unknown>): Promise<T> =>
      new Promise<T>((ok, fail) => {
        const req = next++;
        waiting.set(req, { ok: ok as (v: unknown) => void, fail });
        send({ ...m, req });
      });
    const on = <T>(set: Set<Handler<T>>, cb: Handler<T>) => {
      set.add(cb);
      return () => void set.delete(cb);
    };
    const changed = () => listeners.change.forEach((cb) => cb());

    let pane: Pane | null = null;
    const state: {
      id: string;
      props: Props;
      slices: Record<string, unknown>;
      events: BoardEvent[];
      status: Status | null;
      session: SessionInfo | null;
    } = {
      id: "",
      props: {
        mode: "full",
        size: { w: 0, h: 0 },
        visible: true,
        focused: false,
        zoomed: false,
        selection: null,
        filter: "",
        atLatest: true,
      },
      slices: {},
      events: [],
      status: null,
      session: null,
    };

    channel.listen((raw) => {
      const m = raw as Record<string, unknown> | null;
      if (!m || m.ccboard !== 1) return;
      switch (m.type) {
        case "ping":
          send({ type: "pong" });
          return;
        case "init":
          state.id = String(m.pane ?? "");
          state.props = m.props as Props;
          state.slices = (m.slices ?? {}) as Record<string, unknown>;
          state.events = (m.events ?? []) as BoardEvent[];
          state.status = (m.status ?? null) as Status | null;
          state.session = (m.session ?? null) as SessionInfo | null;
          if (!pane) {
            pane = makePane();
            resolve(pane);
          } else changed(); // the board was reloaded and said hello again
          return;
        case "props":
          if (!m.props || typeof m.props !== "object") return;
          state.props = { ...state.props, ...(m.props as Props) };
          listeners.props.forEach((cb) => cb(state.props));
          break;
        case "slice": {
          const name = String(m.name);
          state.slices = { ...state.slices, [name]: m.value };
          listeners.slice.get(name)?.forEach((cb) => cb(m.value));
          break;
        }
        case "events": {
          const fresh = (m.events ?? []) as BoardEvent[];
          // the newest EVENTS_MAX, as the board keeps (review PAN-16: every event of a
          // day, copied on each message); a new array, so a pane may compare it
          state.events = [...state.events, ...fresh].slice(-EVENTS_MAX);
          listeners.events.forEach((cb) => cb(fresh));
          break;
        }
        case "status":
          state.status = (m.status ?? null) as Status | null;
          listeners.status.forEach((cb) => cb(state.status));
          break;
        case "reply": {
          const w = waiting.get(Number(m.req));
          if (!w) return;
          waiting.delete(Number(m.req));
          if (m.error) w.fail(new Error(String(m.error)));
          else w.ok(m.value);
          return;
        }
        default:
          return;
      }
      changed();
    });

    function makePane() {
      return {
        get id() {
          return state.id;
        },
        get props() {
          return state.props;
        },
        get slices() {
          return state.slices;
        },
        get events() {
          return state.events;
        },
        get status() {
          return state.status;
        },
        get session() {
          return state.session;
        },
        onProps: (cb: Handler<Props>) => on(listeners.props, cb),
        onEvents: (cb: Handler<BoardEvent[]>) => on(listeners.events, cb),
        onStatus: (cb: Handler<Status | null>) => on(listeners.status, cb),
        onChange: (cb: () => void) => {
          listeners.change.add(cb);
          return () => void listeners.change.delete(cb);
        },
        onSlice<T>(name: string, cb: Handler<T>) {
          const set = listeners.slice.get(name) ?? new Set();
          listeners.slice.set(name, set);
          return on(set as Set<Handler<T>>, cb);
        },
        select: (sel: Omit<Selection, "origin">) => send({ type: "select", sel }),
        copy: (text: string) => send({ type: "copy", text }),
        found: (found: { index: number; total: number } | null) =>
          send({ type: "found", found }),
        history: (turn: number) => ask<BoardEvent[]>({ type: "history", turn }),
        query: (sql: string, params: string[] = [], limit?: number) =>
          ask<Rows>({ type: "query", sql, params, limit }),
        settings: {
          get: <T>(key: string) => ask<T | undefined>({ type: "settings.get", key }),
          all: () => ask<Record<string, unknown>>({ type: "settings.get" }),
          set: (key: string, value: unknown) =>
            ask<boolean>({ type: "settings.set", key, value }).then(() => undefined),
        },
      };
    }

    send({ type: "hello" });
  });
}

/** Views for the two sizes. Each gets the element to fill and the pane; it is called again
 * after every change, and when the mode changes the element is emptied first. With React,
 * render into the element (`createRoot(el).render(...)`) from these. */
export interface Views {
  tile(el: HTMLElement, pane: Pane): void;
  full(el: HTMLElement, pane: Pane): void;
}

/** What `render` returns: call it to stop; `redraw()` after your own data changed (an
 * answer to `query`, a timer). */
export type Rendering = (() => void) & { redraw(): void };

/** Draw the pane with plain DOM: the tile or the full view by the board's `mode`, again on
 * every change. */
export function render(pane: Pane, views: Views, root: HTMLElement): Rendering {
  let mode: Props["mode"] | null = null;
  let queued = false;
  const draw = () => {
    queued = false;
    if (pane.props.mode !== mode) {
      root.replaceChildren();
      mode = pane.props.mode;
    }
    (mode === "tile" ? views.tile : views.full)(root, pane);
  };
  // many messages in a row (a burst of events) draw once
  const later = () => {
    if (queued) return;
    queued = true;
    queueMicrotask(draw);
  };
  draw();
  const stop = pane.onChange(later);
  return Object.assign(() => stop(), { redraw: later });
}
