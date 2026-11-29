// To-dos (Appendix D; the reference's todos pane). Tile: done/total as a bar and the
// item in progress. Full: the checklist (finished items on d), by priority or by number
// (o), the turn each item last changed in; a click selects that turn.
import { useEffect, useMemo, useState } from "react";

import { FLASH_MS } from "../../lib/jump";
import { DEFAULT_KEYS } from "../../lib/keys";
import { usePaneKey } from "../../lib/paneKeys";
import { useWhole } from "../../lib/slice";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";

export interface TodoItem {
  id: string | null;
  subject: string;
  status: "pending" | "in_progress" | "completed" | string;
  priority: number | null;
  active_form: string | null;
  changed_turn: number;
}
interface Todos {
  items: TodoItem[];
  source: string;
  carried: boolean;
  done: number;
  turn: number;
}

export const EMPTY_HINT =
  "No to-do list in this session yet. Claude creates one with its task tools when the " +
  "work has several steps (or when you ask for one). If it never does, the tools may be " +
  "off; then start claude with: CLAUDE_CODE_ENABLE_TODO_TOOLS=true claude";
const CARRIED =
  "carried over from the previous session · waiting for Claude to recreate them";

const MARK: Record<string, string> = {
  completed: "☑",
  in_progress: "◐",
  pending: "☐",
};

const manifest: PaneManifest = {
  timeline: false,
  id: "todos",
  title: "To-dos",
  kind: "passive",
  slices: ["todos"],
  tileThreshold: { w: 360, h: 220 },
  keys: DEFAULT_KEYS.filter(
    (k) => k.id === "toggle_done" || k.id === "todo_sort",
  ),
};

/** By priority (unset last), then by number; or by number only. */
export function ordered(items: TodoItem[], byPriority: boolean): TodoItem[] {
  const number = (i: TodoItem): [number, string] =>
    /^\d+$/.test(i.id ?? "") ? [Number(i.id), ""] : [2 ** 30, i.id ?? ""];
  const byNumber = (a: TodoItem, b: TodoItem) => {
    const [x, y] = [number(a), number(b)];
    return x[0] - y[0] || x[1].localeCompare(y[1]);
  };
  if (!byPriority) return [...items];
  return [...items].sort(
    (a, b) =>
      Number(a.priority == null) - Number(b.priority == null) ||
      (a.priority ?? 0) - (b.priority ?? 0) ||
      byNumber(a, b),
  );
}

const text = (i: TodoItem) =>
  i.status === "in_progress" ? i.active_form || i.subject : i.subject;

function Counters() {
  const t = useWhole<Todos>("todos");
  if (!t || t.items.length === 0) return null;
  return (
    <span>
      {t.done}/{t.items.length}
    </span>
  );
}

function Tile() {
  const t = useWhole<Todos>("todos");
  if (!t || t.items.length === 0)
    return <div className="dim">No to-do list yet</div>;
  const share = t.done / t.items.length;
  const now = t.items.find((i) => i.status === "in_progress");
  return (
    <div className="todos-tile">
      <div className="bar" aria-label={`${t.done} of ${t.items.length} done`}>
        <div className="bar-done" style={{ width: `${share * 100}%` }} />
      </div>
      <div>
        {t.done}/{t.items.length} done
      </div>
      {now ? <div className="todo-now">◐ {text(now)}</div> : null}
      {t.carried ? (
        <div className="dim">carried over from the previous session</div>
      ) : null}
    </div>
  );
}

function Full(props: PaneProps) {
  const t = useWhole<Todos>("todos");
  const [showDone, setShowDone] = useState(false);
  const [byPriority, setByPriority] = useState(true);
  // a selection elsewhere flashes the items whose status changed in that turn (never scrolls)
  const sel = props.selection;
  const [flashTurn, setFlashTurn] = useState<number | null>(null);
  useEffect(() => {
    if (!sel || sel.src === "todos") return;
    setFlashTurn(sel.turn);
    const t = setTimeout(() => setFlashTurn(null), FLASH_MS);
    return () => clearTimeout(t);
  }, [sel]);
  usePaneKey("toggle_done", () => setShowDone((v) => !v));
  usePaneKey("todo_sort", () => setByPriority((v) => !v));
  const filter = props.filter.toLowerCase();
  const items = useMemo(
    () =>
      ordered(t?.items ?? [], byPriority).filter(
        (i) =>
          (showDone || i.status !== "completed") &&
          (!filter ||
            `${i.subject}\n${i.active_form ?? ""}`
              .toLowerCase()
              .includes(filter)),
      ),
    [t, byPriority, showDone, filter],
  );
  if (!t || t.items.length === 0)
    return <div className="dim todo-empty">{EMPTY_HINT}</div>;
  const done = t.done;
  const prioritised = t.items.some((i) => i.priority != null);
  return (
    <div className="todos-full">
      <div className="todo-head">
        <strong>to-do </strong>
        {t.carried ? (
          <span className="dim">{CARRIED}</span>
        ) : (
          <>
            <strong>
              {done}/{t.items.length} done
            </strong>
            {done && !showDone ? (
              <span className="dim">
                {" "}
                · {done} finished hidden, d shows them
              </span>
            ) : null}
            {prioritised ? (
              <span className="dim">
                {byPriority
                  ? " · by priority, o: by number"
                  : " · by number, o: by priority"}
              </span>
            ) : null}
            <span className="dim"> · updated in turn {t.turn}</span>
          </>
        )}
      </div>
      {items.map((i, n) => (
        <div
          key={i.id ?? `${n}:${i.subject}`}
          className={`todo status-${i.status}${t.carried ? " dim" : ""}${flashTurn === i.changed_turn ? " flash" : ""}${
            props.selection?.turn === i.changed_turn ? " selected" : ""
          }`}
          onClick={() => {
            props.select({ turn: i.changed_turn });
            props.pause();
          }}
        >
          {MARK[i.status] ?? "?"} <span className="todo-text">{text(i)}</span>
          {i.priority != null ? (
            <span className="prio"> P{i.priority}</span>
          ) : null}
          {t.carried ? null : (
            <span className="dim"> turn {i.changed_turn}</span>
          )}
        </div>
      ))}
      {done === t.items.length && !showDone ? (
        <div className="diff-plus">✓ everything on the list is done</div>
      ) : null}
    </div>
  );
}

export default definePane({ manifest, Tile, Full, Counters });
