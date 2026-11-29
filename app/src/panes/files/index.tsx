// Files (Appendix D; the reference's files pane): the project tree, marked with what
// Claude did to each file this session: ✎N edited N times, + created, $N changed by
// commands, r read. Tile: changed and only-read counts, the last three files touched.
// Full: the tree (t: touched files only) and, for the selected file, a preview read from
// the project folder, or (v) its changes this session, or (h) its versions; y copies
// @path, Y the full path. The server lists and reads the folder only while asked.
import { useEffect, useMemo, useState } from "react";

import { DEFAULT_KEYS, hint } from "../../lib/keys";
import { usePaneKey } from "../../lib/paneKeys";
import { VirtualList } from "../../lib/VirtualList";
import { useBoardApi } from "../../shell/context";
import { useEntries } from "../../lib/slice";
import { useBoard } from "../../store/store";
import { useUi } from "../../store/ui";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";
import type { DiffEntry } from "../diffs";

export interface FileVersion {
  turn: number;
  seq: number;
  call_id: string;
  kind: string;
  added: number;
  removed: number;
  user_modified: boolean;
}
export interface Touched {
  path: string;
  reads: number;
  edits: number;
  by_command: number;
  created: boolean;
  last_seq: number;
  last_turn: number;
  versions: FileVersion[];
}

const manifest: PaneManifest = {
  timeline: false,
  id: "files",
  title: "Files",
  kind: "passive",
  slices: ["files", "diffs", "session"],
  tileThreshold: { w: 420, h: 260 },
  keys: DEFAULT_KEYS.filter((k) =>
    ["files_touched", "files_history"].includes(k.id),
  ),
};

const useFiles = () => useEntries<Touched>("files");
const changed = (f: Touched) => f.edits + f.by_command > 0 || f.created;

/** "✎2 + $1 r": what Claude did to the file. */
export function marks(f: Touched): string {
  const out: string[] = [];
  if (f.edits) out.push(`✎${f.edits}`);
  if (f.created) out.push("+");
  if (f.by_command) out.push(`$${f.by_command}`);
  if (f.reads && !changed(f)) out.push("r");
  return out.join(" ");
}

function rel(path: string, root: string): string {
  const r = root.replace(/\/+$/, "");
  return r && path.startsWith(r + "/") ? path.slice(r.length + 1) : path;
}

function Counters() {
  const files = useFiles();
  const n = files.filter(changed).length;
  return n ? <span>{n} changed</span> : null;
}

function Tile() {
  const files = useFiles();
  const root = useBoard((s) => s.session?.cwd ?? "");
  if (files.length === 0)
    return <div className="dim">No files touched yet</div>;
  const n = files.filter(changed).length;
  const last = [...files].sort((a, b) => b.last_seq - a.last_seq).slice(0, 3);
  return (
    <div className="files-tile">
      <div>
        {n} changed · {files.length - n} only read
      </div>
      {last.map((f) => (
        <div key={f.path}>
          <span className="c-edit">{marks(f)}</span> {rel(f.path, root)}
        </div>
      ))}
    </div>
  );
}

function Changes({ path }: { path: string }) {
  const diffs = useEntries<DiffEntry>("diffs");
  const mine = diffs.filter((d) => d.files.some((f) => f.path === path));
  if (mine.length === 0)
    return <div className="dim">no changes this session (only read)</div>;
  return (
    <div className="file-changes">
      {mine.map((d) =>
        d.files
          .filter((f) => f.path === path)
          .map((f, i) => (
            <div key={`${d.call_id}:${i}`} className="file-change">
              <div className="dim">
                turn {d.turn} · {f.kind}{" "}
                <span className="diff-plus">+{f.added}</span>{" "}
                <span className="diff-minus">−{f.removed}</span>
                {d.failed ? (
                  <span className="status-error"> ✗ not applied</span>
                ) : null}
              </div>
              <div className="diff-lines">
                {f.content != null && f.hunks.length === 0
                  ? f.content
                      .replace(/\n$/, "")
                      .split("\n")
                      .map((l, j) => (
                        <div key={j} className="dl add">
                          + {l}
                        </div>
                      ))
                  : f.hunks.flatMap((h, hi) => [
                      <div key={`h${hi}`} className="dl hunk">
                        @@ -{h.old_start} +{h.new_start} @@
                      </div>,
                      ...h.lines.map((l, li) => (
                        <div
                          key={`${hi}.${li}`}
                          className={`dl ${l[0] === "+" ? "add" : l[0] === "-" ? "del" : "ctx"}`}
                        >
                          {l}
                        </div>
                      )),
                    ])}
              </div>
            </div>
          )),
      )}
    </div>
  );
}

