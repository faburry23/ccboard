// Web (Appendix D; the reference's web pane): every WebFetch and WebSearch. At any size
// (additions 9.1): one block per call under a bar per turn: the URL or the query, the
// HTTP status, size and duration, or the search's results as links (five, Enter for
// all); a click selects the turn.
import { useCallback, useMemo, useState } from "react";

import { Marked, useFindCount } from "../../lib/find";
import { duration, size } from "../../lib/format";
import { useNewDivider } from "../../lib/follow";
import { usePaneKey } from "../../lib/paneKeys";
import { currentOf, useJump } from "../../lib/jump";
import { linkProps, webLink } from "../../lib/links";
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
  tile: false,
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

function Counters() {
  const n = useWeb().length;
  return n ? <span>{n}</span> : null;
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
          webLink(w.target) ? (
            <a href={w.target} {...linkProps(api, w.target)}>
              <Marked text={w.target} />
            </a>
          ) : (
            <Marked text={w.target} />
          )
        ) : (
          <em>
            “<Marked text={w.target} />”
          </em>
        )}{" "}
        <span className={o.cls}>{o.text}</span>
      </div>
      {hits.map(([title, url], i) => (
        // a search can list one address twice: the key is the position too
        <div key={`${i}:${url}`} className="web-hit">
          ·{" "}
          {webLink(url) ? (
            <a href={url} {...linkProps(api, url)}>
              <Marked text={title} />
            </a>
          ) : (
            <Marked text={title} />
          )}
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
  // 9.9b: the filter box counts the matches in what each entry shows: its target and
  // the titles of the results listed (all of them once open; review PAN-6)
  const findTexts = useMemo(
    () =>
      shown.map((w) =>
        [
          w.target,
          ...(open.get(w.seq) ? w.hits : w.hits.slice(0, SHOW_RESULTS)).map(
            ([title]) => title,
          ),
        ].join("\n"),
      ),
    [shown, open],
  );
  useFindCount(findTexts, props);
  // the divider stays until it has scrolled off the top (additions 4; BRD-11)
  const [top, setTop] = useState(0);
  const divider = useNewDivider(shown.length, props.following, top);
  const { reveal, flash, mine } = useJump(shown, props.selection);
  const current = currentOf(
    shown,
    reveal,
    shown.find((w) => w.call_id === cursor),
  );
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
        onTop={setTop}
        reveal={reveal}
        revealKey={props.selection}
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

export default definePane({ manifest, Full, Counters });
