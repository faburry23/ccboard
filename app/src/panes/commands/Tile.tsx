// The commands tile (Appendix D): the running command with elapsed time, and the last
// three commands with a status glyph and duration.
import { useEffect, useState } from "react";

import { duration, parseTs } from "../../lib/format";
import { useBoard } from "../../store/store";
import type { PaneProps } from "../types";
import { GLYPH, useCalls } from "./data";

export function Tile(props: PaneProps) {
  void props;
  const calls = useCalls().filter((c) => c.name === "Bash");
  const working = useBoard((s) => s.status?.state === "working");
  const running = [...calls].reverse().find((c) => c.status === "running");
  const done = calls.filter((c) => c !== running).slice(-3);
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
      {running ? (
        <div className="running">
          ◐ {running.summary}
          {ticking ? (
            <span className="dim"> · {duration(now - started)}</span>
          ) : null}
        </div>
      ) : null}
      {done.map((c) => (
        <div key={c.id} className={`status-${c.status}`}>
          {GLYPH[c.status]} {c.summary}{" "}
          <span className="dim">{duration(c.duration_ms)}</span>
        </div>
      ))}
      {calls.length === 0 ? <div className="dim">No commands yet</div> : null}
    </div>
  );
}