function Versions({
  f,
  onSelect,
}: {
  f: Touched;
  onSelect(turn: number): void;
}) {
  return (
    <div className="file-versions">
      <strong>versions this session ({f.versions.length})</strong>
      {f.versions.map((v, i) => (
        <div
          key={v.call_id + i}
          className="file-version"
          onClick={() => onSelect(v.turn)}
        >
          {i + 1}. turn {v.turn} · {v.kind}{" "}
          <span className="diff-plus">+{v.added}</span>{" "}
          <span className="diff-minus">−{v.removed}</span>
          {v.user_modified ? (
            <span className="status-input"> ✎ you changed it after</span>
          ) : null}
        </div>
      ))}
    </div>
  );
}

/** One row of the tree: a folder or a file (with what Claude did to it, if anything). */
interface Row {
  kind: "dir" | "file";
  path: string;
  label: string;
  depth: number;
  touch?: Touched;
}

/** The tree as rows, folders before their files, sorted by name. */
export function rows(
  paths: string[],
  root: string,
  touched: Map<string, Touched>,
): Row[] {
  const out: Row[] = [];
  const seen = new Set<string>();
  const sorted = [...paths].sort((a, b) =>
    rel(a, root).localeCompare(rel(b, root)),
  );
  for (const p of sorted) {
    const parts = rel(p, root).split("/");
    for (let i = 1; i < parts.length; i++) {
      const dir = parts.slice(0, i).join("/");
      if (!seen.has(dir)) {
        seen.add(dir);
        out.push({
          kind: "dir",
          path: dir,
          label: `${parts[i - 1]}/`,
          depth: i - 1,
        });
      }
    }
    out.push({
      kind: "file",
      path: p,
      label: parts[parts.length - 1],
      depth: parts.length - 1,
      touch: touched.get(p),
    });
  }
  return out;
}

/** The project's files, asked for while the pane is on screen and after changes. */
function useProject(
  visible: boolean,
): { root: string; paths: string[]; truncated: boolean } | null {
  const api = useBoardApi();
  const project = useBoard((s) => s.project);
  const connected = useBoard((s) => s.connection === "open");
  const session = useBoard((s) => s.session?.id ?? null);
  const files = useFiles();
  const changes = files.filter(changed).length;
  useEffect(() => {
    if (visible && connected && session)
      api.send({ type: "project_files", sub: "main" });
  }, [api, visible, connected, session, changes]);
  return project;
}

function Preview({ path, visible }: { path: string; visible: boolean }) {
  const api = useBoardApi();
  const file = useBoard((s) => s.file);
  const version = useFiles().find((f) => f.path === path)?.versions.length ?? 0;
  useEffect(() => {
    if (visible) api.send({ type: "file_read", sub: "main", path });
  }, [api, path, visible, version]);
  if (!file || file.path !== path) return <div className="dim">reading…</div>;
  return (
    <>
      {file.note ? <div className="dim">{file.note}</div> : null}
      {file.content != null ? (
        <pre className="file-preview">{file.content}</pre>
      ) : null}
    </>
  );
}

