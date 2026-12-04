// The commands full view (Appendix D): every call; Bash ones with the first lines of
// the command and the last lines of the output, status, duration and risk mark;
// expand shows all of it; x shows failures only. Commands only: progress notes are in
// the messages pane (the owner, 2026-11-30; review B.18).
import { useCallback, useMemo, useState } from "react";

import {
  holds,
  Marked,
  MatchCount,
  occurrences,
  previewWith,
  useFind,
  useNeedle,
} from "../../lib/find";
import { duration } from "../../lib/format";
import { useNewDivider } from "../../lib/follow";
import { firstChanged, openInEditor } from "../../lib/editor";
import { notify } from "../../lib/notice";
import { usePaneKey } from "../../lib/paneKeys";
import { useBoardApi } from "../../shell/context";
import { entries } from "../../store/slices";
import { useBoard } from "../../store/store";
import type { DiffEntry } from "../diffs";
import { currentOf, useJump } from "../../lib/jump";
import { OlderNote, useDropped, useTooOld } from "../../lib/older";
import { TurnBar, TurnHead, usePreview } from "../../lib/TurnBar";
import { VirtualList } from "../../lib/VirtualList";
import type { PaneProps } from "../types";
import {
  FAILED,
  GLYPH,
  drawnText,
  foldedOutput,
  fullOutput,
  searchText,
  useCalls,
  everyLine,
  wholeOutput,
  type Call,
} from "./data";

const COMMAND_LINES = 3;

function Entry({
  c,
  open,
  fetched,
  selected,
  onSelect,
  onToggle,
}: {
  c: Call;
  open: boolean;
  /** The full output read from the log for a call older than the board's events. */
  fetched?: string;
  selected: boolean;
  onSelect(): void;
  onToggle(): void;
}) {
  const needle = useNeedle();
  const mark = c.risk === "Danger" ? "☠ " : c.risk === "Caution" ? "⚠ " : "";
  const lines = (c.command ?? c.summary).split("\n");
  let command = open ? lines : lines.slice(0, COMMAND_LINES);
  let output = open
    ? (
        fullOutput(c.id) ??
        fetched ??
        [...c.output_head, ...c.output_tail].join("\n")
      ).split("\n")
    : foldedOutput(c);
  const hidden = c.output_lines - foldedOutput(c).length;
  // 9.9a: collapsed, with no match in what shows, the first matching line takes the
  // place of the last one shown, and the header says how many matches the entry has
  let count = 0;
  if (!open && needle && c.name === "Bash") {
    const shown = [...command, ...output];
    const inCommand = previewWith(command, lines.slice(COMMAND_LINES), needle);
    const inOutput = previewWith(
      output,
      everyLine(c) ? [] : c.output_head,
      needle,
    );
    if (!shown.some((l) => holds(l, needle))) {
      if (inCommand.swapped) command = inCommand.lines;
      else if (inOutput.swapped) output = inOutput.lines;
      count = occurrences(drawnText(c, fetched), needle).length;
    }
  }
  return (
    <div
      className={`call status-${c.status}${selected ? " selected" : ""}`}
      data-call={c.id}
      onClick={onSelect}
      onDoubleClick={onToggle}
    >
      <div className="call-head">
        {c.looped ? (
          <span
            className="status-input"
            title="going round in circles (errors pane)"
          >
            ↻{" "}
          </span>
        ) : null}
        {mark}
        {GLYPH[c.status]} {c.name === "Bash" ? "$ " : ""}
        {/* a summary already starts with the tool's label ("Edit …/a.py") */}
        <code>
          <Marked text={c.name === "Bash" ? command.join("\n") : c.summary} />
        </code>
        {!open && lines.length > COMMAND_LINES ? (
          <span className="dim">
            {" "}
            … {lines.length - COMMAND_LINES} more lines
          </span>
        ) : null}
        <span className="dim"> {duration(c.duration_ms)}</span>
        {c.status === "error" && c.exit_code != null ? (
          <span className="dim"> exit {c.exit_code}</span>
        ) : null}
        {c.status === "note" && c.note ? (
          <span className="dim"> {c.note}</span>
        ) : null}
        <MatchCount n={count} />
      </div>
      {c.name === "Bash" && output.length > 0 && output.join("").trim() ? (
        <pre className="call-output">
          {!open && hidden > 0
            ? `… ${hidden} lines above · Enter to expand\n`
            : !open && c.output_cut
              ? "… long lines cut · Enter to expand\n"
              : ""}
          <Marked text={output.join("\n")} />
        </pre>
      ) : null}
    </div>
  );
}

