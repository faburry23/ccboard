// Errors (Appendix D; the reference's errors pane): everything that needed or needs the
// user, in one place. At any size (additions 9.1): the "log format" drift entry, then
// one block per problem under a bar per turn (three detail lines, Enter or a double-
// click for all); a click selects the turn.
import { useCallback, useMemo, useState } from "react";

import { useAck } from "../../lib/ack";
import {
  holds,
  Marked,
  MatchCount,
  occurrences,
  previewWith,
  useFind,
  useNeedle,
} from "../../lib/find";
import { DEFAULT_KEYS, hint } from "../../lib/keys";
import { useNewDivider } from "../../lib/follow";
import { usePaneKey } from "../../lib/paneKeys";
import { currentOf, useJump } from "../../lib/jump";
import { OlderNote, useDropped, useTooOld } from "../../lib/older";
import { useEntries, useRest } from "../../lib/slice";
import { VirtualList } from "../../lib/VirtualList";
import { entries as entriesOf } from "../../store/slices";
import { useBoard, type BoardState } from "../../store/store";
import { useUi } from "../../store/ui";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";

export interface ErrorEntry {
  /** Its number in the session: the key (entries can share a log line). */
  id: number;
  kind: string;
  turn: number;
  seq: number;
  title: string;
  detail: string;
  call_id: string | null;
}
/** The slice's fields beside its entries (a keyed list since review.md B.3). */
interface ErrorsRest {
  drift?: string;
  /** What is wrong with the user's rules.toml, empty when nothing is (step 6.1). */
  rules?: string;
  /** Entries dropped to stay under 5,000 (additions.md 9.2). */
  dropped?: number;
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
  loop: ["↻ loop", true],
};
const label = (kind: string) => KINDS[kind]?.[0] ?? kind;
/** The groups of the list, worst first (the owner, 2026-12-01); inside, by log order. */
export const GROUP_ORDER = [
  "danger",
  "secret",
  "failed",
  "denied",
  "tool-error",
  "api-error",
  "caution",
  "claim",
  "loop",
  "interrupted",
  "compacted",
  "format",
];
const rank = (kind: string) => {
  const i = GROUP_ORDER.indexOf(kind);
  return i < 0 ? GROUP_ORDER.length : i;
};
const quiet = (kind: string) => KINDS[kind]?.[1] ?? false;

/** The block for docs/LOG_FORMAT.md (PLAN 16: survey, document, add a fixture). */
export function driftMarkdown(
  counts: Record<string, number>,
  shapes: Record<string, string[]>,
): string {
  const kinds = Object.keys(shapes).sort();
  return kinds
    .map((k) => {
      const n = counts[k] ?? 0;
      const body = shapes[k].map((s) => "```\n" + s + "\n```").join("\n\n");
      return `#### \`${k}\` (seen ${n} time${n === 1 ? "" : "s"}; keys and types only)\n\n${body}`;
    })
    .join("\n\n");
}

export const DRIFT_HINT =
  "A Claude Code update may have changed the log; run " +
  "`CCBOARD_REAL_LOGS=1 cargo test -p ccboard-core --test real_logs`.";
const DETAIL_LINES = 3;

const manifest: PaneManifest = {
  id: "errors",
  title: "Errors",
  kind: "passive",
  slices: ["errors"],
  tile: false,
  keys: DEFAULT_KEYS.filter(
    (k) =>
      k.id === "expand" ||
      k.id === "sync" ||
      k.id === "find_next" ||
      k.id === "find_prev",
  ),
};

const useErrors = () => useEntries<ErrorEntry>("errors");

/** Entries per kind, in the order the kinds first appear. */
export function countKinds(entries: ErrorEntry[]): Record<string, number> {
  const out: Record<string, number> = {};
  for (const e of entries) out[e.kind] = (out[e.kind] ?? 0) + 1;
  return out;
}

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

