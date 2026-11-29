// Messages (Appendix D): prompts and answers. Tile: the last prompt on one line, the
// last answer's first three lines, the unread count. Full: prompts and answers as
// Markdown (no raw HTML), progress notes on n.
import {
  type ReactNode,
  useCallback,
  useEffect,
  useMemo,
  useState,
} from "react";
import Markdown from "react-markdown";

import { useNewDivider } from "../../lib/follow";
import { TileMark, tileTurn } from "../../lib/tileTurn";
import { DEFAULT_KEYS, hint } from "../../lib/keys";
import { usePaneKey } from "../../lib/paneKeys";
import { landing, useJump } from "../../lib/jump";
import { linkProps } from "../../lib/links";
import { VirtualList } from "../../lib/VirtualList";
import { EVENTS_MAX, useBoard } from "../../store/store";
import { useUi } from "../../store/ui";
import type { BoardEvent } from "../../store/types";
import { useBoardApi } from "../../shell/context";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";

const manifest: PaneManifest = {
  id: "messages",
  title: "Messages",
  kind: "passive",
  slices: ["events"],
  tileThreshold: { w: 420, h: 260 },
  keys: DEFAULT_KEYS.filter(
    (k) => k.id === "notes_toggle" || k.id === "expand" || k.id === "sync",
  ),
};

/** Long prompts (pastes) collapse to this many lines; Enter or a double-click expands. */
const PROMPT_LINES = 12;

/** A link in a message opens outside the board (lib/links.ts), never in its place. */
function Link({ href, children }: { href?: string; children?: ReactNode }) {
  const api = useBoardApi();
  if (!href) return <>{children}</>;
  return (
    <a href={href} {...linkProps(api, href)}>
      {children}
    </a>
  );
}
const MD = { a: Link };

const NOTICE_LABELS: Record<string, (t: string) => string> = {
  command: (t) => `ran ${t}`,
  task_notification: (t) => `background task: ${t}`,
  compact_summary: () => "compaction summary written",
};
/** Notices that are not part of the conversation. */
const NOT_SHOWN = new Set(["turn_duration", "meta"]);

/** One row of the full view (the reference's messages pane). */
export interface Row {
  kind: "prompt" | "answer" | "note" | "slash" | "notice" | "compaction";
  seq: number;
  turn: number;
  text: string;
  event: BoardEvent;
  /** A slash command's output. */
  output?: string;
}

const squeeze = (t: unknown) =>
  String(t ?? "")
    .split(/\s+/)
    .join(" ")
    .trim();

/** The conversation from the events: prompts, answers (notes with `notes`), slash
 * commands with their output, notices and compactions. */
export function rows(events: BoardEvent[], notes: boolean): Row[] {
  const out: Row[] = [];
  let slash: Row | null = null;
  for (const e of events) {
    const row = (kind: Row["kind"], text: string): Row => ({
      kind,
      seq: e.seq,
      turn: e.turn,
      text,
      event: e,
    });
    if (e.kind === "UserPrompt") out.push(row("prompt", String(e.text ?? "")));
    else if (e.kind === "AssistantText") {
      const note = e.final === false && e.is_error !== true;
      if (!note || notes)
        out.push(row(note ? "note" : "answer", String(e.text ?? "")));
    } else if (e.kind === "Notice" && e.notice_kind === "command") {
      slash = row("slash", String(e.text ?? ""));
      out.push(slash);
    } else if (e.kind === "Notice" && e.notice_kind === "command_output") {
      if (slash && slash.output == null) slash.output = String(e.text ?? "");
      else out.push({ ...row("slash", ""), output: String(e.text ?? "") });
      slash = null;
    } else if (e.kind === "Notice" && !NOT_SHOWN.has(String(e.notice_kind))) {
      const text = squeeze(e.text).slice(0, 200);
      const label = NOTICE_LABELS[String(e.notice_kind)];
      out.push(row("notice", label ? label(text) : text));
    } else if (e.kind === "Compaction")
      out.push(
        row("compaction", `conversation compacted (${e.trigger || "manual"})`),
      );
  }
  return out;
}

const isMessage = (r: Row) => r.kind === "prompt" || r.kind === "answer";

function useRows(notes: boolean): Row[] {
  const events = useBoard((s) => s.events);
  return useMemo(() => rows(events, notes), [events, notes]);
}

