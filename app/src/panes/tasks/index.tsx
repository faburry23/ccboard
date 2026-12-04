// Tasks (Appendix D; the reference's tasks pane): background commands and monitors. At
// any size (additions 9.1): the running ones; finished on d, failed on x; per task its
// state, time, label, command, and the newest event or the summary Claude Code wrote; a
// click selects its turn.
import { useEffect, useMemo, useState } from "react";

import { Marked, useFindCount } from "../../lib/find";
import { duration, parseTs } from "../../lib/format";
import { FLASH_MS } from "../../lib/jump";
import { DEFAULT_KEYS } from "../../lib/keys";
import { useAck } from "../../lib/ack";
import { usePaneKey } from "../../lib/paneKeys";
import { useEntries } from "../../lib/slice";
import { useBoardApi } from "../../shell/context";
import { useBoard } from "../../store/store";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";

export interface Task {
  task_id: string;
  kind: "Bash" | "Monitor" | "Agent" | string;
  label: string;
  command: string;
  output_path: string | null;
  moved: boolean;
  started: string | null;
  turn: number;
  /** The log lines that started and ended it. */
  seq: number;
  end_seq: number | null;
  end_turn: number | null;
  status: string;
  ended: string | null;
  summary: string;
  exit_code: number | null;
  events: number;
  last_event: string;
}

export const EMPTY =
  "No background tasks in this session. They appear when Claude runs a command in the " +
  "background, when a command is moved there after its timeout, or when it starts a monitor.";

const manifest: PaneManifest = {
  timeline: false,
  id: "tasks",
  title: "Tasks",
  kind: "passive",
  slices: ["background", "status"],
  tile: false,
  keys: DEFAULT_KEYS.filter(
    (k) => k.id === "toggle_done" || k.id === "failures_only",
  ),
};

/** running, completed, failed, or stopped (killed, timed out, no end seen). */
export function state(t: Task): "running" | "completed" | "failed" | "stopped" {
  if (t.status === "running") return "running";
  if (t.status === "completed" || t.status === "failed") return t.status;
  return "stopped";
}

const useTasks = () => useEntries<Task>("background");

/** Now, ticking once a second only while Claude works (idle looks idle). */
function useNow(): number {
  const working = useBoard((s) => s.status?.state === "working");
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!working) return;
    setNow(Date.now());
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [working]);
  return now;
}

function elapsed(t: Task, now: number): string {
  const start = parseTs(t.started);
  if (start == null) return "";
  const end = parseTs(t.ended) ?? now;
  return duration(Math.max(0, end - start));
}

function Head({ t, now }: { t: Task; now: number }) {
  const st = state(t);
  return (
    <div>
      {st === "running" ? <span className="c-running">◐ running </span> : null}
      {st === "completed" ? <span className="diff-plus">✓ done </span> : null}
      {st === "failed" ? (
        <span className="status-error">
          ✗ failed{t.exit_code != null ? ` (exit ${t.exit_code})` : ""}{" "}
        </span>
      ) : null}
      {st === "stopped" ? (
        <span className="status-input">■ {t.status || "stopped"} </span>
      ) : null}
      <span className="dim">
        turn {t.turn} · {elapsed(t, now)}{" "}
      </span>
      <strong>
        <Marked text={t.label || t.command.split("\n")[0]} />
      </strong>
      {t.kind === "Monitor" ? <span className="prio"> monitor</span> : null}
      {t.kind === "Agent" ? <span className="prio"> agent</span> : null}
      {t.moved ? (
        <span className="dim">
          {" "}
          moved to background after the 2-min timeout
        </span>
      ) : null}
    </div>
  );
}

function Counters() {
  const tasks = useTasks();
  const { seen } = useAck("tasks");
  const running = tasks.filter((t) => state(t) === "running").length;
  const failed = tasks.filter(
    (t) => state(t) === "failed" && !seen.has(t.task_id),
  ).length;
  if (!running && !failed) return null;
  return (
    <span>
      {running ? <span className="c-running">{running} ◐</span> : null}
      {running && failed ? " " : ""}
      {failed ? <span className="status-error">{failed} ✗</span> : null}
    </span>
  );
}

