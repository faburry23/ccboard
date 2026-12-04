// Notes (Appendix D; the reference's notes pane): the user's own notes for this session,
// saved by the server a second after the last keystroke (notes_set), with timestamped
// entries (Ctrl+n) and the bookmarks listed. Tile: the last entry's first line and the
// bookmark count. Full: the editor and the bookmarks.
import { useCallback, useEffect, useRef, useState } from "react";

import { fit, ShowsMore } from "../../lib/fit";
import { DEFAULT_KEYS, hint } from "../../lib/keys";
import { usePaneKey } from "../../lib/paneKeys";
import { useBoardApi } from "../../shell/context";
import { useBoard } from "../../store/store";
import { useUi } from "../../store/ui";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";

/** Saved this long after the last change. */
export const SAVE_AFTER_MS = 1000;

const manifest: PaneManifest = {
  timeline: false,
  id: "notes",
  title: "Notes",
  kind: "passive",
  slices: ["session"],
  tileThreshold: { w: 380, h: 220 },
  keys: DEFAULT_KEYS.filter((k) => k.id === "new_entry"),
};

/** "## 14:05 · turn 7", the head of a new entry. */
export function stamp(now: Date, turn: number): string {
  const hh = String(now.getHours()).padStart(2, "0");
  const mm = String(now.getMinutes()).padStart(2, "0");
  return `## ${hh}:${mm} · turn ${turn}`;
}

/** The newest turn (the turns slice grows live). */
function useTurn(): number {
  return useBoard((s) => {
    const t = (s.slices.turns as { order?: string[] } | undefined)?.order ?? [];
    return t.reduce(
      (m, k) => Math.max(m, Number(k) || 0),
      Number(s.meta.turns ?? 0),
    );
  });
}

function Tile() {
  const notes = useBoard((s) => s.notes);
  const marks = useBoard((s) => s.marks);
  const lines = notes.split("\n").filter((l) => l.trim());
  const lastHead = [...lines].reverse().find((l) => l.startsWith("## "));
  const body = lastHead
    ? lines[lines.indexOf(lastHead) + 1]
    : lines[lines.length - 1];
  return (
    <div className="notes-tile">
      <ShowsMore when />
      {lines.length === 0 ? <div className="dim">No notes yet</div> : null}
      {lastHead ? <div className="dim">{lastHead.slice(3)}</div> : null}
      {body ? <div>{body}</div> : null}
      <div className="dim">
        {marks.length} bookmark{marks.length === 1 ? "" : "s"}
      </div>
    </div>
  );
}

function Full(props: PaneProps) {
  const api = useBoardApi();
  const saved = useBoard((s) => s.notes);
  const session = useBoard((s) => s.session?.id ?? null);
  const marks = useBoard((s) => s.marks);
  const markList = useBoard((s) => s.markList);
  const keys = useUi((s) => s.keys);
  const turn = useTurn();
  const [text, setText] = useState(saved);
  const [state, setState] = useState<"saved" | "editing">("saved");
  const area = useRef<HTMLTextAreaElement>(null);
  const editing = useRef(false);
  // the session the text in the editor was typed for (review PAN-1)
  const editFor = useRef(session);
  // the server's text replaces ours unless the user is typing; a switch drops the edit:
  // its save would go to the session the board follows now, which the server refuses
  useEffect(() => {
    if (editFor.current !== session) {
      editFor.current = session;
      editing.current = false;
      setState("saved");
    }
    if (!editing.current) setText(saved);
  }, [saved, session]);
  useEffect(() => {
    if (state !== "editing" || !session || editFor.current !== session) return;
    const t = setTimeout(() => {
      api.send({ type: "notes_set", sub: "main", session, text });
      editing.current = false;
      setState("saved");
    }, SAVE_AFTER_MS);
    return () => clearTimeout(t);
  }, [text, state, session, api]);
  const change = useCallback(
    (next: string) => {
      editing.current = true;
      editFor.current = session;
      setText(next);
      setState("editing");
    },
    [session],
  );
  const newEntry = useCallback(() => {
    const head = stamp(new Date(), turn);
    const next = text.trim()
      ? `${text.replace(/\n*$/, "")}\n\n${head}\n\n`
      : `${head}\n\n`;
    change(next);
    requestAnimationFrame(() => {
      const el = area.current;
      if (!el) return;
      el.focus();
      el.setSelectionRange(next.length, next.length);
    });
  }, [text, turn, change]);
  usePaneKey("new_entry", newEntry);
  // 9.8c: the editor fills what is there; the bookmarks below it only when 120 px remain
  const blocks = [
    { key: "editor", h: 20 + 80 },
    { key: "marks", h: 120 },
  ];
  const shown = new Set(fit(props.size, blocks));
  return (
    <div className="notes-full">
      <ShowsMore when={shown.size < blocks.length} />
      <div className="dim notes-head">
        notes · {hint("new_entry", keys)} new entry ·{" "}
        {state === "saved" ? "saved" : "saving…"}
      </div>
      <textarea
        ref={area}
        className="notes-editor"
        aria-label="notes"
        value={text}
        onChange={(e) => change(e.target.value)}
        onKeyDown={(e) => {
          // the board's keys skip text fields; this one is the pane's own
          if (e.key.toLowerCase() === "n" && e.ctrlKey) {
            e.preventDefault();
            newEntry();
          }
        }}
      />
      {shown.has("marks") ? (
        <div className="notes-marks" data-block="marks">
          {marks.length === 0 ? (
            <span className="dim">
              bookmarks: none yet ({hint("mark", keys)} on a turn;{" "}
              {hint("next_mark", keys)} jumps to the next)
            </span>
          ) : (
            <>
              <strong>
                bookmarks · {hint("next_mark", keys)} jumps to the next
              </strong>
              {markList.map((m) => (
                <div
                  key={`${m.turn}:${m.line ?? ""}`}
                  className="notes-mark"
                  onClick={() =>
                    props.select({ turn: m.turn, seq: m.line ?? null })
                  }
                >
                  ★ turn {m.turn}
                  {m.label ? <span className="dim"> {m.label}</span> : null}
                </div>
              ))}
            </>
          )}
        </div>
      ) : null}
    </div>
  );
}

export default definePane({ manifest, Tile, Full });
