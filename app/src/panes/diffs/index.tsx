// Diffs (Appendix D; the reference's diffs pane). Tile: the files changed this turn with
// +/−, a running edit marked. Full: every change as a unified diff, coloured by line,
// under a bar per turn; collapsed blocks show the first 24 lines (8 for further files),
// Enter or a double-click expands; running, not applied, and "you changed this file".
import { useCallback, useEffect, useMemo, useState } from "react";

import { duration } from "../../lib/format";
import { useNewDivider } from "../../lib/follow";
import { DEFAULT_KEYS } from "../../lib/keys";
import { usePaneKey } from "../../lib/paneKeys";
import { isSelected, useJump } from "../../lib/jump";
import { TileMark, tileTurn } from "../../lib/tileTurn";
import { TurnBar, usePreview } from "../../lib/TurnBar";
import { notify } from "../../lib/notice";
import { useEntries } from "../../lib/slice";
import { VirtualList } from "../../lib/VirtualList";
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
  tileThreshold: { w: 420, h: 260 },
  keys: DEFAULT_KEYS.filter((k) => k.id === "expand" || k.id === "sync"),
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
  const files = new Set(
    diffs.filter((d) => !d.failed).flatMap((d) => d.files.map((f) => f.path)),
  );
  return files.size ? <span>{files.size} files</span> : null;
}

function Tile(props: PaneProps) {
  const diffs = useDiffs();
  const selected = tileTurn(props);
  const turn = selected ?? (diffs.length ? diffs[diffs.length - 1].turn : 0);
  // per file this turn: its +/−, and whether an edit of it is still running
  const files = new Map<
    string,
    { added: number; removed: number; running: boolean }
  >();
  for (const d of diffs.filter((x) => x.turn === turn && !x.failed))
    for (const f of d.files) {
      const cur = files.get(f.path) ?? { added: 0, removed: 0, running: false };
      files.set(f.path, {
        added: cur.added + f.added,
        removed: cur.removed + f.removed,
        running: cur.running || d.running,
      });
    }
  const pick = (path: string) => () => {
    const d = [...diffs]
      .reverse()
      .find((x) => x.turn === turn && x.files.some((f) => f.path === path));
    if (d) props.select({ turn, seq: d.seq, call: d.call_id, file: path });
    props.pause();
  };
  if (files.size === 0)
    return (
      <div className="diffs-tile">
        {selected != null ? <TileMark turn={selected} /> : null}
        <div className="dim">
          {selected != null
            ? "No file changes in this turn"
            : "No file changes yet"}
        </div>
      </div>
    );
  return (
    <div className="diffs-tile">
      {selected != null ? (
        <TileMark turn={selected} />
      ) : (
        <div className="dim">turn {turn}</div>
      )}
      {[...files].slice(-6).map(([path, f]) => (
        <div
          key={path}
          className={f.running ? "status-running" : ""}
          onClick={pick(path)}
        >
          {f.running ? "◐ " : ""}
          {shortPath(path, 2)} <span className="diff-plus">+{f.added}</span>{" "}
          <span className="diff-minus">−{f.removed}</span>
        </div>
      ))}
    </div>
  );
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
  selected,
  onSelect,
  onToggle,
}: {
  d: DiffEntry;
  call?: Call;
  open: boolean;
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
        const [rows, left] = fileRows(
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
            <div className="diff-lines">{rows}</div>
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
    if (missing && sel && props.visible && known)
      notify(`no file changes in turn ${sel.turn}`);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sel]);
  const current =
    shown.find((d) => d.call_id === cursor) ?? shown[shown.length - 1];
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
      <VirtualList
        items={shown}
        keyOf={(d) => d.call_id}
        following={props.following}
        dividerAt={divider}
        reveal={reveal}
        flash={flash}
        onScrollUp={props.pause}
        onBottom={props.follow}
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

export default definePane({ manifest, Tile, Full, Counters });
