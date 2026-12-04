// Agents (phase 9.4a): every Agent and Task call Claude made, from the calls slice: what
// the subagent was asked (the call's description), running, done or failed, how long, and
// under it the first and last lines of what it reported (Enter shows the rest). A click
// selects the call. The parent log has no per-agent cost or calls (docs/LOG_FORMAT.md:
// subagent lines are not seen in real logs); when subagent lines do arrive, each agent
// says how many calls ran inside it. A background agent (run_in_background) gets its
// call's result at once; it runs until the background slice says its notification came
// (review LEAD-1). A list pane: no tile.
import { useEffect, useMemo, useState } from "react";

import { duration, parseTs } from "../../lib/format";
import { usePaneKey } from "../../lib/paneKeys";
import { useEntries } from "../../lib/slice";
import {
  fullOutput,
  keptOutput,
  useCalls,
  useOldOutputs,
  wholeOutput,
  type Call,
} from "../commands/data";
import { definePane } from "../definePane";
import type { Task } from "../tasks";
import type { PaneManifest, PaneProps } from "../types";

const manifest: PaneManifest = {
  timeline: false,
  id: "agents",
  title: "Agents",
  kind: "passive",
  slices: ["calls", "background"],
  tile: false,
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

/** A background agent's state: its task's, not its call's (the launch answers at once). */
export function stateOfTask(t: Task): AgentState {
  if (t.status === "running") return "running";
  return t.status === "completed" ? "done" : "failed";
}

export interface Agent {
  call: Call;
  state: AgentState;
  /** The background task, when the agent was launched in the background. */
  task?: Task;
  /** Subagent calls seen while it ran (sidechain lines, when the log has them). */
  inside: number;
}

/** The agent calls, with the subagent calls that fall inside each one's run; a
 * background agent's state comes from its task, known by the call's id. */
export function agentsOf(calls: Call[], tasks: Task[] = []): Agent[] {
  const agents = calls.filter((c) => AGENTS.includes(c.name) && !c.sidechain);
  const side = calls.filter((c) => c.sidechain);
  const background = new Map(
    tasks.filter((t) => t.kind === "Agent").map((t) => [t.task_id, t]),
  );
  return agents.map((call) => {
    const task = background.get(call.id);
    const end = task
      ? (task.end_seq ?? Infinity)
      : (call.result_seq ?? Infinity);
    return {
      call,
      task,
      state: task ? stateOfTask(task) : stateOf(call),
      inside: side.filter((s) => s.seq > call.seq && s.seq < end).length,
    };
  });
}

/** What it was asked: the summary without the tool's name. */
const asked = (c: Call) => c.summary.replace(/^(Agent|Task)\s+/, "");

function useAgents(): Agent[] {
  const calls = useCalls();
  const tasks = useEntries<Task>("background");
  return useMemo(() => agentsOf(calls, tasks), [calls, tasks]);
}

/** How long it ran: a background agent's from its task, others from the call. */
function ranFor(a: Agent): number | null {
  if (!a.task) return a.call.duration_ms ?? null;
  const start = parseTs(a.task.started);
  const stop = parseTs(a.task.ended);
  return start != null && stop != null ? Math.max(0, stop - start) : null;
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
  // an agent opened shows its whole report: from the board's events, else read from the
  // log once (review PAN-10: Enter showed the 8 kept lines, which read as all of it)
  const { fetched, fetch: fetchOutput } = useOldOutputs(props.requestHistory);
  useEffect(() => {
    for (const a of agents)
      if (open.has(a.call.id) && !wholeOutput(a.call)) fetchOutput(a.call);
  }, [open, agents, fetchOutput]);
  if (agents.length === 0)
    return <div className="dim">No subagents in this session yet</div>;
  return (
    <div className="agents-full">
      {agents.map((a) => {
        const c = a.call;
        const lines = open.has(c.id)
          ? ((fullOutput(c.id) ?? fetched.get(c.id))?.split("\n") ??
            keptOutput(c))
          : [c.output_head[0], c.output_tail[c.output_tail.length - 1]].filter(
              (l, i, all) => l != null && all.indexOf(l) === i,
            );
        // a background agent's end: the summary its notification wrote
        if (a.task?.summary) lines.push(a.task.summary);
        const ran = ranFor(a);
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
                {a.task ? " · background" : ""}
                {ran != null ? ` · ${duration(ran)}` : ""}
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
            {!open.has(c.id) &&
            c.output_lines > lines.length - (a.task?.summary ? 1 : 0) ? (
              <div className="dim">… Enter for the rest</div>
            ) : null}
          </div>
        );
      })}
    </div>
  );
}

export default definePane({ manifest, Full, Counters });
