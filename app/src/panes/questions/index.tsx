// Questions (Appendix D): what Claude is waiting on you for. Tile: the first open
// question and its option count, or "Nothing waiting". Full: every open question with
// its options, the permission prompt and its detail, the last answers.
import { useWhole } from "../../lib/slice";
import { useBoard, type BoardState } from "../../store/store";
import { definePane } from "../definePane";
import type { PaneManifest } from "../types";

interface Option {
  label?: string;
  description?: string;
}
interface Question {
  question?: string;
  header?: string;
  multiSelect?: boolean;
  options?: Option[];
}
interface Questions {
  open: { call_id: string; turn: number; questions: Question[] }[];
  answered: [string, string][];
  risks: Record<string, { text: string; detail: string; level: string }>;
}

const manifest: PaneManifest = {
  timeline: false,
  id: "questions",
  title: "Questions",
  kind: "passive",
  slices: ["questions", "status"],
  tileThreshold: { w: 380, h: 220 },
  keys: [],
};

function useWaiting() {
  const q = useWhole<Questions>("questions");
  const status = useBoard((s) => s.status);
  const open = (q?.open ?? []).flatMap((o) => o.questions);
  const prompt =
    status?.state === "needs_approval"
      ? (status.detail ?? "permission prompt")
      : null;
  const dialog =
    status?.state === "needs_input" && status.detail === "dialog open";
  return {
    q,
    open,
    prompt,
    dialog,
    risks: Object.values(q?.risks ?? {}),
    doing: status?.doing ?? "",
  };
}

function Tile() {
  const { open, prompt, dialog } = useWaiting();
  if (prompt)
    return <div className="status-denied">⚠ needs approval · {prompt}</div>;
  if (open.length) {
    const first = open[0];
    return (
      <div>
        <div>{first.question}</div>
        <div className="dim">
          {(first.options ?? []).length} options
          {open.length > 1 ? ` · ${open.length - 1} more questions` : ""}
        </div>
      </div>
    );
  }
  if (dialog) return <div>▣ a dialog is open in Claude Code</div>;
  return <div className="dim">Nothing waiting</div>;
}

function Full() {
  const { q, open, prompt, dialog, risks, doing } = useWaiting();
  return (
    <div className="questions-full">
      {prompt ? (
        <div className="permission">
          <div className="status-denied">
            ⚠ Claude needs your approval · {prompt}
          </div>
          {doing ? <code>{doing}</code> : null}
          {risks.map((r) => (
            <div key={r.text + r.detail} className="status-denied">
              ☠ {r.level.toUpperCase()} · {r.text}{" "}
              <span className="dim">{r.detail}</span>
            </div>
          ))}
        </div>
      ) : null}
      {dialog ? <div>▣ a dialog is open in Claude Code</div> : null}
      {open.map((question, i) => (
        <div key={i} className="question">
          <div>
            {question.header ? (
              <span className="badge">{question.header}</span>
            ) : null}{" "}
            <strong>{question.question}</strong>
            {question.multiSelect ? (
              <span className="dim"> (pick any)</span>
            ) : null}
          </div>
          <ol>
            {(question.options ?? []).map((o, j) => (
              <li key={j}>
                {o.label}{" "}
                {o.description ? (
                  <span className="dim">— {o.description}</span>
                ) : null}
              </li>
            ))}
          </ol>
        </div>
      ))}
      {!prompt && !dialog && open.length === 0 ? (
        <div className="dim">Nothing waiting</div>
      ) : null}
      {q?.answered.length ? (
        <div className="answered dim">
          <div>Last answers</div>
          {q.answered.map(([question, answer]) => (
            <div key={question}>
              {question} → <strong>{answer}</strong>
            </div>
          ))}
        </div>
      ) : null}
    </div>
  );
}

/** Red edge: Claude waits for an approval, an answer or a dialog. */
function alert(s: BoardState): boolean {
  const state = s.status?.state;
  const q = s.slices.questions as Questions | null | undefined;
  return (
    state === "needs_approval" ||
    state === "needs_input" ||
    (q?.open ?? []).length > 0
  );
}

export default definePane({ manifest, Tile, Full, alert });
