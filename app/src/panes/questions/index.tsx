// Questions (Appendix D): what Claude is waiting on you for. Tile: the first open
// question and its option count, or "Nothing waiting". Full: every open question with
// its options, the permission prompt and its detail, the last answers.
import { fitHeights, present, ShowsMore } from "../../lib/fit";
import { useWhole } from "../../lib/slice";
import { useBoard, type BoardState } from "../../store/store";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";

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
    return (
      <div className="status-denied">
        <ShowsMore when />⚠ needs approval · {prompt}
      </div>
    );
  if (open.length) {
    const first = open[0];
    return (
      <div>
        <ShowsMore when />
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

/** Rows a block takes, in CSS px (9.8c). */
const ROW = 20;

function Full(props: PaneProps) {
  const { q, open, prompt, dialog, risks, doing } = useWaiting();
  // 9.8c: by priority, as many as fit: what waits (the open question and its options);
  // the permission prompt's detail; past answers
  const answered = q?.answered ?? [];
  const blocks = present([
    {
      key: "waiting",
      h:
        ROW * (prompt ? 1 : 0) +
        ROW * (dialog ? 1 : 0) +
        open.reduce((n, o) => n + ROW * (2 + (o.options ?? []).length), 0) +
        (!prompt && !dialog && open.length === 0 ? ROW : 0),
    },
    !!prompt &&
      (!!doing || risks.length > 0) && {
        key: "detail",
        h: (doing ? ROW * 2 : 0) + ROW * risks.length,
      },
    // the past answers show 3 at least and scroll in what they get (review PAN-11)
    answered.length > 0 && {
      key: "answers",
      h: ROW * (answered.length + 1),
      min: ROW * (Math.min(answered.length, 3) + 1),
    },
  ]);
  const heights = fitHeights(props.size, blocks);
  const shown = new Set(heights.keys());
  return (
    <div className="questions-full" data-block="waiting">
      <ShowsMore when={shown.size < blocks.length} />
      {prompt ? (
        <div className="permission">
          <div className="status-denied">
            ⚠ Claude needs your approval · {prompt}
          </div>
          {shown.has("detail") ? (
            <div data-block="detail">
              {doing ? <code>{doing}</code> : null}
              {risks.map((r, i) => (
                <div key={`${i}:${r.text}`} className="status-denied">
                  ☠ {r.level.toUpperCase()} · {r.text}{" "}
                  <span className="dim">{r.detail}</span>
                </div>
              ))}
            </div>
          ) : null}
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
      {answered.length && shown.has("answers") ? (
        <div
          className="answered dim"
          data-block="answers"
          style={{ maxHeight: heights.get("answers"), overflowY: "auto" }}
        >
          <div>Last answers</div>
          {answered.map(([question, answer], i) => (
            <div key={`${i}:${question}`}>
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
