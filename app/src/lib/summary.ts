// Copy the board as text (phase 9.4d): what the board shows, from the slices only, as
// plain text for pasting in a chat: the state line, what Claude waits for, the last five
// commands, the files changed, the tests, the cost and the findings. Empty slices leave
// their part out. 40 lines at most.
import { WORDS, elapsed } from "../shell/Strip";
import { GLYPH, type Call } from "../panes/commands/data";
import { entries } from "../store/slices";
import type { BoardState } from "../store/store";
import { duration, money } from "./format";

export const MAX_LINES = 40;

/** The finding kinds of the errors slice (the rest are failures, denials...). */
const FINDINGS = ["danger", "caution", "secret", "claim", "loop"];

const base = (p: string) => p.split("/").filter(Boolean).pop() ?? p;

export function boardText(s: BoardState, now: number): string {
  const out: string[] = [];
  const cwd = String(s.session?.cwd ?? "");
  const turns = entries<{ turn?: number }>(s.slices.turns ?? null);
  const turn = turns.reduce(
    (m, t) => Math.max(m, t.turn ?? 0),
    Number(s.meta.turns ?? 0),
  );
  const state = s.status?.state ?? "not_running";
  const head = [WORDS[state][1]];
  if (s.status?.since) head.push(elapsed(s.status.since, now));
  if (cwd) head.push(base(cwd));
  if (turn) head.push(`turn ${turn}`);
  out.push(head.join(" · "));

  const calls = entries<Call>(s.slices.calls ?? null);
  const questions = (s.slices.questions ?? null) as {
    open?: {
      questions?: { question?: string; header?: string; options?: unknown[] }[];
    }[];
  } | null;
  const open = questions?.open?.[questions.open.length - 1]?.questions?.[0];
  if (state === "needs_input" && open) {
    const n = open.options?.length ?? 0;
    out.push(
      `Question: ${open.header || open.question || "?"} (${n} option${n === 1 ? "" : "s"})`,
    );
  } else if (state === "needs_approval") {
    const asking = [...calls].reverse().find((c) => c.status === "running");
    out.push(`Approval needed: ${asking?.name ?? "a tool"}`);
  }

  const commands = calls.filter((c) => c.name === "Bash").slice(-5);
  if (commands.length) {
    out.push("", "Last commands:");
    for (const c of commands) {
      const first = (c.command ?? c.summary)
        .trim()
        .split("\n")[0]
        .slice(0, 100);
      const took = c.duration_ms != null ? ` (${duration(c.duration_ms)})` : "";
      out.push(`  ${GLYPH[c.status]} $ ${first}${took}`);
    }
  }

  const files = entries<{
    path: string;
    edits: number;
    by_command: number;
    created: boolean;
  }>(s.slices.files ?? null).filter(
    (f) => f.edits + f.by_command > 0 || f.created,
  );
  if (files.length) {
    out.push("", `Files changed: ${files.length}`);
    const rel = (p: string) =>
      cwd && p.startsWith(cwd + "/") ? p.slice(cwd.length + 1) : p;
    for (const f of files.slice(0, 10)) out.push(`  ${rel(f.path)}`);
    if (files.length > 10) out.push(`  … ${files.length - 10} more`);
  }

  const runs = entries<{
    passed: number;
    failed: number;
    errors: number;
    framework: string;
  }>(s.slices.tests ?? null);
  const last = runs[runs.length - 1];
  if (last)
    out.push(
      "",
      `Tests (last run, ${last.framework}): ${last.passed} passed, ${last.failed + last.errors} failed`,
    );

  const cost = (s.slices.cost ?? null) as {
    total_usd?: number;
    context_share?: number;
  } | null;
  if (cost && (cost.total_usd ?? 0) > 0) {
    const share = Math.round((cost.context_share ?? 0) * 100);
    out.push("", `Cost: ${money(cost.total_usd)} · context ${share}%`);
  }

  const counts: Record<string, number> = {};
  for (const e of entries<{ kind: string }>(s.slices.errors ?? null))
    if (FINDINGS.includes(e.kind)) counts[e.kind] = (counts[e.kind] ?? 0) + 1;
  const kinds = Object.entries(counts);
  if (kinds.length)
    out.push("", `Findings: ${kinds.map(([k, n]) => `${n} ${k}`).join(", ")}`);

  return out.slice(0, MAX_LINES).join("\n");
}