const oneLine = (t: unknown) =>
  String(t ?? "")
    .split(/\s+/)
    .join(" ")
    .trim();

/** Answers that arrived since the pane was last looked at (focused or full). */
function useUnread(answers: Row[], looking: boolean): number {
  // the history the board loads with is not unread: count from the end of it
  const loading = useBoard((s) => s.loading || s.session == null);
  const [seen, setSeen] = useState<number | null>(null);
  const newest = answers.length ? answers[answers.length - 1].seq : 0;
  useEffect(() => {
    if (looking || (seen == null && !loading)) setSeen(newest);
  }, [looking, newest, seen, loading]);
  return seen == null ? 0 : answers.filter((a) => a.seq > seen).length;
}

function Tile(props: PaneProps) {
  const turn = tileTurn(props);
  const every = useRows(false).filter(isMessage);
  const all = turn == null ? every : every.filter((r) => r.turn === turn);
  const prompt = [...all].reverse().find((r) => r.kind === "prompt");
  const answers = all.filter((r) => r.kind === "answer");
  const answer = answers[answers.length - 1];
  const unread = useUnread(
    every.filter((r) => r.kind === "answer"),
    props.focused,
  );
  const pick = (r: Row) => () => {
    props.select({ turn: r.turn, seq: r.seq });
    props.pause();
  };
  return (
    <div className="messages-tile">
      {turn != null ? <TileMark turn={turn} /> : null}
      {prompt ? (
        <div className="prompt-line" onClick={pick(prompt)}>
          › {oneLine(prompt.text)}
        </div>
      ) : (
        <div className="dim">No prompt yet</div>
      )}
      {answer ? (
        <div className="answer-lines" onClick={pick(answer)}>
          {String(answer.text ?? "")
            .trim()
            .split("\n")
            .slice(0, 3)
            .join("\n")}
        </div>
      ) : null}
      {unread > 0 ? <div className="unread">● {unread} unread</div> : null}
    </div>
  );
}

function Message({
  r,
  open,
  selected,
  onSelect,
  onToggle,
}: {
  r: Row;
  open: boolean;
  selected: boolean;
  onSelect(): void;
  onToggle(): void;
}) {
  const e = r.event;
  if (r.kind === "notice" || r.kind === "compaction")
    return (
      <div className={`message ${r.kind}`} data-seq={r.seq}>
        {r.kind === "compaction" ? `── ${r.text} ──` : r.text}
      </div>
    );
  if (r.kind === "slash")
    return (
      <div className="message slash" data-seq={r.seq}>
        <div className="who">› {r.text || "command output"}</div>
        {r.output?.trim() ? (
          <pre className="slash-output">{r.output.trim()}</pre>
        ) : null}
      </div>
    );
  const you = r.kind === "prompt";
  const lines = r.text.replace(/^\n+|\n+$/g, "").split("\n");
  const cut = you && !open && lines.length > PROMPT_LINES;
  const who = you
    ? e.queued
      ? "You (sent while Claude was working)"
      : "You"
    : r.kind === "note"
      ? "Claude · note"
      : e.sidechain
        ? "Claude · subagent"
        : "Claude";
  const images = Number(e.images ?? 0);
  return (
    <div
      className={`message ${you ? "you" : "claude"}${r.kind === "note" ? " note" : ""}${e.is_error === true ? " error" : ""}${selected ? " selected" : ""}`}
      data-seq={r.seq}
      onClick={onSelect}
      onDoubleClick={you ? onToggle : undefined}
    >
      <div className="who">
        {who} <span className="dim">turn {r.turn}</span>
      </div>
      <div className="md">
        <Markdown skipHtml components={MD}>
          {cut ? lines.slice(0, PROMPT_LINES).join("\n") : r.text}
        </Markdown>
      </div>
      {cut ? (
        <div className="dim">
          … {lines.length - PROMPT_LINES} more lines · Enter to expand
        </div>
      ) : null}
      {you && images > 0 ? (
        <div className="dim">[{images} image(s)]</div>
      ) : null}
    </div>
  );
}

