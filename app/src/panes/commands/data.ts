// The commands pane's view of the calls slice (crates/core/src/state/calls.rs).
import { entries } from "../../store/slices";
import { useBoard } from "../../store/store";

export interface Call {
  id: string;
  turn: number;
  seq: number;
  ts?: string | null;
  name: string;
  summary: string;
  command?: string | null;
  status:
    "running" | "stale" | "ok" | "error" | "note" | "denied" | "interrupted";
  duration_ms?: number | null;
  exit_code?: number | null;
  note?: string | null;
  output_head: string[];
  output_tail: string[];
  output_lines: number;
  output_bytes: number;
  spilled_path?: string | null;
  sidechain: boolean;
  risk?: "Danger" | "Caution" | "Info" | null;
  /** The loop watcher flagged it (phase 9.2e). */
  looped?: boolean;
  /** The result's log line. */
  result_seq?: number | null;
}

export const GLYPH: Record<Call["status"], string> = {
  running: "◐",
  stale: "?",
  ok: "✓",
  error: "✗",
  note: "~",
  denied: "⊘",
  interrupted: "■",
};

export const FAILED: Call["status"][] = ["error", "denied"];

export const useCalls = (): Call[] =>
  entries<Call>(useBoard((s) => s.slices.calls ?? null));

/** The full output of a call, when its result is still in the event ring. */
export function fullOutput(id: string): string | null {
  const e = useBoard
    .getState()
    .events.find((x) => x.kind === "ToolResult" && x.tool_use_id === id);
  return e ? String(e.content ?? "") : null;
}

/** True when the first and last lines kept hold the whole output (the core keeps the
 * first 3 and the last 5, never a line twice: an output of 8 lines or fewer). */
export const wholeOutput = (c: Call): boolean =>
  c.output_head.length + c.output_tail.length >= c.output_lines;

/** What a folded entry shows of the output: all of a short one, else its last lines.
 * (Showing only the tail hid a 1-to-3-line output entirely, and the first 3 lines of a
 * 4-to-8-line one: the core puts those in the head.) */
export const foldedOutput = (c: Call): string[] =>
  wholeOutput(c) ? [...c.output_head, ...c.output_tail] : c.output_tail;

export const searchText = (c: Call): string =>
  [c.summary, c.command ?? "", ...c.output_head, ...c.output_tail]
    .join("\n")
    .toLowerCase();
