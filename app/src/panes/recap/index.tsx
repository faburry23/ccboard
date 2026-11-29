// Recap (Appendix D; the reference's recap pane, "while you were away"). Tile: the last
// turn's card. Full: one card per turn, newest at the bottom: the prompt, start time and
// duration, commands and failures, files touched with +/−, the last test run, output
// tokens and cost, questions, and the watchers' flags. A click selects the turn.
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

interface TurnCard {
  turn: number;
  prompt: string;
  preview: string;
  start?: string | null;
  duration_ms?: number | null;
  commands: number;
  failed: number;
  errors: number;
  running: number;
  files: Record<string, [number, number]>;
  tests?: string | null;
  tests_ok?: boolean | null;
  questions: number;
  output_tokens: number;
  cost_usd?: number | null;
}
interface Flag {
  turn: number;
  finding_kind: "Danger" | "Secret" | "Claim" | string;
  level: string;
  text: string;
}

/** Files listed on a card before "+N more". */
export const MAX_FILES = 4;
const FLAG_ICON: Record<string, string> = {
  Danger: "☠",
  Secret: "🔑",
  Claim: "?",
};

const manifest: PaneManifest = {
  id: "recap",
  title: "Recap",
  kind: "passive",
  slices: ["turns", "findings", "session"],
  tileThreshold: { w: 420, h: 240 },
  keys: [],
};

export const tokens = (n: number) =>
  n >= 1000 ? `${(n / 1000).toFixed(1)}k` : String(n);

function clock(ts?: string | null): string {
  const t = parseTs(ts);
  if (t == null) return "";
  const d = new Date(t);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

/** A path relative to the project, or with ~ for the home folder. */
function rel(path: string, root: string): string {
  const r = root.replace(/\/+$/, "");
  if (r && path.startsWith(r + "/")) return path.slice(r.length + 1);
  return path.replace(/^\/(Users|home)\/[^/]+/, "~");
}

function Card({
  t,
  flags,
  root,
  selected,
  onSelect,
}: {
  t: TurnCard;
  flags: Flag[];
  root: string;
  selected: boolean;
  onSelect?: () => void;
}) {
  const files = Object.entries(t.files ?? {});
  const bits: JSX.Element[] = [];
  if (t.commands)
    bits.push(
      <span key="c">
        <span className="c-cmd">${t.commands}</span>
        {t.failed ? (
          <span className="status-error"> ✗{t.failed} failed</span>
        ) : null}
      </span>,
    );
  else if (t.errors)
    bits.push(
      <span key="e" className="status-error">
        ✗{t.errors} errors
      </span>,
    );
  if (files.length)
    bits.push(
      <span key="f">
        <span className="c-edit">✎ </span>
        {files.slice(0, MAX_FILES).map(([p, [add, rem]], i) => (
          <span key={p}>
            {i ? ", " : ""}
            {rel(p, root)} <span className="diff-plus">+{add}</span>{" "}
            <span className="diff-minus">−{rem}</span>
          </span>
        ))}
        {files.length > MAX_FILES ? (
          <span className="dim">, +{files.length - MAX_FILES} more</span>
        ) : null}
      </span>,
    );
  if (t.tests)
    bits.push(
      <span key="t" className={t.tests_ok ? "diff-plus" : "status-error"}>
        tests: {t.tests}
      </span>,
    );
  if (t.output_tokens)
    bits.push(
      <span key="o" className="dim">
        {tokens(t.output_tokens)} out
        {t.cost_usd != null && t.cost_usd >= 0.005
          ? ` · ≈$${t.cost_usd.toFixed(2)}`
          : ""}
      </span>,
    );
  if (t.questions)
    bits.push(
      <span key="q" className="status-input">
        ? {t.questions} question{t.questions > 1 ? "s" : ""}
      </span>,
    );
  const edge = t.errors ? " errors" : flags.length ? " flagged" : "";
  return (
    <div
      className={`recap-card${edge}${selected ? " selected" : ""}`}
      data-turn={t.turn}
      onClick={onSelect}
    >
      <div>
        <strong>turn {t.turn}</strong>
        <span className="dim">
          {clock(t.start) ? `  ${clock(t.start)}` : ""}
          {t.duration_ms ? `  ${duration(t.duration_ms)}` : ""}
        </span>
        {t.running ? <span className="c-running"> ◐ working</span> : null}{" "}
        <em>{t.preview}</em>
      </div>
      {bits.length ? (
        <div className="recap-bits">
          {bits.map((b, i) => (
            <span key={i}>
              {i ? <span className="dim"> · </span> : null}
              {b}
            </span>
          ))}
        </div>
      ) : null}
      {flags.map((f, i) => (
        <div
          key={i}
          className={f.level === "Caution" ? "status-input" : "status-error"}
        >
          {FLAG_ICON[f.finding_kind] ?? "!"} {f.text}
        </div>
      ))}
    </div>
  );
}

function useCards() {
  const turns = useEntries<TurnCard>("turns");
  const findings = useEntries<Flag>("findings");
  const root = useBoard((s) => s.session?.cwd ?? "");
  const flags = useMemo(() => {
    const by = new Map<number, Flag[]>();
    for (const f of findings) by.set(f.turn, [...(by.get(f.turn) ?? []), f]);
    return by;
  }, [findings]);
  return { turns, flags, root };
}

function Tile(props: PaneProps) {
  const { turns, flags, root } = useCards();
  const selected = tileTurn(props);
  const last =
    turns.find((t) => t.turn === selected) ?? turns[turns.length - 1];
  if (!last) return <div className="dim">No turns yet</div>;
  return (
    <div className="recap-tile">
      {selected != null ? <TileMark turn={selected} /> : null}
      <Card
        t={last}
        flags={flags.get(last.turn) ?? []}
        root={root}
        selected={false}
        onSelect={() => {
          props.select({ turn: last.turn });
          props.pause();
        }}
      />
    </div>
  );
}

function Full(props: PaneProps) {
  const { turns, flags, root } = useCards();
  const filter = props.filter.toLowerCase();
  const shown = useMemo(
    () =>
      filter
        ? turns.filter((t) =>
            `${t.prompt}\n${Object.keys(t.files ?? {}).join("\n")}`
              .toLowerCase()
              .includes(filter),
          )
        : turns,
    [turns, filter],
  );
  const divider = useNewDivider(shown.length, props.following);
  const { reveal, flash, mine } = useJump(shown, props.selection);
  if (turns.length === 0) return <div className="dim">No turns yet</div>;
  return (
    <div className="recap-full">
      <VirtualList
        items={shown}
        keyOf={(t) => String(t.turn)}
        following={props.following}
        dividerAt={divider}
        reveal={reveal}
        flash={flash}
        onScrollUp={props.pause}
        onBottom={props.follow}
        estimate={64}
        render={(t) => (
          <Card
            t={t}
            flags={flags.get(t.turn) ?? []}
            root={root}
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