function Full(props: PaneProps) {
  const [notes, setNotes] = useState(false);
  const [open, setOpen] = useState<Map<number, boolean>>(new Map());
  const [cursor, setCursor] = useState<number | null>(null);
  usePaneKey("notes_toggle", () => setNotes((n) => !n));
  const filter = props.filter.toLowerCase();
  // a command selected elsewhere lands on the progress note just before it, shown even
  // while notes are hidden (additions.md 1.3); it stays shown until the pane rebuilds
  // history on demand (additions.md 3): a selected turn older than the events kept is
  // asked for and shown alone ("detached") until the pane follows again
  const live = useBoard((s) => s.events);
  const [history, setHistory] = useState<{
    turn: number;
    events: BoardEvent[];
  } | null>(null);
  const events = history ? history.events : live;
  const withNotes = useMemo(() => rows(events, true), [events]);
  const [revealed, setRevealed] = useState<Set<number>>(new Set());
  const sel = props.selection;
  const oldest = live.length ? live[0].turn : 0;
  useEffect(() => {
    if (!sel) return;
    if (sel.turn >= oldest || sel.turn < 1) {
      if (history) setHistory(null);
      return;
    }
    let gone = false;
    void props.requestHistory(sel.turn).then((evs) => {
      if (!gone && evs.length) setHistory({ turn: sel.turn, events: evs });
    });
    return () => {
      gone = true;
    };
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sel]);
  useEffect(() => {
    if (props.following && history) setHistory(null);
  }, [props.following, history]);
  const keys = useUi((s) => s.keys);
  const cut = live.length >= EVENTS_MAX && oldest > 1;
  useEffect(() => {
    if (!sel || notes || sel.src !== "commands") return;
    const i = landing(withNotes, sel);
    const hit = i == null ? null : withNotes[i];
    if (hit?.kind === "note" && !revealed.has(hit.seq))
      setRevealed((r) => new Set(r).add(hit.seq));
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sel]);
  const all = useMemo(
    () =>
      notes || revealed.size === 0
        ? withNotes.filter((r) => notes || r.kind !== "note")
        : withNotes.filter((r) => r.kind !== "note" || revealed.has(r.seq)),
    [withNotes, notes, revealed],
  );
  const shown = useMemo(
    () =>
      filter
        ? all.filter((r) =>
            `${r.text}\n${r.output ?? ""}`.toLowerCase().includes(filter),
          )
        : all,
    [all, filter],
  );
  const divider = useNewDivider(shown.length, props.following);
  const { reveal, flash, mine } = useJump(shown, props.selection);
  const prompts = shown.filter((r) => r.kind === "prompt");
  const current =
    prompts.find((r) => r.seq === cursor) ?? prompts[prompts.length - 1];
  const toggle = useCallback(
    (seq: number) => {
      setOpen((m) => new Map(m).set(seq, !m.get(seq)));
      props.pause();
    },
    [props],
  );
  usePaneKey("sync", () => {
    if (!current) return;
    const sel = { turn: current.turn, seq: current.seq };
    mine(sel);
    props.select(sel);
  });
  usePaneKey("expand", () => current && toggle(current.seq));
  usePaneKey("copy", () => current && props.copy(current.text));
  return (
    <div className="messages-full">
      {history ? (
        <button type="button" className="history-note" onClick={props.follow}>
          ⟲ history from turn {history.turn} (older than shown) · ▼ back to
          live: click here or press {hint("follow", keys)}
        </button>
      ) : cut ? (
        <div className="dim">
          older entries not shown ({hint("prev_turn", keys)} /{" "}
          {hint("next_turn", keys)} bring any turn back; the export has
          everything)
        </div>
      ) : null}
      {notes ? (
        <div className="dim">with progress notes · n to hide</div>
      ) : null}
      <VirtualList
        items={shown}
        keyOf={(r) => `${r.kind}:${r.seq}`}
        following={props.following}
        dividerAt={divider}
        reveal={reveal}
        flash={flash}
        onScrollUp={props.pause}
        onBottom={props.follow}
        estimate={80}
        render={(r) => (
          <Message
            r={r}
            open={!!open.get(r.seq)}
            selected={props.selection?.turn === r.turn}
            onToggle={() => toggle(r.seq)}
            onSelect={() => {
              if (r.kind === "prompt") setCursor(r.seq);
              const sel = { turn: r.turn, seq: r.seq };
              mine(sel);
              props.select(sel);
              props.pause();
            }}
          />
        )}
      />
    </div>
  );
}

export default definePane({ manifest, Tile, Full });
