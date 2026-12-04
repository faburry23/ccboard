// User panes (step 8.1): an installed pane's page runs in an iframe sandboxed with
// `allow-scripts` only (no `allow-same-origin`: it cannot reach the board, its storage or
// the token), served by the server under its own Content-Security-Policy. The board talks
// to it over postMessage (the bridge, docs/USER_PANES.md):
//
//   board → pane   {ccboard: 1, type: "init", pane, props, slices, events, status, session}
//                  {ccboard: 1, type: "props", props}
//                  {ccboard: 1, type: "slice", name, value}      the slice whenever it changes
//                  {ccboard: 1, type: "events", events}          new events
//                  {ccboard: 1, type: "status", status}
//                  {ccboard: 1, type: "reply", req, value?, error?}
//                  {ccboard: 1, type: "ping"}
//   pane → board   {ccboard: 1, type: "hello"}
//                  {ccboard: 1, type: "select", sel} · "copy" {text} · "pong"
//                  {ccboard: 1, type: "found", found: {index, total} | null}  (9.9b)
//                  {ccboard: 1, type: "history", req, turn}
//                  {ccboard: 1, type: "query", req, sql, params?, limit?}
//                  {ccboard: 1, type: "settings.get", req, key?}
//                  {ccboard: 1, type: "settings.set", req, key, value}
//
// One iframe for both sizes: the pane is told its `mode`. A pane that does not answer
// pings for 10 s shows "failed · reload" in its frame.
import { useEffect, useRef, useState } from "react";

import { register, PANES } from "../panes/registry";
import type { PaneModule, PaneProps } from "../panes/types";
import { useBoardApi } from "../shell/context";
import { entries, type Keyed } from "../store/slices";
import { useBoard, type BoardState } from "../store/store";
import type { BoardEvent, SliceName, UserPaneInfo } from "../store/types";

export const PING_MS = 5000;
export const DEAD_MS = 10_000;
/** The most a pane's settings may hold (the server refuses more too). */
export const SETTINGS_MAX = 64 * 1024;

/** The settings key a pane's own settings live under. */
export const settingsKey = (id: string) => `pane:${id}`;

/** What a pane is given of PaneProps: data only (functions become messages). */
function propsData(p: PaneProps) {
  return {
    mode: p.mode,
    size: p.size,
    visible: p.visible,
    focused: p.focused,
    zoomed: p.zoomed,
    selection: p.selection,
    filter: p.filter,
    following: p.following,
  };
}

/** A slice as a pane gets it: a keyed slice as `{entries, ...its other fields}`, a whole
 * slice as it is. */
function sliceData(s: BoardState, name: string): unknown {
  const v = s.slices[name as SliceName];
  if (v == null) return null;
  const k = v as Keyed;
  return k.order ? { ...k.rest, entries: entries(v) } : v;
}

function readSlices(s: BoardState, names: string[]): Record<string, unknown> {
  const out: Record<string, unknown> = {};
  for (const n of names)
    if (n !== "events" && n !== "status" && n !== "session")
      out[n] = sliceData(s, n);
  return out;
}

type Msg = { ccboard?: number; type?: string; [k: string]: unknown };