/** What is new: the entries not cleared with c. */
function useUnseen(): ErrorEntry[] {
  const all = useErrors();
  const { seen } = useAck("errors");
  return useMemo(() => all.filter((x) => !seen.has(String(x.id))), [all, seen]);
}

function Counters() {
  const n = useUnseen().length;
  return n ? <span className="status-error">{n}</span> : null;
}

/** The title as an entry's header draws it: one line, 160 characters at most. */
const titleOf = (e: ErrorEntry): string =>
  e.title.split(/\s+/).join(" ").slice(0, 160);

/** What an entry draws once open, which the find counter counts (9.9b; review PAN-6):
 * its title and its detail. The kind is a label, never marked. */
export const drawnText = (e: ErrorEntry): string =>
  `${titleOf(e)}\n${e.detail.trim()}`;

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
  const needle = useNeedle();
  const lines = e.detail.trim() ? e.detail.trim().split("\n") : [];
  let shown = open ? lines : lines.slice(0, DETAIL_LINES);
  // 9.9a: collapsed, with no match in what shows, the first matching line is shown
  let count = 0;
  if (!open && needle && !holds(titleOf(e), needle)) {
    const p = previewWith(shown, lines.slice(DETAIL_LINES), needle);
    if (p.swapped) {
      shown = p.lines;
      count = occurrences(drawnText(e), needle).length;
    }
  }
  return (
    <div
      className={`error-block${quiet(e.kind) ? " quiet" : ""}${selected ? " selected" : ""}`}
      data-seq={e.seq}
      data-error={e.id}
      onClick={onSelect}
      onDoubleClick={onToggle}
    >
      <div>
        <span className={quiet(e.kind) ? "status-input" : "status-error"}>
          {label(e.kind)}
        </span>
        <span className="dim"> turn {e.turn} </span>
        <strong>
          <Marked text={titleOf(e)} />
        </strong>
        <MatchCount n={count} />
      </div>
      {shown.length ? (
        <pre className={`error-detail${quiet(e.kind) ? " dim" : ""}`}>
          <Marked text={shown.join("\n")} />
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
  const entries = useErrors();
  const e = useRest("errors") as ErrorsRest;
  const dropped = useDropped("errors");
  useTooOld(entries, dropped, props.selection, props.visible);
  // c clears what is on screen; d shows the cleared ones again (the owner, 2026-12-01:
  // at turn 60 an error from turn 4 means nothing; a clean pane means "nothing new")
  const { seen, ack } = useAck("errors");
  const [showSeen, setShowSeen] = useState(false);
  const unseen = useMemo(
    () => entries.filter((x) => !seen.has(String(x.id))),
    [entries, seen],
  );
  const counts = useMemo(() => countKinds(unseen), [unseen]);
  const keys = useUi((s) => s.keys);
  const [open, setOpen] = useState<Map<number, boolean>>(new Map());
  const skipped = useBoard((s) => s.skipped);
  const shapes = useBoard((s) => s.skippedShapes);
  const [shapesOpen, setShapesOpen] = useState(false);
  const [cursor, setCursor] = useState<number | null>(null);
  const filter = props.filter.toLowerCase();
  // grouped by kind, worst first; inside a group in log order (by seq, then by number)
  const shown = useMemo(() => {
    const base = showSeen ? entries : unseen;
    const list = filter
      ? base.filter((x) =>
          `${x.kind}\n${x.title}\n${x.detail}`.toLowerCase().includes(filter),
        )
      : base;
    return [...list].sort(
      (a, b) => rank(a.kind) - rank(b.kind) || a.seq - b.seq || a.id - b.id,
    );
  }, [entries, unseen, showSeen, filter]);
  const cleared = entries.length - unseen.length;
  usePaneKey("toggle_done", () => setShowSeen((v) => !v));
  usePaneKey("ack", () => ack(shown.map((x) => String(x.id))));
  const divider = useNewDivider(shown.length, props.following);
  const { reveal, flash, mine } = useJump(shown, props.selection);
  // 9.9b: the filter's matches in turn
  const find = useFind({
    shown,
    keyOf: (x) => String(x.id),
    textOf: drawnText,
    rowOf: (id) => `[data-error="${id}"]`,
    expand: (x) => setOpen((m) => new Map(m).set(x.id, true)),
    props,
  });
  const current =
    find.item ??
    currentOf(
      shown,
      reveal,
      shown.find((x) => x.id === cursor),
    );
  const [goto, setGoto] = useState<number | null>(null);
  const stepEntry = (by: number) => {
    const i = current ? shown.indexOf(current) : -1;
    const x = shown[Math.min(Math.max(0, i + by), shown.length - 1)];
    if (!x) return;
    setCursor(x.id);
    const sel = { turn: x.turn, call: x.call_id, seq: x.seq };
    mine(sel);
    props.select(sel);
    props.pause();
    setGoto(shown.indexOf(x));
  };
  usePaneKey("next_entry", () => stepEntry(1));
  usePaneKey("prev_entry", () => stepEntry(-1));
  const toggle = useCallback(
    (x: ErrorEntry) => {
      setOpen((m) => new Map(m).set(x.id, !m.get(x.id)));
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
    <div className="errors-full" ref={find.root}>
      <div className="errors-head">
        <Counts counts={counts} />
        {cleared ? (
          <span className="dim">
            {" "}
            · {cleared} cleared, {hint("toggle_done", keys)}{" "}
            {showSeen ? "hides" : "shows"}
          </span>
        ) : null}
        {unseen.length ? (
          <span className="dim"> · {hint("ack", keys)} clears</span>
        ) : null}
      </div>
      <OlderNote dropped={dropped} />
      {e?.drift ? (
        <div className="format-note">
          <span className="status-input">⚠ log format</span> {e.drift}.{" "}
          {DRIFT_HINT}
          {Object.keys(shapes).length ? (
            <>
              {" "}
              <button
                type="button"
                aria-expanded={shapesOpen}
                onClick={() => setShapesOpen((v) => !v)}
              >
                {shapesOpen ? "hide shapes" : "shapes"}
              </button>{" "}
              <button
                type="button"
                onClick={() => props.copy(driftMarkdown(skipped, shapes))}
              >
                copy for docs/LOG_FORMAT.md
              </button>
              {shapesOpen ? (
                <div className="drift-shapes">
                  {Object.entries(shapes).map(([k, list]) => (
                    <div key={k}>
                      <code>{k}</code>
                      {list.map((s, i) => (
                        <pre key={i}>{s}</pre>
                      ))}
                    </div>
                  ))}
                </div>
              ) : null}
            </>
          ) : null}
        </div>
      ) : null}
      {e?.rules ? (
        <div className="format-note">
          <span className="status-input">⚠ your rules</span> {e.rules}. Your own
          risk rules are off until the file is fixed; the built-in ones still
          run.
        </div>
      ) : null}
      <VirtualList
        items={shown}
        keyOf={(x) => String(x.id)}
        following={props.following}
        dividerAt={divider}
        reveal={find.reveal ?? reveal ?? goto}
        revealKey={props.selection}
        revealAlign={find.reveal == null && reveal != null ? "start" : "auto"}
        flash={flash}
        onScrollUp={props.pause}
        onBottom={props.follow}
        estimate={60}
        render={(x, i) => (
          <>
            {i === 0 || shown[i - 1].kind !== x.kind ? (
              <div className="error-group" data-group={x.kind}>
                <strong>
                  {label(x.kind)} ·{" "}
                  {shown.filter((y) => y.kind === x.kind).length}
                </strong>
              </div>
            ) : null}
            <Block
              e={x}
              open={!!open.get(x.id)}
              selected={props.selection?.turn === x.turn}
              onToggle={() => toggle(x)}
              onSelect={() => {
                setCursor(x.id);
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
  return entriesOf<ErrorEntry>(s.slices.errors ?? null).some(
    (x) => x.kind === "danger" || x.kind === "secret",
  );
}

export default definePane({ manifest, Full, Counters, alert });
