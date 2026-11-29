// Timeline (Appendix D; the reference's timeline pane): where each turn's time went.
// Tile: the current turn's bar. Full: the totals (Claude, you, turns, time per kind) and
// one bar per turn, scaled to the longest: Claude thinking and writing, tools by kind,
// then the gap until your next prompt; a click selects the turn.
import { useMemo } from "react";

import { duration } from "../../lib/format";
import { useNewDivider } from "../../lib/follow";
import { useJump } from "../../lib/jump";
import { TileMark, tileTurn } from "../../lib/tileTurn";
import { useEntries } from "../../lib/slice";
import { VirtualList } from "../../lib/VirtualList";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";

export interface TurnTiming {
  turn: number;
  start_ms: number;
  end_ms: number;
  by_kind: Record<string, number>;
  waiting_ms: number;
}

/** The kinds in bar order. */
export const KINDS = ["model", "bash", "edit", "read", "web", "other"] as const;

const manifest: PaneManifest = {
  id: "timeline",
  title: "Timeline",
  kind: "passive",
  slices: ["timing", "turns"],
  tileThreshold: { w: 380, h: 160 },
  keys: [],
};

const useTiming = () => useEntries<TurnTiming>("timing");
const span = (t: TurnTiming) => Math.max(0, t.end_ms - t.start_ms);

/** One turn's bar, `scale` ms filling the width. */
function Bar({ t, scale }: { t: TurnTiming; scale: number }) {
  const total = KINDS.reduce((n, k) => n + (t.by_kind[k] ?? 0), 0) || 1;
  const work = (span(t) / scale) * 100;
  const wait = Math.min(100 - work, (t.waiting_ms / scale) * 100);
  return (
    <span
      className="tl-bar"
      title={`${duration(span(t))} working, ${duration(t.waiting_ms)} waiting`}
    >
      {KINDS.map((k) =>
        t.by_kind[k] ? (
          <span
            key={k}
            className={`tl-seg tl-${k}`}
            style={{
              width: `${Math.max(0.5, ((t.by_kind[k] ?? 0) / total) * work)}%`,
            }}
          />
        ) : null,
      )}
      {wait > 0 ? (
        <span className="tl-seg tl-wait" style={{ width: `${wait}%` }} />
      ) : null}
    </span>
  );
}

function Tile(props: PaneProps) {
  const timing = useTiming();
  const selected = tileTurn(props);
  const cur =
    timing.find((t) => t.turn === selected) ?? timing[timing.length - 1];
  if (!cur) return <div className="dim">No turns yet</div>;
  return (
    <div
      className="timeline-tile"
      onClick={() => {
        props.select({ turn: cur.turn });
        props.pause();
      }}
    >
      {selected != null ? <TileMark turn={selected} /> : null}
      <div>
        <strong>turn {cur.turn}</strong>{" "}
        <span className="dim">{duration(span(cur))}</span>
      </div>
      <Bar t={cur} scale={Math.max(span(cur) + cur.waiting_ms, 1)} />
      <Legend t={[cur]} />
    </div>
  );
}

/** Time per kind over `t`, as the legend under the bars. */
function Legend({ t }: { t: TurnTiming[] }) {
  const sums: Record<string, number> = {};
  for (const x of t)
    for (const k of KINDS) sums[k] = (sums[k] ?? 0) + (x.by_kind[k] ?? 0);
  return (
    <div className="tl-legend">
      {KINDS.filter((k) => sums[k]).map((k) => (
        <span key={k}>
          <span className={`tl-key tl-${k}`} /> {k} {duration(sums[k])}{" "}
        </span>
      ))}
      <span>
        <span className="tl-key tl-wait" /> waiting for you
      </span>
    </div>
  );
}

function Full(props: PaneProps) {
  const timing = useTiming();
  const turns = useEntries<{ turn: number; preview: string }>("turns");
  const preview = useMemo(
    () => new Map(turns.map((t) => [t.turn, t.preview])),
    [turns],
  );
  const scale = Math.max(1, ...timing.map(span));
  const divider = useNewDivider(timing.length, props.following);
  const { reveal, flash, mine } = useJump(timing, props.selection);
  if (timing.length === 0) return <div className="dim">No turns yet</div>;
  const work = timing.reduce((n, t) => n + span(t), 0);
  const wait = timing.reduce((n, t) => n + t.waiting_ms, 0);
  return (
    <div className="timeline-full">
      <div className="tl-head">
        <strong>claude {duration(work)}</strong>
        <span className="dim">
          {" "}
          · you {duration(wait)} · {timing.length} turns
        </span>
        <Legend t={timing} />
      </div>
      <VirtualList
        items={timing}
        keyOf={(t) => String(t.turn)}
        following={props.following}
        dividerAt={divider}
        reveal={reveal}
        flash={flash}
        onScrollUp={props.pause}
        onBottom={props.follow}
        estimate={22}
        render={(t) => (
          <div
            className={`tl-row${props.selection?.turn === t.turn ? " selected" : ""}`}
            data-turn={t.turn}
            onClick={() => {
              const sel = { turn: t.turn };
              mine(sel);
              props.select(sel);
              props.pause();
            }}
          >
            <strong className="tl-n">{t.turn}</strong>
            <span className="dim tl-d">{duration(span(t))}</span>
            <Bar t={t} scale={scale} />
            <em className="dim tl-p">{preview.get(t.turn) ?? ""}</em>
          </div>
        )}
      />
    </div>
  );
}

export default definePane({ manifest, Tile, Full });