export function Full(props: PaneProps) {
  const calls = useCalls();
  const dropped = useDropped("calls");
  useTooOld(calls, dropped, props.selection, props.visible);
  const [failuresOnly, setFailuresOnly] = useState(false);
  // every block open or closed (the button), with per-block exceptions (Enter)
  const [openAll, setOpenAll] = useState(false);
  const [open, setOpen] = useState<Map<number, boolean>>(new Map());
  const isOpen = (seq: number) => open.get(seq) ?? openAll;
  const [cursor, setCursor] = useState<string | null>(null);
  const filter = props.filter.toLowerCase();
  const shown = useMemo(
    () =>
      calls.filter(
        (c) =>
          (!failuresOnly || FAILED.includes(c.status)) &&
          (!filter || searchText(c).includes(filter)),
      ),
    [calls, failuresOnly, filter],
  );
  const preview = usePreview();
  const divider = useNewDivider(shown.length, props.following);
  const { reveal, flash, mine } = useJump(
    shown,
    props.selection,
    undefined,
    (c, sel) => !!sel.call && c.id === sel.call,
  );
  // the full output of a call whose result is older than the board's events (the first
  // page is the newest 2,000, 9.7b): read from the log through history, once per call
  const [fetched, setFetched] = useState<Map<string, string>>(new Map());
  // 9.9b: Enter / Shift+Enter in the filter box, Ctrl+g / Ctrl+Shift+g: the matches in
  // turn, counted over what the entries draw (review PAN-5)
  const textOf = useCallback(
    (c: Call) => drawnText(c, fetched.get(c.id)),
    [fetched],
  );
  const find = useFind({
    shown,
    keyOf: (c) => c.id,
    textOf,
    rowOf: (id) => `[data-call=${JSON.stringify(id)}]`,
    expand: (c) => setOpen((m) => new Map(m).set(c.seq, true)),
    props,
  });
  const current =
    find.item ??
    currentOf(
      shown,
      reveal,
      shown.find((c) => c.id === cursor),
    );
  const [top, setTop] = useState(0);
  const headTurn =
    top > 0 && shown[top] && shown[top - 1]?.turn === shown[top].turn
      ? shown[top].turn
      : null;
  // j / k: the next or previous entry, selected like a click (the owner, 2026-12-01)
  // the arrows keep the entry in view (a jump from elsewhere goes to the top)
  const [goto, setGoto] = useState<number | null>(null);
  const stepEntry = (by: number) => {
    const i = current ? shown.indexOf(current) : -1;
    const c = shown[Math.min(Math.max(0, i + by), shown.length - 1)];
    if (!c) return;
    setCursor(c.id);
    const sel = { turn: c.turn, seq: c.seq, call: c.id };
    mine(sel);
    props.select(sel);
    props.pause();
    setGoto(shown.indexOf(c));
  };
  usePaneKey("next_entry", () => stepEntry(1));
  usePaneKey("prev_entry", () => stepEntry(-1));
  const fetchOutput = useCallback(
    (c: Call) => {
      if (fullOutput(c.id) != null || wholeOutput(c) || fetched.has(c.id))
        return;
      void props.requestHistory(c.turn).then((events) => {
        const e = events.find(
          (x) => x.kind === "ToolResult" && x.tool_use_id === c.id,
        );
        if (e) setFetched((m) => new Map(m).set(c.id, String(e.content ?? "")));
      });
    },
    [props, fetched],
  );
  const toggle = useCallback(
    (c: Call) => {
      const opening = !(open.get(c.seq) ?? openAll);
      setOpen((m) => new Map(m).set(c.seq, !(m.get(c.seq) ?? openAll)));
      props.pause();
      if (opening) fetchOutput(c);
    },
    [props, openAll, open, fetchOutput],
  );
  usePaneKey("failures_only", () => setFailuresOnly((v) => !v));
  usePaneKey("sync", () => {
    if (!current) return;
    const sel = { turn: current.turn, seq: current.seq, call: current.id };
    mine(sel);
    props.select(sel);
  });
  usePaneKey("expand", () => current && toggle(current));
  // phase 9.4b: a file edit opens its file at the first changed line
  const api = useBoardApi();
  usePaneKey("open_editor", () => {
    if (!current) return;
    const diffs = entries<DiffEntry>(useBoard.getState().slices.diffs ?? null);
    const f = diffs.find((d) => d.call_id === current.id)?.files[0];
    if (f) openInEditor(api, f.path, f.hunks[0] ? firstChanged(f.hunks[0]) : 1);
    else notify("not a file edit");
  });
  usePaneKey(
    "copy",
    () => current && props.copy(current.command ?? current.summary),
  );
  usePaneKey(
    "copy_more",
    () =>
      current &&
      props.copy(
        fullOutput(current.id) ??
          fetched.get(current.id) ??
          [...current.output_head, ...current.output_tail].join("\n"),
      ),
  );
  return (
    <div className="commands-full" ref={find.root}>
      <OlderNote dropped={dropped} />
      <div className="pane-tools">
        <span className="dim">
          {failuresOnly ? "failures only · x for all" : ""}
        </span>
        <button
          type="button"
          onClick={() => {
            setOpenAll((v) => !v);
            setOpen(new Map());
            props.pause();
          }}
        >
          {openAll ? "collapse all" : "expand all"}
        </button>
      </div>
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
        keyOf={(c) => c.id}
        following={props.following}
        dividerAt={divider}
        reveal={find.reveal ?? reveal ?? goto}
        revealKey={props.selection}
        revealAlign={find.reveal == null && reveal != null ? "start" : "auto"}
        flash={flash}
        onScrollUp={props.pause}
        onBottom={props.follow}
        onTop={setTop}
        render={(c, i) => (
          <>
            {i === 0 || shown[i - 1].turn !== c.turn ? (
              <TurnBar
                turn={c.turn}
                preview={preview(c.turn)}
                onSelect={() => {
                  props.select({ turn: c.turn, src: "turns" });
                  props.pause();
                }}
              />
            ) : null}
            <Entry
              c={c}
              open={isOpen(c.seq)}
              fetched={fetched.get(c.id)}
              selected={
                props.selection?.call
                  ? props.selection.call === c.id
                  : props.selection?.turn === c.turn
              }
              onToggle={() => toggle(c)}
              onSelect={() => {
                setCursor(c.id);
                const sel = { turn: c.turn, call: c.id, seq: c.seq };
                mine(sel);
                props.select(sel);
                props.pause();
              }}
            />
          </>
        )}
      />
    </div>
  );
}
