// Messages (Appendix D): prompts and answers. At any size (additions 9.1): prompts and
// answers as Markdown (no raw HTML), progress notes on n.
import {
  type ReactNode,
  useCallback,
  useEffect,
  useMemo,
  useState,
} from "react";
import Markdown from "react-markdown";

import {
  Marked,
  MatchCount,
  occurrences,
  previewWith,
  rehypeMark,
  useFind,
  useNeedle,
} from "../../lib/find";
import { useNewDivider } from "../../lib/follow";
import { hint } from "../../lib/keys";
import { usePaneKey } from "../../lib/paneKeys";
import { TurnHead, usePreview } from "../../lib/TurnBar";
import { landing, useJump } from "../../lib/jump";
import { linkProps, webLink } from "../../lib/links";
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
  tile: false,
};

/** Long prompts (pastes) collapse to this many lines; Enter or a double-click expands. */
const PROMPT_LINES = 12;

/** A link in a message opens outside the board (lib/links.ts), never in its place. Only
 * an http(s) address is drawn as a link, as in the web pane: react-markdown keeps
 * `mailto:` and relative addresses, which a browser tab would follow (review PAN-28). */
function Link({ href, children }: { href?: string; children?: ReactNode }) {
  const api = useBoardApi();
  if (!href || !webLink(href)) return <>{children}</>;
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
  subagent_prompt: (t) => `subagent asked: ${t}`,
  compact_summary: () => "compaction summary written",
  // a tool the API runs itself, by name: its result is not in the log (owner's note 5)
  server_tool: (t) => `used ${t} (runs on the API's side)`,
};
/** Notices that are not part of the conversation (a reminder is injected, not typed). */
const NOT_SHOWN = new Set(["turn_duration", "system_reminder"]);

/** One row of the full view (the reference's messages pane). */
export interface Row {
  kind: "prompt" | "answer" | "note" | "slash" | "notice" | "compaction";
  seq: number;
  turn: number;
  text: string;
  event: BoardEvent;
  /** A slash command's output. */
  output?: string;
  /** Its own key: `kind:seq`, and `:1`, `:2`… for another row of the same kind from the
   * same log line (one row per text block; review PAN-19). */
  key: string;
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
      key: `${kind}:${e.seq}`,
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
  // two rows of one kind from one line (two text blocks): each its own key
  const seen = new Map<string, number>();
  for (const r of out) {
    const n = seen.get(r.key) ?? 0;
    seen.set(r.key, n + 1);
    if (n) r.key = `${r.key}:${n}`;
  }
  return out;
}

/** A text node of the Markdown tree, as far as collecting them needs it. */
interface TextNode {
  type: string;
  value?: string;
  children?: TextNode[];
}

/** The texts the Markdown of a prompt or an answer draws, the nodes `rehypeMark` marks,
 * one per line so no match spans two of them; kept by text (a long session asks again
 * on every filter). `Markdown` is a plain function: called, it runs the same pipeline as
 * the row without rendering anything. */
const drawnMarkdown = new Map<string, string>();
function markdownText(md: string): string {
  const kept = drawnMarkdown.get(md);
  if (kept != null) return kept;
  const texts: string[] = [];
  const collect = (n: TextNode) => {
    if (n.type === "text" && n.value) texts.push(n.value);
    n.children?.forEach(collect);
  };
  Markdown({
    children: md,
    skipHtml: true,
    rehypePlugins: [() => (tree: TextNode) => collect(tree)],
  });
  const text = texts.join("\n");
  if (drawnMarkdown.size > 5_000) drawnMarkdown.clear();
  drawnMarkdown.set(md, text);
  return text;
}

/** What a row draws once open, which the find counter counts (9.9b; review PAN-6): a
 * notice's text, a compaction's line, a slash command and its output, and for prompts
 * and answers the text their Markdown renders (not the Markdown itself: a link's
 * address, the `**` around a word are never marked). */
