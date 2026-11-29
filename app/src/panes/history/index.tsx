// History (Appendix D): the other sessions that changed the selected file, from the
// database (file_history; needs recording on). Tile: how many changes and the newest.
// Full: a table of them, newest session first: when, project, turn, +/−, the prompt.
// The file is the one selected in another pane (files, diffs), else the newest changed.
import { useEffect, useMemo } from "react";

import { parseTs } from "../../lib/format";
import { useEntries } from "../../lib/slice";
import { useBoardApi } from "../../shell/context";
import { useBoard } from "../../store/store";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";
import type { Touched } from "../files";

export interface Change {
  session_id: string;
  project: string | null;
  started: string | null;
  turn: number;
  seq: number;
  path: string;
  call_id: string;
  added: number;
  removed: number;
  prompt: string;
}

const manifest: PaneManifest = {
  timeline: false,
  id: "history",
  title: "History",
  kind: "passive",
  slices: ["files", "session"],
  tileThreshold: { w: 420, h: 220 },
  keys: [],
};

/** The file the pane is about: the selected one, else the newest changed one. */
function useFile(): string | null {
  const selected = useBoard((s) => s.selection?.file ?? null);
  const files = useEntries<Touched>("files");
  const newest = useMemo(
    () =>
      [...files]
        .filter((f) => f.edits + f.by_command > 0 || f.created)
        .sort((a, b) => b.last_seq - a.last_seq)[0]?.path ?? null,
    [files],
  );
  return selected ?? newest;
}

/** Ask the server for the file's history when the file changes (while on screen). */
function useHistory(file: string | null, visible: boolean): Change[] | null {
  const api = useBoardApi();
  const reply = useBoard((s) => s.fileHistory);
  const connected = useBoard((s) => s.connection === "open");
  useEffect(() => {
    if (file && visible && connected)
      api.send({ type: "file_history", sub: "main", path: file, limit: 50 });
  }, [api, file, visible, connected]);
  return reply && reply.path === file ? (reply.rows as Change[]) : null;
}

const name = (p: string) => p.slice(p.lastIndexOf("/") + 1);
const day = (ts: string | null) => {
  const t = parseTs(ts);
  return t == null ? "" : new Date(t).toISOString().slice(0, 10);
};
const projectName = (p: string | null) =>
  (p ?? "").split("/").filter(Boolean).pop() ?? "";

function Tile(props: PaneProps) {
  const file = useFile();
  const rows = useHistory(file, props.visible);
  if (!file) return <div className="dim">No file selected or changed yet</div>;
  return (
    <div className="history-tile">
      <div>
        <strong>{name(file)}</strong>
      </div>
      {rows == null ? (
        <div className="dim">looking…</div>
      ) : rows.length === 0 ? (
        <div className="dim">no other session changed it</div>
      ) : (
        <>
          <div>
            {rows.length} change{rows.length === 1 ? "" : "s"} in{" "}
            {new Set(rows.map((r) => r.session_id)).size} session
            {new Set(rows.map((r) => r.session_id)).size === 1 ? "" : "s"}
          </div>
          <div className="dim">
            newest {day(rows[0].started)} · {rows[0].prompt.slice(0, 80)}
          </div>
        </>
      )}
    </div>
  );
}

function Full(props: PaneProps) {
  const file = useFile();
  const rows = useHistory(file, props.visible);
  if (!file) return <div className="dim">No file selected or changed yet</div>;
  return (
    <div className="history-full">
      <div>
        <strong>{file}</strong>
        <span className="dim"> · other sessions that changed it</span>
      </div>
      {rows == null ? (
        <div className="dim">looking… (the history needs recording on)</div>
      ) : rows.length === 0 ? (
        <div className="dim">no other session changed it</div>
      ) : (
        <table className="history-table">
          <thead>
            <tr>
              <th>date</th>
              <th>project</th>
              <th>turn</th>
              <th>+/−</th>
              <th>prompt</th>
            </tr>
          </thead>
          <tbody>
            {rows.map((r) => (
              <tr key={`${r.session_id}:${r.seq}`} title={r.session_id}>
                <td>{day(r.started)}</td>
                <td>{projectName(r.project)}</td>
                <td>{r.turn}</td>
                <td>
                  <span className="diff-plus">+{r.added}</span>{" "}
                  <span className="diff-minus">−{r.removed}</span>
                </td>
                <td className="prompt-cell">{r.prompt.slice(0, 80)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
    </div>
  );
}

export default definePane({ manifest, Tile, Full });
