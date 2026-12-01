// Diffs (Appendix D; the reference's diffs pane). At any size (additions 9.1): every
// change as a unified diff, coloured by line, under a bar per turn; collapsed blocks
// show the first 24 lines (8 for further files), Enter or a double-click expands;
// running, not applied, and "you changed this file".
import { useCallback, useContext, useEffect, useMemo, useState } from "react";

import { duration } from "../../lib/format";
import { useNewDivider } from "../../lib/follow";
import { DEFAULT_KEYS } from "../../lib/keys";
import { firstChanged, openInEditor } from "../../lib/editor";
import { LeafArgs, usePaneKey } from "../../lib/paneKeys";
import { sideBySide, type Side, type SideRow } from "./side";
import { currentOf, isSelected, useJump } from "../../lib/jump";
import { TurnBar, TurnHead, usePreview } from "../../lib/TurnBar";
import { notify } from "../../lib/notice";
import { OlderNote, olderThanKept, tooOld, useDropped } from "../../lib/older";
import { useEntries } from "../../lib/slice";
import { VirtualList } from "../../lib/VirtualList";
import { useBoardApi } from "../../shell/context";
import { useBoard } from "../../store/store";
import { entries } from "../../store/slices";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";
import type { Call } from "../commands/data";

/** Lines a collapsed block shows for its first file, and for each further one. */
export const DIFF_LINES = 24;
export const MORE_FILE_LINES = 8;

interface Hunk {
  old_start: number;
  new_start: number;
  lines: string[];
}
export interface FileDiff {
  path: string;
  kind: "edit" | "create" | "overwrite" | "write" | "bash";
  hunks: Hunk[];
  content: string | null;
  approximate: boolean;
  added: number;
  removed: number;
}
export interface DiffEntry {
  call_id: string;
  tool: string;
  turn: number;
  seq: number;
  running: boolean;
  failed: boolean;
  user_modified: boolean;
  more_files: number;
  files: FileDiff[];
}

const KIND: Record<FileDiff["kind"], string> = {
  edit: "✎ edit",
  create: "+ new file",
  overwrite: "✎ rewrite",
  write: "✎ write",
  bash: "$ via bash",
};

const manifest: PaneManifest = {
  id: "diffs",
  title: "Diffs",
  kind: "passive",
  slices: ["diffs", "calls", "turns"],
  tile: false,
  keys: DEFAULT_KEYS.filter(
    (k) => k.id === "expand" || k.id === "sync" || k.id === "diff_side",
  ),
};

/** "…/src/app/page.tsx": the last `keep` parts of a path. */
export function shortPath(p: string, keep = 4): string {
  const parts = p.replace(/\/+$/, "").split("/");
  return parts.length <= keep + 1 ? p : "…/" + parts.slice(-keep).join("/");
}

const useDiffs = () => useEntries<DiffEntry>("diffs");

function useCallsById(): Record<string, Call> {
  const calls = useBoard((s) => s.slices.calls ?? null);
  return useMemo(() => {
    const out: Record<string, Call> = {};
    for (const c of entries<Call>(calls)) out[c.id] = c;
    return out;
  }, [calls]);
}

function Counters() {
  const diffs = useDiffs();
  const side = Boolean(useContext(LeafArgs).side);
  const files = new Set(
    diffs.filter((d) => !d.failed).flatMap((d) => d.files.map((f) => f.path)),
  );
  const parts = [
    files.size ? `${files.size} files` : "",
    side ? "side by side" : "",
  ].filter(Boolean);
  return parts.length ? <span>{parts.join(" · ")}</span> : null;
}

/** One file side by side (phase 9.4c): old on the left, new on the right; `budget` rows
 * at most (null: all). Returns the rows and what is left. */
