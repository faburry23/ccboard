// Approvals (phase 9.3b): the commands you approved by hand in the last 30 days, most
// often first, each with the allow rule to paste into Claude Code's settings so you are
// not asked again. y copies the selected rule, Y the whole "permissions" block. Asked
// from the server when the pane mounts, when the session changes and when a question or
// prompt was answered, at most once every 5 s. A list pane: no tile.
import { useEffect, useRef, useState } from "react";

import { localDay } from "../../lib/format";
import { DEFAULT_KEYS } from "../../lib/keys";
import { usePaneKey } from "../../lib/paneKeys";
import { useBoardApi } from "../../shell/context";
import { useBoard } from "../../store/store";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";

export interface Approval {
  rule: string;
  example: string;
  count: number;
  /** Seconds since 1970. */
  last: number;
}

/** At most one request this often (ms). */
export const ASK_EVERY = 5000;

const manifest: PaneManifest = {
  timeline: false,
  id: "approvals",
  title: "Approvals",
  kind: "passive",
  slices: ["questions"],
  tile: false,
  keys: DEFAULT_KEYS.filter((k) => k.id === "copy" || k.id === "copy_more"),
};

/** The block to paste into Claude Code's settings.json. */
export function allowBlock(rows: Approval[]): string {
  const rules = rows.map((r) => `      ${JSON.stringify(r.rule)}`).join(",\n");
  return `"permissions": {\n    "allow": [\n${rules}\n    ]\n  }`;
}

/** Ask on mount, on a new session and when the questions slice changes; 5 s apart. */
function useApprovals(visible: boolean): Approval[] | null {
  const api = useBoardApi();
  const reply = useBoard((s) => s.approvals);
  const session = useBoard((s) => s.session?.id ?? null);
  const questions = useBoard((s) => s.slices.questions ?? null);
  const connected = useBoard((s) => s.connection === "open");
  const last = useRef(0);
  const timer = useRef<number | null>(null);
  useEffect(() => {
    if (!visible || !connected) return;
    const ask = () => {
      timer.current = null;
      last.current = Date.now();
      api.send({ type: "approvals", sub: "main", days: 30 });
    };
    const wait = last.current + ASK_EVERY - Date.now();
    if (wait <= 0) ask();
    else if (timer.current == null)
      timer.current = window.setTimeout(ask, wait);
  }, [api, visible, connected, session, questions]);
  useEffect(
    () => () => {
      if (timer.current != null) window.clearTimeout(timer.current);
    },
    [],
  );
  return reply as Approval[] | null;
}

const day = (secs: number) => (secs ? localDay(secs * 1000) : "");

function Full(props: PaneProps) {
  const rows = useApprovals(props.visible);
  const [at, setAt] = useState(0);
  const picked = rows?.[Math.min(at, (rows?.length ?? 1) - 1)];
  usePaneKey("copy", () => picked && props.copy(picked.rule));
  usePaneKey("copy_more", () => rows?.length && props.copy(allowBlock(rows)));
  return (
    <div className="approvals-full">
      {rows == null ? (
        <div className="dim">looking… (needs recording on)</div>
      ) : rows.length === 0 ? (
        <div className="dim">
          No command approved by hand in the last 30 days.
        </div>
      ) : (
        <table className="history-table">
          <thead>
            <tr>
              <th>times</th>
              <th>rule</th>
              <th>last</th>
              <th>for example</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r, i) => (
              <tr
                key={r.rule}
                data-rule={r.rule}
                className={picked === r ? "selected" : ""}
                onClick={() => setAt(i)}
              >
                <td>{r.count}×</td>
                <td>
                  <code>{r.rule}</code>
                </td>
                <td>{day(r.last)}</td>
                <td className="prompt-cell">{r.example.slice(0, 80)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      <div className="dim approvals-note">
        y copies the rule, Y every rule as a "permissions" block for Claude
        Code&apos;s settings.json. Only sessions ccboard was watching are
        counted.
      </div>
    </div>
  );
}

export default definePane({ manifest, Full });