/** The bridge between the board and one pane's iframe. */
export function useBridge(
  info: UserPaneInfo,
  props: PaneProps,
  frame: React.RefObject<HTMLIFrameElement>,
): { failed: boolean; reload(): void; key: number } {
  const api = useBoardApi();
  const { id, slices } = info.manifest;
  const [key, setKey] = useState(0);
  const [failed, setFailed] = useState(false);
  const ready = useRef(false);
  const lastPong = useRef(Date.now());
  const sentSeq = useRef(0);
  const post = (m: Record<string, unknown>) =>
    frame.current?.contentWindow?.postMessage({ ccboard: 1, ...m }, "*");
  const postRef = useRef(post);
  postRef.current = post;
  const propsRef = useRef(props);
  propsRef.current = props;
  // everything the pane starts from: on hello, and again on a session switch (review
  // PAN-3: `sentSeq` kept the old session's last seq, so the new one's events, starting
  // low again, were dropped, and the pane never learned of the switch)
  const init = () => {
    const s = useBoard.getState();
    sentSeq.current = s.events.length ? s.events[s.events.length - 1].seq : 0;
    postRef.current({
      type: "init",
      pane: id,
      props: propsData(propsRef.current),
      slices: readSlices(s, slices),
      events: slices.includes("events") ? s.events : [],
      status: s.status,
      session: s.session,
    });
  };
  const initRef = useRef(init);
  initRef.current = init;

  // pane → board
  useEffect(() => {
    const reply = (req: unknown, value?: unknown, error?: string) =>
      postRef.current({ type: "reply", req, value, error });
    const onMessage = (e: MessageEvent) => {
      if (!frame.current || e.source !== frame.current.contentWindow) return;
      const m = e.data as Msg;
      if (!m || m.ccboard !== 1) return;
      lastPong.current = Date.now();
      setFailed(false); // it answers: not failed, whatever a hidden spell said (PAN-4)
      const s = useBoard.getState();
      switch (m.type) {
        case "hello": {
          ready.current = true;
          initRef.current();
          break;
        }
        case "select":
          if (m.sel && typeof m.sel === "object")
            propsRef.current.select(
              m.sel as Parameters<PaneProps["select"]>[0],
            );
          break;
        case "copy":
          if (typeof m.text === "string") propsRef.current.copy(m.text);
          break;
        case "found": {
          // the filter box's counter; a user pane counts, it does not step (9.9b)
          const f = m.found as { index?: unknown; total?: unknown } | null;
          const total = Number(f?.total);
          propsRef.current.setFound(
            f && Number.isFinite(total) && total >= 0
              ? {
                  index: Number.isFinite(Number(f.index))
                    ? Number(f.index)
                    : -1,
                  total,
                  steps: false,
                }
              : null,
          );
          break;
        }
        case "history":
          void propsRef.current
            .requestHistory(Number(m.turn))
            .then((events) => reply(m.req, events));
          break;
        case "query":
          if (!(info.manifest.permissions?.query && info.accepted.query)) {
            reply(
              m.req,
              undefined,
              "this pane may not query the database (permissions.query)",
            );
            break;
          }
          // the server reads `req` and `limit` as whole numbers: a frame it cannot read
          // would get no answer, so the pane hears why now (review PRO-20)
          if (!Number.isSafeInteger(Number(m.req)) || Number(m.req) < 0) {
            reply(m.req, undefined, "query needs a whole-number req");
            break;
          }
          api.send({
            type: "query",
            pane: id,
            req: Number(m.req),
            sql: String(m.sql ?? ""),
            params: Array.isArray(m.params) ? m.params.map(String) : [],
            limit:
              typeof m.limit === "number" && m.limit >= 0
                ? Math.floor(m.limit)
                : undefined,
          });
          break;
        case "settings.get": {
          const all = (s.settings[settingsKey(id)] ?? {}) as Record<
            string,
            unknown
          >;
          reply(m.req, typeof m.key === "string" ? all[m.key] : all);
          break;
        }
        case "settings.set": {
          if (typeof m.key !== "string") {
            reply(m.req, undefined, "settings.set needs a key");
            break;
          }
          const all = {
            ...((s.settings[settingsKey(id)] ?? {}) as Record<string, unknown>),
            [m.key]: m.value,
          };
          if (JSON.stringify(all).length > SETTINGS_MAX) {
            reply(m.req, undefined, "a pane's settings hold 64 KB at most");
            break;
          }
          useBoard.setState({
            settings: { ...s.settings, [settingsKey(id)]: all },
          });
          api.send({
            type: "settings_put",
            values: { [settingsKey(id)]: all },
          });
          reply(m.req, true);
          break;
        }
        default:
          break; // "pong" and anything unknown
      }
    };
    window.addEventListener("message", onMessage);
    return () => window.removeEventListener("message", onMessage);
  }, [api, frame, id, info, slices]);

  // the server's answers to this pane's queries
  useEffect(
    () =>
      useBoard.subscribe((s, before) => {
        if (s.queryReplies === before.queryReplies) return;
        for (const [k, v] of Object.entries(s.queryReplies)) {
          if (before.queryReplies[k] === v || !k.startsWith(`${id}:`)) continue;
          postRef.current({
            type: "reply",
            req: Number(k.slice(id.length + 1)),
            value: v.result,
            error: v.error,
          });
          // delivered: forget it, or a pane that asks every second grows the store all day
          useBoard.setState((cur) => {
            const rest = { ...cur.queryReplies };
            delete rest[k];
            return { queryReplies: rest };
          });
        }
      }),
    [id],
  );

  // board → pane: props, slices, events, status as they change
  const data = propsData(props);
  const dataKey = JSON.stringify(data);
  useEffect(() => {
    if (ready.current)
      postRef.current({ type: "props", props: JSON.parse(dataKey) });
  }, [dataKey]);
  useEffect(
    () =>
      useBoard.subscribe((s, before) => {
        if (!ready.current) return;
        // another session: the pane starts again from it (the SDK resets on an init)
        if (s.generation !== before.generation) {
          initRef.current();
          return;
        }
        for (const n of slices) {
          if (n === "events") {
            if (s.events !== before.events) {
              const fresh = s.events.filter(
                (e: BoardEvent) => e.seq > sentSeq.current,
              );
              if (fresh.length) {
                sentSeq.current = fresh[fresh.length - 1].seq;
                postRef.current({ type: "events", events: fresh });
              }
            }
          } else if (n === "status") {
            if (s.status !== before.status)
              postRef.current({ type: "status", status: s.status });
          } else if (
            n !== "session" &&
            s.slices[n as SliceName] !== before.slices[n as SliceName]
          ) {
            postRef.current({ type: "slice", name: n, value: sliceData(s, n) });
          }
        }
      }),
    [slices],
  );

  // ping; no answer for DEAD_MS: failed
  const active = info.manifest.kind === "active";
  useEffect(() => {
    lastPong.current = Date.now();
    setFailed(false);
    const t = setInterval(() => {
      // a hidden active pane has no iframe to answer (review PAN-4): not dead
      if (!propsRef.current.visible && active) {
        lastPong.current = Date.now();
        return;
      }
      postRef.current({ type: "ping" });
      if (Date.now() - lastPong.current > DEAD_MS) setFailed(true);
    }, PING_MS);
    return () => clearInterval(t);
  }, [key, active]);

  return {
    failed,
    key,
    reload: () => {
      ready.current = false;
      setKey((k) => k + 1);
    },
  };
}