export function sideRows(
  d: FileDiff,
  budget: number | null,
): [JSX.Element[], number] {
  const all: SideRow[] =
    d.content != null && d.hunks.length === 0
      ? d.content
          .replace(/\n$/, "")
          .split("\n")
          .map((text, i) => ({ right: { no: i + 1, text }, kind: "add" }))
      : sideBySide(d.hunks);
  const shown = budget == null ? all : all.slice(0, budget);
  const cell = (s: Side | undefined, cls: string) => (
    <div className={`sd ${s ? cls : "empty"}`}>
      <span className="gut">{s ? String(s.no).padStart(4) : "    "} </span>
      {s?.text ?? ""}
    </div>
  );
  const rows = shown.map((r, i) =>
    r.kind === "hunk" ? (
      <div key={i} className="sd-row hunk">
        <div className="dl hunk">@@</div>
      </div>
    ) : (
      <div key={i} className={`sd-row ${r.kind}`}>
        {cell(r.left, r.kind === "ctx" ? "ctx" : "del")}
        {cell(r.right, r.kind === "ctx" ? "ctx" : "add")}
      </div>
    ),
  );
  return [rows, all.length - shown.length];
}

/** One file's rows; `budget` lines at most (null: all). Returns the rows and what is left. */
export function fileRows(
  d: FileDiff,
  budget: number | null,
): [JSX.Element[], number] {
  const rows: JSX.Element[] = [];
  if (d.content != null && d.hunks.length === 0) {
    const lines = d.content.replace(/\n$/, "").split("\n");
    const shown = budget == null ? lines : lines.slice(0, budget);
    shown.forEach((l, i) =>
      rows.push(
        <div key={i} className="dl add">
          <span className="gut">{String(i + 1).padStart(4)} </span>+ {l}
        </div>,
      ),
    );
    return [rows, lines.length - shown.length];
  }
  const total = d.hunks.reduce((n, h) => n + h.lines.length + 1, 0);
  let used = 0;
  d.hunks.forEach((h, hi) => {
    if (budget != null && used >= budget) return;
    rows.push(
      <div key={`h${hi}`} className="dl hunk">
        {d.approximate ? "@@" : `@@ -${h.old_start} +${h.new_start} @@`}
      </div>,
    );
    used += 1;
    const lines =
      budget == null ? h.lines : h.lines.slice(0, Math.max(0, budget - used));
    let [oldN, newN] = [h.old_start, h.new_start];
    lines.forEach((line, li) => {
      const sign = line.slice(0, 1);
      if (sign === "\\") {
        rows.push(
          <div key={`${hi}.${li}`} className="dl dim">
            {line}
          </div>,
        );
        return;
      }
      const oldCol = sign === " " || sign === "-" ? String(oldN++) : "";
      const newCol = sign === " " || sign === "+" ? String(newN++) : "";
      const gutter = d.approximate
        ? ""
        : `${oldCol.padStart(4)} ${newCol.padStart(4)} `;
      const cls = sign === "+" ? "add" : sign === "-" ? "del" : "ctx";
      rows.push(
        <div key={`${hi}.${li}`} className={`dl ${cls}`}>
          <span className="gut">{gutter}</span>
          {sign === "+" || sign === "-" ? `${sign} ` : "  "}
          {line.slice(1)}
        </div>,
      );
    });
    used += lines.length;
  });
  return [rows, Math.max(0, total - used)];
}

