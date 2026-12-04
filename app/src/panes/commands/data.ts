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
  /** A head or tail line was cut at 1,000 characters (9.7); the full output is in the
   * log. Absent when false. */
  output_cut?: boolean;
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

/** True when every line of the output is kept (the core keeps the first 3 and the last
 * 5, never a line twice: an output of 8 lines or fewer), cut or not. */
export const everyLine = (c: Call): boolean =>
  c.output_head.length + c.output_tail.length >= c.output_lines;

/** True when the lines kept are the whole output: every line, none of them cut (9.7:
 * a line longer than 1,000 characters is kept cut; the log has the rest). */
export const wholeOutput = (c: Call): boolean => everyLine(c) && !c.output_cut;

/** What a folded entry shows of the output: all of a short one, else its last lines.
 * (Showing only the tail hid a 1-to-3-line output entirely, and the first 3 lines of a
 * 4-to-8-line one: the core puts those in the head.) */
export const foldedOutput = (c: Call): string[] =>
  everyLine(c) ? [...c.output_head, ...c.output_tail] : c.output_tail;

/** What the filter tests: every text the call has, its hidden output lines too, so an
 * entry whose match is out of sight still passes. The counter counts `drawnText`. */
export const searchText = (c: Call): string =>
  [c.summary, c.command ?? "", ...c.output_head, ...c.output_tail]
    .join("\n")
    .toLowerCase();

/** What an entry draws once open, which the find counter counts (9.9b; review PAN-5): a
 * Bash call's command and its output (the whole output when the board has it, as the
 * open entry shows it), any other call's summary. A step to a match beyond a collapsed
 * entry's preview opens it. */
export function drawnText(c: Call, fetched?: string): string {
  if (c.name !== "Bash") return c.summary;
  const output =
    fullOutput(c.id) ??
    fetched ??
    [...c.output_head, ...c.output_tail].join("\n");
  return `${c.command ?? c.summary}\n${output}`;
}
