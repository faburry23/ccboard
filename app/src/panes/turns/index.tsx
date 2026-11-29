// Turns (Appendix D; the reference's turns pane). Tile: the current turn's number and
// duration, its counts `$ ✎ ✗`, the last three turns one line each. Full: one line per
// turn (number, bookmark star, start time, counts, duration, prompt); a click selects
// the turn in every pane.
import { useMemo } from "react";

import { duration, parseTs } from "../../lib/format";
import { useNewDivider } from "../../lib/follow";
import { useJump } from "../../lib/jump";
import { TileMark, tileTurn } from "../../lib/tileTurn";
import { useEntries } from "../../lib/slice";
import { VirtualList } from "../../lib/VirtualList";
import { useBoard } from "../../store/store";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";

export interface Turn {
  turn: number;
  prompt: string;
  preview: string;
  start?: string | null;
  end?: string | null;
  duration_ms?: number | null;
  commands: number;
  failed: number;
  edits: number;
  tools: number;
  errors: number;
  running: number;
}

const manifest: PaneManifest = {
  id: "turns",
  title: "Turns",
  kind: "passive",
  slices: ["turns"],
  tileThreshold: { w: 360, h: 220 },
  keys: [],
};

const useTurns = () => useEntries<Turn>("turns");

/** "$5 ✎2 •1 ✗2 ◐": the turn's counts, each only when non-zero. */
export function counts(t: Turn): { text: string; cls: string }[] {
  return [
    t.commands ? { text: `$${t.commands}`, cls: "c-cmd" } : null,
    t.edits ? { text: `✎${t.edits}`, cls: "c-edit" } : null,
    t.tools ? { text: `•${t.tools}`, cls: "dim" } : null,
    t.errors ? { text: `✗${t.errors}`, cls: "status-error" } : null,
    t.running ? { text: "◐", cls: "c-running" } : null,
  ].filter((x): x is { text: string; cls: string } => x != null);
}

/** Local "HH:MM" of a log time. */
function clock(ts?: string | null): string {
  const t = parseTs(ts);
  if (t == null) return "     ";
  const d = new Date(t);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

function Line({
  t,
  marked,
  selected,
  onSelect,
}: {
  t: Turn;
  marked: boolean;
  selected: boolean;
  onSelect?: () => void;
}) {
  return (
    <div
      className={`turn-line${selected ? " selected" : ""}`}
      data-turn={t.turn}
      onClick={onSelect}
    >
      <strong>{String(t.turn).padStart(3)}</strong>
      <span className="star">{marked ? "★" : " "}</span>
      <span className="dim">{clock(t.start)} </span>
      {counts(t).map((c) => (
        <span key={c.text} className={c.cls}>
          {c.text}{" "}
        </span>
      ))}
      {t.duration_ms ? (
        <span className="dim">{duration(t.duration_ms)} </span>
      ) : null}
      <em>{t.preview}</em>
    </div>
  );
}

function Tile(props: PaneProps) {
  const turns = useTurns();
  const marks = useBoard((s) => s.marks);
  const selected = tileTurn(props);
  if (turns.length === 0) return <div className="dim">No turns yet</div>;
  const at = turns.findIndex((t) => t.turn === selected);
  const i = at >= 0 ? at : turns.length - 1;
  const cur = turns[i];
  const pick = (t: Turn) => () => {
    props.select({ turn: t.turn });
    props.pause();
  };
  return (
    <div className="turns-tile">
      {selected != null ? <TileMark turn={selected} /> : null}
      <div className="turn-now" onClick={pick(cur)}>
        <strong>turn {cur.turn}</strong>
        {cur.duration_ms ? (
          <span className="dim"> · {duration(cur.duration_ms)}</span>
        ) : null}{" "}
        {counts(cur).map((c) => (
          <span key={c.text} className={c.cls}>
            {c.text}{" "}
          </span>
        ))}
      </div>
      {turns.slice(Math.max(0, i - 3), i).map((t) => (
        <Line
          key={t.turn}
          t={t}
          onSelect={pick(t)}
          marked={marks.includes(t.turn)}
          selected={false}
        />
      ))}
    </div>
  );
}

function Full(props: PaneProps) {
  const turns = useTurns();
  const marks = useBoard((s) => s.marks);
  const filter = props.filter.toLowerCase();
  const shown = useMemo(
    () =>
      filter
        ? turns.filter((t) => t.prompt.toLowerCase().includes(filter))
        : turns,
    [turns, filter],
  );
  const divider = useNewDivider(shown.length, props.following);
  const { reveal, flash, mine } = useJump(shown, props.selection);
  if (turns.length === 0) return <div className="dim">No turns yet</div>;
  return (
    <div className="turns-full">
      <VirtualList
        items={shown}
        keyOf={(t) => String(t.turn)}
        following={props.following}
        dividerAt={divider}
        reveal={reveal}
        flash={flash}
        onScrollUp={props.pause}
        onBottom={props.follow}
        estimate={22}
        render={(t) => (
          <Line
            t={t}
            marked={marks.includes(t.turn)}
            selected={props.selection?.turn === t.turn}
            onSelect={() => {
              const sel = { turn: t.turn };
              mine(sel);
              props.select(sel);
              props.pause();
            }}
          />
        )}
      />
    </div>
  );
}

export default definePane({ manifest, Tile, Full });