function Block({
  d,
  call,
  open,
  side,
  selected,
  onSelect,
  onToggle,
}: {
  d: DiffEntry;
  call?: Call;
  open: boolean;
  side: boolean;
  selected: boolean;
  onSelect(): void;
  onToggle(): void;
}) {
  const state = d.running ? "running" : d.failed ? "error" : "ok";
  return (
    <div
      className={`diff-block status-${state}${selected ? " selected" : ""}`}
      data-call={d.call_id}
      onClick={onSelect}
      onDoubleClick={onToggle}
    >
      {d.files.map((f, i) => {
        const [rows, left] = (side ? sideRows : fileRows)(
          f,
          open ? null : i === 0 ? DIFF_LINES : MORE_FILE_LINES,
        );
        return (
          <div key={f.path + i} className="diff-file">
            <div className="diff-head">
              {call?.sidechain ? <span className="badge">subagent</span> : null}{" "}
              <strong>{KIND[f.kind]}</strong>{" "}
              <strong>{shortPath(f.path)}</strong>{" "}
              <span className="diff-plus">+{f.added}</span>{" "}
              <span className="diff-minus">−{f.removed}</span>
              {i === 0 && d.running ? (
                <span className="status-running"> ◐ running</span>
              ) : null}
              {i === 0 && d.failed ? (
                <span className="status-error"> ✗ not applied</span>
              ) : null}
              {i === 0 &&
              !d.running &&
              !d.failed &&
              call?.duration_ms != null ? (
                <span className="dim"> {duration(call.duration_ms)}</span>
              ) : null}
              {i === 0 && d.user_modified ? (
                <span className="status-input">
                  {" "}
                  ✎ you changed this file after Claude's edit
                </span>
              ) : null}
            </div>
            {i === 0 && d.tool === "Bash" && call?.command ? (
              <div className="dim">
                $ {call.command.trim().split("\n")[0].slice(0, 150)}
              </div>
            ) : null}
            {i === 0 && d.failed && call ? (
              <div className="status-error">
                {(call.output_head[0] ?? call.output_tail[0] ?? "").slice(
                  0,
                  200,
                )}
              </div>
            ) : null}
            <div className={side ? "diff-lines side" : "diff-lines"}>
              {rows}
            </div>
            {left ? (
              <div className="dim">… {left} more lines · Enter to expand</div>
            ) : null}
          </div>
        );
      })}
      {d.more_files > 0 ? (
        <div className="dim">… and {d.more_files} more changed files</div>
      ) : null}
    </div>
  );
}

const searchText = (d: DiffEntry, call?: Call) =>
  [
    ...d.files.flatMap((f) => [
      f.path,
      f.content ?? "",
      ...f.hunks.flatMap((h) => h.lines),
    ]),
    call?.command ?? "",
  ]
    .join("\n")
    .toLowerCase();

