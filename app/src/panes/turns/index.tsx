// Turns (Appendix D; the reference's turns pane). At any size (additions 9.1): one line
// per turn (number, bookmark star, start time, counts, duration, prompt); a click
// selects the turn in every pane.
import { useMemo, useState } from "react";

import { Marked, useFind } from "../../lib/find";
import { duration, parseTs } from "../../lib/format";
import { useNewDivider } from "../../lib/follow";
import { useJump } from "../../lib/jump";
import { usePaneKey } from "../../lib/paneKeys";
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
  tile: false,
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

const previewOf = (t: Turn): string => t.preview;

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
      <em>
        <Marked text={t.preview} />
      </em>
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
  // the divider stays until it has scrolled off the top (additions 4; BRD-11)
  const [top, setTop] = useState(0);
  const divider = useNewDivider(shown.length, props.following, top);
  const { reveal, flash, mine } = useJump(shown, props.selection);
  // ↑ ↓: the next or previous turn, selected like a click and kept in view
  const [goto, setGoto] = useState<number | null>(null);
  const stepEntry = (by: number) => {
    const at = props.selection?.turn;
    const i = shown.findIndex((t) => t.turn === at);
    const from = i < 0 ? shown.length : i;
    const t = shown[Math.min(Math.max(0, from + by), shown.length - 1)];
    if (!t) return;
    const sel = { turn: t.turn };
    mine(sel);
    props.select(sel);
    props.pause();
    setGoto(shown.indexOf(t));
  };
  usePaneKey("next_entry", () => stepEntry(1));
  usePaneKey("prev_entry", () => stepEntry(-1));
  // 9.9b: the filter's matches in turn, in the previews the lines draw (review PAN-6;
  // the filter tests the whole prompt, so a line can pass with nothing marked)
  const find = useFind({
    shown,
    keyOf: (t) => String(t.turn),
    textOf: previewOf,
    rowOf: (turn) => `.turn-line[data-turn="${turn}"]`,
    props,
  });
  if (turns.length === 0) return <div className="dim">No turns yet</div>;
  return (
    <div className="turns-full" ref={find.root}>
      <VirtualList
        items={shown}
        keyOf={(t) => String(t.turn)}
        following={props.following}
        dividerAt={divider}
        onTop={setTop}
        reveal={find.reveal ?? reveal ?? goto}
        revealKey={props.selection}
        revealAlign={find.reveal == null && reveal != null ? "start" : "auto"}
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

export default definePane({ manifest, Full });
