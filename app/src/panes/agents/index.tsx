// Agents (phase 9.4a): every Agent and Task call Claude made, from the calls slice: what
// the subagent was asked (the call's description), running, done or failed, how long, and
// under it the first and last lines of what it reported (Enter shows the rest). A click
// selects the call. The parent log has no per-agent cost or calls (docs/LOG_FORMAT.md:
// subagent lines are not seen in real logs); when subagent lines do arrive, each agent
// says how many calls ran inside it. A list pane: no tile.
import { useMemo, useState } from "react";

import { duration } from "../../lib/format";
import { DEFAULT_KEYS } from "../../lib/keys";
import { usePaneKey } from "../../lib/paneKeys";
import { useCalls, type Call } from "../commands/data";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";

const manifest: PaneManifest = {
  timeline: false,
  id: "agents",
  title: "Agents",
  kind: "passive",
  slices: ["calls"],
  tile: false,
  keys: DEFAULT_KEYS.filter((k) => k.id === "expand" || k.id === "sync"),
};

const AGENTS = ["Agent", "Task"];

export type AgentState = "running" | "done" | "failed";

export function stateOf(c: Call): AgentState {
  if (c.status === "running" || c.status === "stale") return "running";
  return c.status === "ok" || c.status === "note" ? "done" : "failed";
}

const GLYPHS: Record<AgentState, string> = {
  running: "◐",
  done: "✓",
  failed: "✗",
};

export interface Agent {
  call: Call;
  state: AgentState;
  /** Subagent calls seen while it ran (sidechain lines, when the log has them). */
  inside: number;
}

/** The agent calls, with the subagent calls that fall inside each one's run. */
export function agentsOf(calls: Call[]): Agent[] {
  const agents = calls.filter((c) => AGENTS.includes(c.name) && !c.sidechain);
  const side = calls.filter((c) => c.sidechain);
  return agents.map((call) => {
    const end = call.result_seq ?? Infinity;
    return {
      call,
      state: stateOf(call),
      inside: side.filter((s) => s.seq > call.seq && s.seq < end).length,
    };
  });
}

/** What it was asked: the summary without the tool's name. */
const asked = (c: Call) => c.summary.replace(/^(Agent|Task)\s+/, "");

function useAgents(): Agent[] {
  const calls = useCalls();
  return useMemo(() => agentsOf(calls), [calls]);
}

function Counters() {
  const agents = useAgents();
  if (agents.length === 0) return null;
  const running = agents.filter((a) => a.state === "running").length;
  const done = agents.filter((a) => a.state === "done").length;
  return (
    <span>
      {running} running · {done} done
    </span>
  );
}

function Full(props: PaneProps) {
  const agents = useAgents();
  const [open, setOpen] = useState<Set<string>>(new Set());
  const [cursor, setCursor] = useState<string | null>(null);
  const current =
    agents.find((a) => a.call.id === cursor) ?? agents[agents.length - 1];
  const pick = (a: Agent) => {
    setCursor(a.call.id);
    props.select({ turn: a.call.turn, seq: a.call.seq, call: a.call.id });
  };
  usePaneKey("expand", () => {
    if (!current) return;
    setOpen((s) => {
      const next = new Set(s);
      if (!next.delete(current.call.id)) next.add(current.call.id);
      return next;
    });
  });
  usePaneKey("sync", () => current && pick(current));
  if (agents.length === 0)
    return <div className="dim">No subagents in this session yet</div>;
  return (
    <div className="agents-full">
      {agents.map((a) => {
        const c = a.call;
        const lines = open.has(c.id)
          ? [...c.output_head, ...c.output_tail]
          : [c.output_head[0], c.output_tail[c.output_tail.length - 1]].filter(
              (l, i, all) => l != null && all.indexOf(l) === i,
            );
        return (
          <div
            key={c.id}
            data-agent={c.id}
            className={`agent agent-${a.state}${props.selection?.call === c.id ? " selected" : ""}`}
            onClick={() => pick(a)}
          >
            <div>
              <span className={a.state === "failed" ? "status-error" : ""}>
                {GLYPHS[a.state]} {a.state}
              </span>{" "}
              <strong>{asked(c)}</strong>
              <span className="dim">
                {" "}
                · turn {c.turn}
                {c.duration_ms != null ? ` · ${duration(c.duration_ms)}` : ""}
                {a.inside > 0
                  ? ` · ${a.inside} call${a.inside === 1 ? "" : "s"} inside`
                  : ""}
              </span>
            </div>
            {lines.map((l, i) => (
              <div key={i} className="agent-line dim">
                {l}
              </div>
            ))}
            {!open.has(c.id) && c.output_lines > lines.length ? (
              <div className="dim">… Enter for the rest</div>
            ) : null}
          </div>
        );
      })}
    </div>
  );
}

export default definePane({ manifest, Full, Counters });
