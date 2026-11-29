// Errors (Appendix D; the reference's errors pane): everything that needed or needs the
// user, in one place. Tile: counts by kind and the newest one on a line. Full: the
// "log format" drift entry, then one block per problem under a bar per turn (three
// detail lines, Enter or a double-click for all); a click selects the turn.
import { useCallback, useMemo, useState } from "react";

import { DEFAULT_KEYS } from "../../lib/keys";
import { useNewDivider } from "../../lib/follow";
import { usePaneKey } from "../../lib/paneKeys";
import { useJump } from "../../lib/jump";
import { useWhole } from "../../lib/slice";
import { VirtualList } from "../../lib/VirtualList";
import type { BoardState } from "../../store/store";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";

export interface ErrorEntry {
  kind: string;
  turn: number;
  seq: number;
  title: string;
  detail: string;
  call_id: string | null;
}
interface Errors {
  entries: ErrorEntry[];
  counts: Record<string, number>;
  drift: string;
}

/** The label of each kind, and whether it is quiet (amber) rather than red. */
export const KINDS: Record<string, [string, boolean]> = {
  denied: ["⊘ denied", false],
  failed: ["✗ failed", false],
  "tool-error": ["✗ tool error", false],
  "api-error": ["⚠ API error", false],
  interrupted: ["■ interrupted", true],
  compacted: ["⟲ compacted", true],
  format: ["⚠ log format", true],
  danger: ["☠ danger", false],
  caution: ["⚠ caution", true],
  secret: ["🔑 secret", false],
  claim: ["? unverified", true],
};
const label = (kind: string) => KINDS[kind]?.[0] ?? kind;
const quiet = (kind: string) => KINDS[kind]?.[1] ?? false;

export const DRIFT_HINT =
  "A Claude Code update may have changed the log; run " +
  "`CCBOARD_REAL_LOGS=1 cargo test -p ccboard-core --test real_logs`.";
const DETAIL_LINES = 3;

const manifest: PaneManifest = {
  id: "errors",
  title: "Errors",
  kind: "passive",
  slices: ["errors"],
  tileThreshold: { w: 380, h: 220 },
  keys: DEFAULT_KEYS.filter((k) => k.id === "expand" || k.id === "sync"),
};

const EMPTY: ErrorEntry[] = [];
const useErrors = () => useWhole<Errors>("errors");

function Counts({ counts }: { counts: Record<string, number> }) {
  const kinds = Object.entries(counts).filter(([, n]) => n > 0);
  if (kinds.length === 0)
    return <span className="dim">no problems so far</span>;
  return (
    <span>
      {kinds.map(([k, n], i) => (
        <span key={k} className={quiet(k) ? "status-input" : "status-error"}>
          {i ? " · " : ""}
          {label(k)} {n}
        </span>
      ))}
    </span>
  );
}

function Counters() {
  const e = useErrors();
  const n = (e?.entries ?? EMPTY).length;
  return n ? <span className="status-error">{n}</span> : null;
}

function Tile() {
  const e = useErrors();
  const entries = e?.entries ?? EMPTY;
  const newest = entries[entries.length - 1];
  return (
    <div className="errors-tile">
      <div>
        <Counts counts={e?.counts ?? {}} />
      </div>
      {e?.drift ? (
        <div className="status-input">⚠ log format · {e.drift}</div>
      ) : null}
      {newest ? (
        <div className="errors-newest">
          {label(newest.kind)} <span className="dim">turn {newest.turn}</span>{" "}
          {newest.title.split(/\s+/).join(" ").slice(0, 160)}
        </div>
      ) : null}
    </div>
  );
}

function Block({
  e,
  open,
  selected,
  onSelect,
  onToggle,
}: {
  e: ErrorEntry;
  open: boolean;
  selected: boolean;
  onSelect(): void;
  onToggle(): void;
}) {
  const lines = e.detail.trim() ? e.detail.trim().split("\n") : [];
  const shown = open ? lines : lines.slice(0, DETAIL_LINES);
  return (
    <div
      className={`error-block${quiet(e.kind) ? " quiet" : ""}${selected ? " selected" : ""}`}
      data-seq={e.seq}
      onClick={onSelect}
      onDoubleClick={onToggle}
    >
      <div>
        <span className={quiet(e.kind) ? "status-input" : "status-error"}>
          {label(e.kind)}
        </span>
        <span className="dim"> turn {e.turn} </span>
        <strong>{e.title.split(/\s+/).join(" ").slice(0, 160)}</strong>
      </div>
      {shown.length ? (
        <pre className={`error-detail${quiet(e.kind) ? " dim" : ""}`}>
          {shown.join("\n")}
        </pre>
      ) : null}
      {!open && lines.length > DETAIL_LINES ? (
        <div className="dim">
          … {lines.length - DETAIL_LINES} more lines · Enter
        </div>
      ) : null}
    </div>
  );
}

function Full(props: PaneProps) {
  const e = useErrors();
  const entries = e?.entries ?? EMPTY;
  const [open, setOpen] = useState<Map<number, boolean>>(new Map());
  const [cursor, setCursor] = useState<number | null>(null);
  const filter = props.filter.toLowerCase();
  const shown = useMemo(
    () =>
      filter
        ? entries.filter((x) =>
            `${x.kind}\n${x.title}\n${x.detail}`.toLowerCase().includes(filter),
          )
        : entries,
    [entries, filter],
  );
  const divider = useNewDivider(shown.length, props.following);
  const { reveal, flash, mine } = useJump(shown, props.selection);
  const current =
    shown.find((x) => x.seq === cursor) ?? shown[shown.length - 1];
  const toggle = useCallback(
    (x: ErrorEntry) => {
      setOpen((m) => new Map(m).set(x.seq, !m.get(x.seq)));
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
  usePaneKey(
    "copy",
    () => current && props.copy(`${current.title}\n${current.detail}`),
  );
  return (
    <div className="errors-full">
      <div className="errors-head">
        <Counts counts={e?.counts ?? {}} />
      </div>
      {e?.drift ? (
        <div className="format-note">
          <span className="status-input">⚠ log format</span> {e.drift}.{" "}
          {DRIFT_HINT}
        </div>
      ) : null}
      <VirtualList
        items={shown}
        keyOf={(x) => `${x.seq}:${x.kind}:${x.title}`}
        following={props.following}
        dividerAt={divider}
        reveal={reveal}
        flash={flash}
        onScrollUp={props.pause}
        onBottom={props.follow}
        estimate={60}
        render={(x, i) => (
          <>
            {i === 0 || shown[i - 1].turn !== x.turn ? (
              <div className="turn-bar">
                <strong>turn {x.turn}</strong>
              </div>
            ) : null}
            <Block
              e={x}
              open={!!open.get(x.seq)}
              selected={props.selection?.turn === x.turn}
              onToggle={() => toggle(x)}
              onSelect={() => {
                setCursor(x.seq);
                const sel = { turn: x.turn, call: x.call_id, seq: x.seq };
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

/** Red edge: a dangerous command or a secret is on the list. */
function alert(s: BoardState): boolean {
  const e = s.slices.errors as Errors | null | undefined;
  return (e?.entries ?? EMPTY).some(
    (x) => x.kind === "danger" || x.kind === "secret",
  );
}

export default definePane({ manifest, Tile, Full, Counters, alert });
