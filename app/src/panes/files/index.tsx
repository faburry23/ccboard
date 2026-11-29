// Files (Appendix D; the reference's files pane): the files Claude touched this session
// as a tree, marked with what it did: ✎N edited N times, + created, $N changed by
// commands, r read. Tile: changed and only-read counts, the last three files touched.
// Full: the tree (t: changed files only), and for the selected file its changes as
// diffs or (h) its versions; y copies @path, Y the full path.
import { useMemo, useState } from "react";

import { DEFAULT_KEYS } from "../../lib/keys";
import { usePaneKey } from "../../lib/paneKeys";
import { useEntries } from "../../lib/slice";
import { useBoard } from "../../store/store";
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

/** The files grouped by folder, folders and files sorted by name. */
export function tree(files: Touched[], root: string): [string, Touched[]][] {
  const by = new Map<string, Touched[]>();
  for (const f of files) {
    const r = rel(f.path, root);
    const dir = r.includes("/") ? r.slice(0, r.lastIndexOf("/")) : "";
    by.set(dir, [...(by.get(dir) ?? []), f]);
  }
  return [...by.entries()]
    .sort((a, b) => a[0].localeCompare(b[0]))
    .map(([d, fs]) => [d, fs.sort((a, b) => a.path.localeCompare(b.path))]);
}

const name = (p: string) => p.slice(p.lastIndexOf("/") + 1);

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

function Full(props: PaneProps) {
  const files = useFiles();
  const root = useBoard((s) => s.session?.cwd ?? "");
  const [onlyChanged, setOnlyChanged] = useState(false);
  const [history, setHistory] = useState(false);
  const [picked, setPicked] = useState<string | null>(null);
  usePaneKey("files_touched", () => setOnlyChanged((v) => !v));
  usePaneKey("files_history", () => setHistory((v) => !v));
  const filter = props.filter.toLowerCase();
  const shown = useMemo(
    () =>
      files.filter(
        (f) =>
          (!onlyChanged || changed(f)) &&
          (!filter || f.path.toLowerCase().includes(filter)),
      ),
    [files, onlyChanged, filter],
  );
  const current =
    files.find((f) => f.path === picked) ??
    [...shown].sort((a, b) => b.last_seq - a.last_seq)[0];
  usePaneKey(
    "copy",
    () => current && props.copy(`@${rel(current.path, root)}`),
  );
  usePaneKey("copy_more", () => current && props.copy(current.path));
  if (files.length === 0)
    return <div className="dim">No files touched yet</div>;
  return (
    <div className="files-full">
      <div className="dim">
        {onlyChanged
          ? "changed files only · t for all"
          : "every file touched · t for changed only"}
        {" · "}
        {history ? "versions · h for changes" : "changes · h for versions"}
      </div>
      <div className="files-split">
        <div className="files-tree">
          {tree(shown, root).map(([dir, fs]) => (
            <div key={dir}>
              {dir ? <div className="dim files-dir">{dir}/</div> : null}
              {fs.map((f) => (
                <div
                  key={f.path}
                  className={`files-file${current?.path === f.path ? " selected" : ""}`}
                  data-path={f.path}
                  style={{ paddingLeft: dir ? 12 : 0 }}
                  onClick={() => {
                    setPicked(f.path);
                    props.select({ turn: f.last_turn, file: f.path });
                    props.pause();
                  }}
                >
                  {name(f.path)} <span className="c-edit">{marks(f)}</span>
                </div>
              ))}
            </div>
          ))}
        </div>
        <div className="files-detail">
          {current ? (
            <>
              <div>
                <strong>{rel(current.path, root)}</strong>
              </div>
              {history ? (
                <Versions
                  f={current}
                  onSelect={(turn) =>
                    props.select({ turn, file: current.path })
                  }
                />
              ) : (
                <Changes path={current.path} />
              )}
            </>
          ) : null}
        </div>
      </div>
    </div>
  );
}

export default definePane({ manifest, Tile, Full, Counters });