function Full(props: PaneProps) {
  const tasks = useTasks();
  const now = useNow();
  const [showFinished, setShowFinished] = useState(false);
  const [showFailed, setShowFailed] = useState(false);
  usePaneKey("toggle_done", () => setShowFinished((v) => !v));
  usePaneKey("failures_only", () => setShowFailed((v) => !v));
  // c clears the finished and failed tasks on screen; d shows them again
  const { seen, ack } = useAck("tasks");
  const filter = props.filter.toLowerCase();
  // Enter or a double-click shows a task's output, read again every second while it is
  // open and the pane is on screen (additions.md 6; the reference's tasks pane)
  const api = useBoardApi();
  const outputs = useBoard((s) => s.taskOutput);
  const [open, setOpen] = useState<string | null>(null);
  const [cursor, setCursor] = useState<string | null>(null);
  useEffect(() => {
    if (!open || !props.visible) return;
    const ask = () =>
      api.send({ type: "task_output", sub: "main", task_id: open });
    ask();
    const t = setInterval(ask, 1000);
    return () => clearInterval(t);
  }, [api, open, props.visible]);
  const toggle = (id: string) => {
    setOpen((o) => (o === id ? null : id));
    props.pause();
  };
  usePaneKey("expand", () => {
    const id = cursor ?? tasks[tasks.length - 1]?.task_id;
    if (id) toggle(id);
  });
  // a selection elsewhere (additions 1.3): the task the clicked line started or ended,
  // shown even if d or x hide it; else every task running during that turn. Flashed.
  const sel = props.selection;
  const exact = useMemo(
    () =>
      sel?.seq == null
        ? []
        : tasks
            .filter((t) => t.seq === sel.seq || t.end_seq === sel.seq)
            .map((t) => t.task_id),
    [tasks, sel],
  );
  const during = (t: Task, turn: number) =>
    t.turn <= turn && (t.end_turn == null || t.end_turn >= turn);
  const [flashing, setFlashing] = useState<Set<string>>(new Set());
  useEffect(() => {
    if (!sel || sel.src === "tasks") return;
    const hits = exact.length
      ? exact
      : tasks.filter((t) => during(t, sel.turn)).map((t) => t.task_id);
    setFlashing(new Set(hits));
    if (exact.length)
      document
        .querySelector(`[data-task="${exact[0]}"]`)
        ?.scrollIntoView?.({ block: "nearest" });
    const timer = setTimeout(() => setFlashing(new Set()), FLASH_MS);
    return () => clearTimeout(timer);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sel]);
  const shown = useMemo(
    () =>
      tasks.filter((t) => {
        const st = state(t);
        const cleared = seen.has(t.task_id) && !showFinished;
        const kept =
          exact.includes(t.task_id) ||
          st === "running" ||
          (!cleared && (st === "failed" ? showFailed : showFinished));
        const text =
          `${t.label}\n${t.command}\n${t.summary}\n${t.last_event}`.toLowerCase();
        return kept && (!filter || text.includes(filter));
      }),
    [tasks, showFinished, showFailed, filter, exact, seen],
  );
  // 9.9b: the filter box counts the matches in what each entry shows (this pane does not
  // step through them; review PAN-6): its name, its command's first line, its last event,
  // its summary, and the output lines of the open one
  const findTexts = useMemo(
    () =>
      shown.map((t) =>
        [
          t.label || t.command.split("\n")[0],
          t.command ? t.command.split("\n")[0].slice(0, 200) : "",
          t.last_event,
          t.summary,
          open === t.task_id
            ? (outputs[t.task_id]?.lines.join("\n") ?? "")
            : "",
        ].join("\n"),
      ),
    [shown, open, outputs],
  );
  useFindCount(findTexts, props);
  usePaneKey("ack", () =>
    ack(shown.filter((t) => state(t) !== "running").map((t) => t.task_id)),
  );
  const clearedCount = tasks.filter(
    (t) => state(t) !== "running" && seen.has(t.task_id),
  ).length;
  if (tasks.length === 0) return <div className="dim tasks-empty">{EMPTY}</div>;
  const running = tasks.filter((t) => state(t) === "running").length;
  const failed = tasks.filter((t) => state(t) === "failed").length;
  return (
    <div className="tasks-full">
      <div className="tasks-summary">
        <strong className={running ? "c-running" : "dim"}>
          {running} running
        </strong>
        <span className="dim">
          {" "}
          · {tasks.length - running - failed} finished, d{" "}
          {showFinished ? "hides" : "shows"}
        </span>
        <span className={failed ? "status-error" : "dim"}>
          {" "}
          · {failed} failed
        </span>
        <span className="dim">, x {showFailed ? "hides" : "shows"}</span>
        {clearedCount ? (
          <span className="dim">
            {" "}
            · {clearedCount} cleared (c clears, d shows)
          </span>
        ) : null}
      </div>
      {shown.map((t) => (
        <div
          key={t.task_id}
          className={`task-block state-${state(t)}${props.selection?.turn === t.turn ? " selected" : ""}${flashing.has(t.task_id) ? " flash" : ""}`}
          data-task={t.task_id}
          onClick={() => {
            setCursor(t.task_id);
            props.select({ turn: t.turn, seq: t.seq });
            props.pause();
          }}
          onDoubleClick={() => toggle(t.task_id)}
        >
          <Head t={t} now={now} />
          {t.command ? (
            <div className="dim">
              $ <Marked text={t.command.split("\n")[0].slice(0, 200)} />
            </div>
          ) : null}
          {t.last_event ? (
            <pre className="call-output">
              <Marked text={t.last_event} />
            </pre>
          ) : null}
          {t.summary ? (
            <div className="dim">
              <Marked text={t.summary} />
            </div>
          ) : null}
          {t.events > 1 ? <div className="dim">{t.events} events</div> : null}
          {open === t.task_id ? (
            <div className="task-output">
              {outputs[t.task_id] ? (
                <>
                  <div className="dim">
                    ── last {outputs[t.task_id].lines.length} lines
                    {t.output_path
                      ? ` of ${t.output_path.split("/").pop()}`
                      : ""}{" "}
                    {outputs[t.task_id].note}
                  </div>
                  {outputs[t.task_id].lines.length ? (
                    <pre className="call-output">
                      <Marked text={outputs[t.task_id].lines.join("\n")} />
                    </pre>
                  ) : null}
                </>
              ) : (
                <div className="dim">reading…</div>
              )}
            </div>
          ) : null}
        </div>
      ))}
    </div>
  );
}

export default definePane({ manifest, Full, Counters });