function makeView(info: UserPaneInfo) {
  const { id, entry } = info.manifest;
  // one component for both sizes, so the iframe stays when the leaf crosses the threshold
  return function UserPaneView(props: PaneProps) {
    const frame = useRef<HTMLIFrameElement>(null);
    const { failed, reload, key } = useBridge(info, props, frame);
    // `ccboard pane dev`: a file changed
    const reloads = useBoard((s) => s.paneReloads[id] ?? 0);
    const seen = useRef(reloads);
    useEffect(() => {
      if (reloads !== seen.current) {
        seen.current = reloads;
        reload();
      }
    }, [reloads, reload]);
    if (!props.visible && info.manifest.kind === "active") return null;
    return (
      <div className="user-pane">
        {failed ? (
          <button type="button" className="user-pane-failed" onClick={reload}>
            {id} failed · reload
          </button>
        ) : null}
        <iframe
          key={key}
          ref={frame}
          title={info.manifest.title}
          src={`/panes/${id}/${entry}`}
          sandbox="allow-scripts"
          referrerPolicy="no-referrer"
        />
      </div>
    );
  };
}

/** Register the installed panes; one whose id a built-in pane has is left out. */
export function registerUserPanes(list: UserPaneInfo[]): string[] {
  const added: string[] = [];
  for (const info of list) {
    const m = info.manifest;
    const existing = PANES[m.id];
    if (existing && !(existing as PaneModule & { user?: boolean }).user)
      continue;
    const View = makeView(info);
    const module: PaneModule & { user: boolean } = {
      user: true,
      manifest: {
        id: m.id,
        title: m.title,
        kind: m.kind,
        // what it reads: its edge lights up and its unread dot shows like a built-in's
        slices: m.slices as PaneModule["manifest"]["slices"],
        tileThreshold: m.tileThreshold ?? { w: 0, h: 0 },
        timeline: false,
      },
      Tile: View,
      Full: View,
    };
    register(module);
    added.push(m.id);
  }
  return added;
}