function Full(props: PaneProps) {
  const diffs = useDiffs();
  const dropped = useDropped("diffs");
  const calls = useCallsById();
  const turns = useBoard((s) => s.slices.turns ?? null);
  // every block open or closed (the button), with per-block exceptions (Enter)
  const [openAll, setOpenAll] = useState(false);
  const [open, setOpen] = useState<Map<number, boolean>>(new Map());
  const isOpen = (seq: number) => open.get(seq) ?? openAll;
  const [cursor, setCursor] = useState<string | null>(null);
  const filter = props.filter.toLowerCase();
  const shown = useMemo(
    () =>
      filter
        ? diffs.filter((d) => searchText(d, calls[d.call_id]).includes(filter))
        : diffs,
    [diffs, calls, filter],
  );
  const preview = usePreview();
  const divider = useNewDivider(shown.length, props.following);
  // a file selected elsewhere (the files pane): its last change; else the general rule
  const { reveal, flash, mine, missing } = useJump(
    shown,
    props.selection,
    undefined,
    (d, sel) =>
      !!sel.file &&
      sel.src === "files" &&
      d.files.some((f) => f.path === sel.file),
  );
  const sel = props.selection;
  useEffect(() => {
    // the reference's notice: the turn exists but changed no file
    const known = entries<{ turn: number }>(turns).some(
      (t) => t.turn === sel?.turn,
    );
    if (!sel || !props.visible) return;
    if (olderThanKept(diffs, dropped, sel)) notify(tooOld(sel.turn));
    else if (missing && known) notify(`no file changes in turn ${sel.turn}`);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sel]);
  const current = currentOf(
    shown,
    reveal,
    shown.find((d) => d.call_id === cursor),
  );
  const [top, setTop] = useState(0);
  const headTurn =
    top > 0 && shown[top] && shown[top - 1]?.turn === shown[top].turn
      ? shown[top].turn
      : null;
  // the arrows keep the entry in view (a jump from elsewhere goes to the top)
  const [goto, setGoto] = useState<number | null>(null);
  const stepEntry = (by: number) => {
    const i = current ? shown.indexOf(current) : -1;
    const d = shown[Math.min(Math.max(0, i + by), shown.length - 1)];
    if (!d) return;
    setCursor(d.call_id);
    const sel = { turn: d.turn, call: d.call_id, seq: d.seq };
    mine(sel);
    props.select(sel);
    props.pause();
    setGoto(shown.indexOf(d));
  };
  usePaneKey("next_entry", () => stepEntry(1));
  usePaneKey("prev_entry", () => stepEntry(-1));
  const toggle = useCallback(
    (d: DiffEntry) => {
      setOpen((m) => new Map(m).set(d.seq, !(m.get(d.seq) ?? openAll)));
      props.pause();
    },
    [props, openAll],
  );
  usePaneKey("sync", () => {
    if (!current) return;
    const sel = { turn: current.turn, seq: current.seq, call: current.call_id };
    mine(sel);
    props.select(sel);
  });
  usePaneKey("expand", () => current && toggle(current));
  // phase 9.4c: side by side or unified, kept in the leaf's args (saved with the layout)
  const side = Boolean(props.args.side);
  usePaneKey("diff_side", () =>
    props.setArgs({ ...props.args, side: !props.args.side }),
  );
  // phase 9.4b: the change's file at its first changed line
  const api = useBoardApi();
  usePaneKey("open_editor", () => {
    const f = current?.files[0];
    if (f) openInEditor(api, f.path, f.hunks[0] ? firstChanged(f.hunks[0]) : 1);
  });
  usePaneKey(
    "copy",
    () => current && props.copy(current.files.map((f) => f.path).join("\n")),
  );
  usePaneKey(
    "copy_more",
    () =>
      current &&
      props.copy(
        current.files
          .map((f) =>
            f.content != null && f.hunks.length === 0
              ? f.content
              : [
                  `--- ${f.path}`,
                  `+++ ${f.path}`,
                  ...f.hunks.flatMap((h) => [
                    `@@ -${h.old_start} +${h.new_start} @@`,
                    ...h.lines,
                  ]),
                ].join("\n"),
          )
          .join("\n"),
      ),
  );
  if (diffs.length === 0) return <div className="dim">No file changes yet</div>;
  return (
    <div className="diffs-full">
      <OlderNote dropped={dropped} />
      <div className="pane-tools">
        <span />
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
        keyOf={(d) => d.call_id}
        following={props.following}
        dividerAt={divider}
        reveal={reveal ?? goto}
        revealAlign={reveal != null ? "start" : "auto"}
        flash={flash}
        onScrollUp={props.pause}
        onBottom={props.follow}
        onTop={setTop}
        estimate={160}
        render={(d, i) => (
          <>
            {i === 0 || shown[i - 1].turn !== d.turn ? (
              <TurnBar
                turn={d.turn}
                preview={preview(d.turn)}
                onSelect={() => {
                  props.select({ turn: d.turn, src: "turns" });
                  props.pause();
                }}
              />
            ) : null}
            <Block
              d={d}
              call={calls[d.call_id]}
              open={isOpen(d.seq)}
              side={side}
              selected={isSelected(
                props.selection,
                d.turn,
                d.call_id,
                d.files.map((f) => f.path),
              )}
              onToggle={() => toggle(d)}
              onSelect={() => {
                setCursor(d.call_id);
                const sel = { turn: d.turn, call: d.call_id, seq: d.seq };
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

export default definePane({ manifest, Full, Counters });
