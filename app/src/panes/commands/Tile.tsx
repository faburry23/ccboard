// The commands tile (Appendix D): the running command with elapsed time, and the last
// three commands with a status glyph and duration. A selected turn: that turn's
// commands (additions 1.4). A click on a command selects it.
import { useEffect, useState } from "react";

import { duration, parseTs } from "../../lib/format";
import { TileMark, tileTurn } from "../../lib/tileTurn";
import { useBoard } from "../../store/store";
import type { PaneProps } from "../types";
import { GLYPH, useCalls, type Call } from "./data";

export function Tile(props: PaneProps) {
  const turn = tileTurn(props);
  const all = useCalls().filter((c) => c.name === "Bash");
  const calls = turn == null ? all : all.filter((c) => c.turn === turn);
  const working = useBoard((s) => s.status?.state === "working");
  const running =
    turn == null
      ? [...calls].reverse().find((c) => c.status === "running")
      : undefined;
  const done = calls
    .filter((c) => c !== running)
    .slice(turn == null ? -3 : 0, turn == null ? undefined : 4);
  const pick = (c: Call) => () => {
    props.select({ turn: c.turn, seq: c.seq, call: c.id });
    props.pause();
  };
  const started = parseTs(running?.ts);
  const ticking = working && started != null;
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!ticking) return; // idle looks idle: no timer
    setNow(Date.now());
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [ticking]);
  return (
    <div className="commands-tile">
      {turn != null ? <TileMark turn={turn} /> : null}
      {running ? (
        <div className="running" onClick={pick(running)}>
          ◐ {running.summary}
          {ticking ? (
            <span className="dim"> · {duration(now - started)}</span>
          ) : null}
        </div>
      ) : null}
      {done.map((c) => (
        <div key={c.id} className={`status-${c.status}`} onClick={pick(c)}>
          {GLYPH[c.status]} {c.summary}{" "}
          <span className="dim">{duration(c.duration_ms)}</span>
        </div>
      ))}
      {calls.length === 0 ? (
        <div className="dim">
          {turn == null ? "No commands yet" : "No commands in this turn"}
        </div>
      ) : null}
    </div>
  );
}