export function drawnText(r: Row): string {
  if (r.kind === "compaction") return `── ${r.text} ──`;
  if (r.kind === "notice") return r.text;
  if (r.kind === "slash")
    return `${r.text || "command output"}\n${r.output?.trim() ?? ""}`;
  return markdownText(r.text);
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
  const needle = useNeedle();
  // 9.9a: the filter's matches marked inside the Markdown as well
  const plugins = useMemo(() => (needle ? [rehypeMark(needle)] : []), [needle]);
  if (r.kind === "notice" || r.kind === "compaction")
    return (
      <div className={`message ${r.kind}`} data-seq={r.seq} data-row={r.key}>
        <Marked text={r.kind === "compaction" ? `── ${r.text} ──` : r.text} />
      </div>
    );
  if (r.kind === "slash")
    return (
      <div className="message slash" data-seq={r.seq} data-row={r.key}>
        <div className="who">
          › <Marked text={r.text || "command output"} />
        </div>
        {r.output?.trim() ? (
          <pre className="slash-output">
            <Marked text={r.output.trim()} />
          </pre>
        ) : null}
      </div>
    );
  const you = r.kind === "prompt";
  const lines = r.text.replace(/^\n+|\n+$/g, "").split("\n");
  const cut = you && !open && lines.length > PROMPT_LINES;
  // 9.9a: a long prompt, collapsed, with no match in its first lines shows the first
  // matching line in place of its last one, and says how many matches it has
  const p = cut
    ? previewWith(
        lines.slice(0, PROMPT_LINES),
        lines.slice(PROMPT_LINES),
        needle,
      )
    : null;
  const count = p?.swapped ? occurrences(drawnText(r), needle).length : 0;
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
      data-row={r.key}
      onClick={onSelect}
      onDoubleClick={you ? onToggle : undefined}
    >
      <div className="who">
        {who} <span className="dim">turn {r.turn}</span>
        <MatchCount n={count} />
      </div>
      <div className="md">
        <Markdown skipHtml components={MD} rehypePlugins={plugins}>
          {p ? p.lines.join("\n") : r.text}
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
  // older events than the board holds: dropped by its own ring, or left out of the
  // server's first page (9.7b); [ and ] or a click in turns bring a turn back
  const olderEvents = useBoard((s) => s.olderEvents);
  const cut = (live.length >= EVENTS_MAX && oldest > 1) || olderEvents > 0;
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
  const [top, setTop] = useState(0);
  // the divider stays until it has scrolled off the top (additions 4; BRD-11)
  const divider = useNewDivider(shown.length, props.following, top);
  const { reveal, flash, mine } = useJump(shown, props.selection);
  const prompts = shown.filter((r) => r.kind === "prompt");
  // 9.9b: the filter's matches in turn; a match in a long prompt opens it
  const find = useFind({
    shown,
    keyOf: (r) => r.key,
    textOf: drawnText,
    rowOf: (key) => `[data-row="${key}"]`,
    expand: (r) => setOpen((m) => new Map(m).set(r.seq, true)),
    props,
  });
  const promptAt = (i: number | null) =>
    i == null
      ? undefined
      : [...shown.slice(0, i + 1)].reverse().find((r) => r.kind === "prompt");
  // the prompt of the match stepped to, of the row landed on (a selection made
  // elsewhere), else the clicked one
  const landed = promptAt(find.reveal) ?? promptAt(reveal);
  const current =
    landed ??
    prompts.find((r) => r.seq === cursor) ??
    prompts[prompts.length - 1];
  const preview = usePreview();
  const headRow = shown[top];
  const headTurn =
    top > 0 && headRow && headRow.kind !== "prompt" ? headRow.turn : null;
  // j / k: the next or previous prompt, selected like a click (the owner, 2026-12-01)
  const [goto, setGoto] = useState<number | null>(null);
  const stepEntry = (by: number) => {
    const i = current ? prompts.indexOf(current) : -1;
    const r = prompts[Math.min(Math.max(0, i + by), prompts.length - 1)];
    if (!r) return;
    setCursor(r.seq);
    const sel = { turn: r.turn, seq: r.seq };
    mine(sel);
    props.select(sel);
    props.pause();
    setGoto(shown.indexOf(r));
  };
  usePaneKey("next_entry", () => stepEntry(1));
  usePaneKey("prev_entry", () => stepEntry(-1));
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
    <div className="messages-full" ref={find.root}>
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
      <TurnHead
        turn={headTurn}
        preview={headTurn != null ? preview(headTurn) : ""}
        onSelect={() => {
          if (headTurn == null) return;
          props.select({ turn: headTurn, src: "turns" });
          props.pause();
        }}
      />
      <VirtualList
        items={shown}
        keyOf={(r) => r.key}
        following={props.following}
        dividerAt={divider}
        reveal={find.reveal ?? reveal ?? goto}
        revealKey={props.selection}
        revealAlign={find.reveal == null && reveal != null ? "start" : "auto"}
        flash={flash}
        onScrollUp={props.pause}
        onBottom={props.follow}
        onTop={setTop}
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

export default definePane({ manifest, Full });
