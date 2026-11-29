// Web (Appendix D; the reference's web pane): every WebFetch and WebSearch. Tile: the
// last fetch (host, status, duration) and the count. Full: one block per call under a bar
// per turn: the URL or the query, the HTTP status, size and duration, or the search's
// results as links (five, Enter for all); a click selects the turn.
import { useCallback, useMemo, useState } from "react";

import { duration, size } from "../../lib/format";
import { useNewDivider } from "../../lib/follow";
import { DEFAULT_KEYS } from "../../lib/keys";
import { usePaneKey } from "../../lib/paneKeys";
import { useJump } from "../../lib/jump";
import { linkProps } from "../../lib/links";
import { useEntries } from "../../lib/slice";
import { VirtualList } from "../../lib/VirtualList";
import { useBoardApi } from "../../shell/context";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";

export interface WebEntry {
  call_id: string;
  tool: "WebFetch" | "WebSearch" | string;
  turn: number;
  seq: number;
  target: string;
  host: string | null;
  status: string;
  duration_ms: number | null;
  code: number | null;
  bytes: number | null;
  hits: [string, string][];
}

/** Search results shown before Enter. */
export const SHOW_RESULTS = 5;
const FAILED = ["error", "denied"];

const manifest: PaneManifest = {
  id: "web",
  title: "Web",
  kind: "passive",
  slices: ["web"],
  tileThreshold: { w: 380, h: 200 },
  keys: DEFAULT_KEYS.filter((k) => k.id === "expand" || k.id === "sync"),
};

const useWeb = () => useEntries<WebEntry>("web");

/** "HTTP 200 · 17.8KB · 640ms", "✗ failed", "◐ running", "3 results · 1.4s". */
function outcome(w: WebEntry): { text: string; cls: string } {
  if (w.status === "running") return { text: "◐ running", cls: "c-running" };
  if (FAILED.includes(w.status))
    return { text: `✗ ${w.status}`, cls: "status-error" };
  const took = w.duration_ms != null ? duration(w.duration_ms) : "";
  if (w.tool === "WebFetch") {
    const parts = [w.code ? `HTTP ${w.code}` : "✓", size(w.bytes), took].filter(
      Boolean,
    );
    return {
      text: parts.join(" · "),
      cls: w.code && w.code >= 400 ? "status-error" : "diff-plus",
    };
  }
  const n = w.hits.length;
  return {
    text: [`${n} result${n === 1 ? "" : "s"}`, took]
      .filter(Boolean)
      .join(" · "),
    cls: "diff-plus",
  };
}

const plural = (n: number, one: string, many: string) =>
  `${n} ${n === 1 ? one : many}`;

function Counters() {
  const n = useWeb().length;
  return n ? <span>{n}</span> : null;
}

function Tile() {
  const all = useWeb();
  const fetches = all.filter((w) => w.tool === "WebFetch");
  const last = fetches[fetches.length - 1] ?? all[all.length - 1];
  if (!last) return <div className="dim">No web calls yet</div>;
  const o = outcome(last);
  return (
    <div className="web-tile">
      <div>
        <strong>
          {last.tool === "WebFetch"
            ? (last.host ?? last.target)
            : `“${last.target}”`}
        </strong>
      </div>
      <div className={o.cls}>{o.text}</div>
      <div className="dim">
        {plural(fetches.length, "fetch", "fetches")} ·{" "}
        {plural(all.length - fetches.length, "search", "searches")}
      </div>
    </div>
  );
}

function Block({
  w,
  open,
  selected,
  onSelect,
  onToggle,
}: {
  w: WebEntry;
  open: boolean;
  selected: boolean;
  onSelect(): void;
  onToggle(): void;
}) {
  const api = useBoardApi();
  const o = outcome(w);
  const hits = open ? w.hits : w.hits.slice(0, SHOW_RESULTS);
  return (
    <div
      className={`web-block${FAILED.includes(w.status) ? " bad" : ""}${selected ? " selected" : ""}`}
      data-call={w.call_id}
      onClick={onSelect}
      onDoubleClick={onToggle}
    >
      <div>
        <strong>{w.tool === "WebFetch" ? "fetch " : "search "}</strong>
        {w.tool === "WebFetch" ? (
          <a href={w.target} {...linkProps(api, w.target)}>
            {w.target}
          </a>
        ) : (
          <em>“{w.target}”</em>
        )}{" "}
        <span className={o.cls}>{o.text}</span>
      </div>
      {hits.map(([title, url]) => (
        <div key={url} className="web-hit">
          ·{" "}
          <a href={url} {...linkProps(api, url)}>
            {title}
          </a>
        </div>
      ))}
      {!open && w.hits.length > SHOW_RESULTS ? (
        <div className="dim">… {w.hits.length - SHOW_RESULTS} more · Enter</div>
      ) : null}
    </div>
  );
}

function Full(props: PaneProps) {
  const all = useWeb();
  const [open, setOpen] = useState<Map<number, boolean>>(new Map());
  const [cursor, setCursor] = useState<string | null>(null);
  const filter = props.filter.toLowerCase();
  const shown = useMemo(
    () =>
      filter
        ? all.filter((w) =>
            [w.tool, w.target, ...w.hits.flat()]
              .join("\n")
              .toLowerCase()
              .includes(filter),
          )
        : all,
    [all, filter],
  );
  const divider = useNewDivider(shown.length, props.following);
  const { reveal, flash, mine } = useJump(shown, props.selection);
  const current =
    shown.find((w) => w.call_id === cursor) ?? shown[shown.length - 1];
  const toggle = useCallback(
    (w: WebEntry) => {
      setOpen((m) => new Map(m).set(w.seq, !m.get(w.seq)));
      props.pause();
    },
    [props],
  );
  usePaneKey("sync", () => {
    if (!current) return;
    const sel = { turn: current.turn, seq: current.seq, call: current.call_id };
    mine(sel);
    props.select(sel);
  });
  usePaneKey("expand", () => current && toggle(current));
  usePaneKey("copy", () => current && props.copy(current.target));
  usePaneKey(
    "copy_more",
    () =>
      current &&
      props.copy(current.hits.map(([t, u]) => `${t} ${u}`).join("\n")),
  );
  if (all.length === 0) return <div className="dim">No web calls yet</div>;
  return (
    <div className="web-full">
      <VirtualList
        items={shown}
        keyOf={(w) => w.call_id}
        following={props.following}
        dividerAt={divider}
        reveal={reveal}
        flash={flash}
        onScrollUp={props.pause}
        onBottom={props.follow}
        estimate={44}
        render={(w, i) => (
          <>
            {i === 0 || shown[i - 1].turn !== w.turn ? (
              <div className="turn-bar">
                <strong>turn {w.turn}</strong>
              </div>
            ) : null}
            <Block
              w={w}
              open={!!open.get(w.seq)}
              selected={props.selection?.turn === w.turn}
              onToggle={() => toggle(w)}
              onSelect={() => {
                setCursor(w.call_id);
                const sel = { turn: w.turn, call: w.call_id, seq: w.seq };
                mine(sel);
                props.select(sel);
                props.pause();
              }}
            />
          </>
        )}
      />
    </div>
  );
}

export default definePane({ manifest, Tile, Full, Counters });
