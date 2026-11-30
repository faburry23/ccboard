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

export const searchText = (c: Call): string =>
  [c.summary, c.command ?? "", ...c.output_head, ...c.output_tail]
    .join("\n")
    .toLowerCase();