function Full(props: PaneProps) {
  const touchedList = useFiles();
  const touched = useMemo(
    () => new Map(touchedList.map((f) => [f.path, f])),
    [touchedList],
  );
  const sessionRoot = useBoard((s) => s.session?.cwd ?? "");
  const project = useProject(props.visible);
  const root = project?.root ?? sessionRoot;
  const [touchedOnly, setTouchedOnly] = useState(false);
  const [view, setView] = useState<"file" | "changes" | "versions">("file");
  const [picked, setPicked] = useState<string | null>(null);
  const [copied, setCopied] = useState<string | null>(null);
  // a selection made elsewhere selects the file the clicked entry was about (additions 1.3)
  const sel = props.selection;
  useEffect(() => {
    if (!sel || sel.src === "files") return;
    const hit =
      (sel.file && touched.has(sel.file) ? sel.file : null) ??
      touchedList.find((f) =>
        f.versions.some(
          (v) => (sel.call && v.call_id === sel.call) || v.seq === sel.seq,
        ),
      )?.path ??
      touchedList.find((f) => sel.seq != null && f.last_seq === sel.seq)?.path;
    if (hit) setPicked(hit);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [sel]);
  const keys = useUi((s) => s.keys);
  usePaneKey("files_touched", () => setTouchedOnly((v) => !v));
  usePaneKey("files_view", () =>
    setView((v) => (v === "file" ? "changes" : "file")),
  );
  usePaneKey("files_history", () =>
    setView((v) => (v === "versions" ? "file" : "versions")),
  );
  const filter = props.filter.toLowerCase();
  const paths = useMemo(() => {
    const all = new Set([...(project?.paths ?? []), ...touched.keys()]);
    return [...all].filter(
      (p) =>
        (!touchedOnly || touched.has(p)) &&
        (!filter || p.toLowerCase().includes(filter)),
    );
  }, [project, touched, touchedOnly, filter]);
  const list = useMemo(
    () => rows(paths, root, touched),
    [paths, root, touched],
  );
  const newest =
    [...touchedList].sort((a, b) => b.last_seq - a.last_seq)[0]?.path ?? null;
  const current = picked ?? newest;
  const currentTouch = current ? touched.get(current) : undefined;
  usePaneKey("copy", () => {
    if (!current) return;
    props.copy(`@${rel(current, root)}`);
    setCopied(current);
  });
  usePaneKey("copy_more", () => {
    if (!current) return;
    props.copy(current);
    setCopied(current);
  });
  return (
    <div className="files-full">
      <div className="dim">
        {touchedOnly
          ? "touched files · t for all"
          : "project · t for touched only"}
        {" · "}
        {view === "file"
          ? "file · v for changes"
          : view === "changes"
            ? "changes · v for file"
            : "versions · h to leave"}
        {` · double-click or ${hint("copy_more", keys)} copies the path, ${hint("copy", keys)} @path`}
        {project?.truncated ? " · the list stops at 20,000 files" : ""}
      </div>
      <div className="files-split">
        <div className="files-tree">
          <VirtualList
            items={list}
            keyOf={(r) => `${r.kind}:${r.path}`}
            following={false}
            dividerAt={null}
            onScrollUp={() => {}}
            onBottom={() => {}}
            estimate={20}
            render={(r) =>
              r.kind === "dir" ? (
                <div
                  className="dim files-dir"
                  style={{ paddingLeft: r.depth * 12 }}
                >
                  {r.label}
                </div>
              ) : (
                <div
                  className={`files-file${current === r.path ? " selected" : ""}${r.touch ? "" : " untouched"}`}
                  data-path={r.path}
                  style={{ paddingLeft: r.depth * 12 }}
                  onClick={() => {
                    setPicked(r.path);
                    // the other panes show this file's last change (diffs: every change of it)
                    const last = r.touch?.versions[r.touch.versions.length - 1];
                    if (r.touch)
                      props.select({
                        turn: last?.turn ?? r.touch.last_turn,
                        file: r.path,
                        call: last?.call_id ?? null,
                      });
                    props.pause();
                  }}
                  onDoubleClick={() => {
                    props.copy(r.path);
                    setCopied(r.path);
                  }}
                  title="double-click copies the full path"
                >
                  {r.label}
                  {r.touch ? (
                    <span className="c-edit"> {marks(r.touch)}</span>
                  ) : null}
                </div>
              )
            }
          />
        </div>
        <div className="files-detail">
          {current ? (
            <>
              <div>
                <strong>{rel(current, root)}</strong>
                {copied === current ? (
                  <span className="dim"> · path copied</span>
                ) : null}
              </div>
              {view === "versions" ? (
                currentTouch ? (
                  <Versions
                    f={currentTouch}
                    onSelect={(turn) => props.select({ turn, file: current })}
                  />
                ) : (
                  <div className="dim">
                    no versions: Claude did not change it this session
                  </div>
                )
              ) : view === "changes" ? (
                <Changes path={current} />
              ) : (
                <Preview path={current} visible={props.visible} />
              )}
            </>
          ) : (
            <div className="dim">select a file</div>
          )}
        </div>
      </div>
    </div>
  );
}

export default definePane({ manifest, Tile, Full, Counters });
