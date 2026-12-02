// Git (Appendix D; the reference's git pane). Tile: the branch, how many files are
// uncommitted (how many of them Claude changed), the commits made this session. Full:
// the branch with ahead/behind, the uncommitted files with "✎ claude", and the commits.
import { fit, ShowsMore } from "../../lib/fit";
import { parseTs } from "../../lib/format";
import { useWhole } from "../../lib/slice";
import { useBoard } from "../../store/store";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";

interface Dirty {
  status: string;
  path: string;
  claude: boolean;
}
interface Commit {
  hash: string;
  time: string;
  subject: string;
  stat: string;
}
interface Git {
  ok: boolean;
  error: string;
  branch: string;
  ahead: number;
  behind: number;
  dirty: Dirty[];
  commits: Commit[];
}

/** Uncommitted files listed before "… N more". */
export const DIRTY_SHOWN = 80;

const manifest: PaneManifest = {
  timeline: false,
  id: "git",
  title: "Git",
  kind: "passive",
  slices: ["git", "session"],
  tileThreshold: { w: 360, h: 200 },
  keys: [],
};

const useGit = () => useWhole<Git>("git");

/** "2 files, 10+, 3-" from git's "--shortstat" line. */
export function shortStat(stat: string): string {
  return stat
    .replace(/ insertions?\(\+\)/, "+")
    .replace(/ deletions?\(-\)/, "-")
    .replace(/ files? changed/, (m) =>
      m.includes("files") ? " files" : " file",
    );
}

function rel(path: string, root: string): string {
  const r = root.replace(/\/+$/, "");
  return r && path.startsWith(r + "/") ? path.slice(r.length + 1) : path;
}

function clock(ts: string): string {
  const t = parseTs(ts);
  if (t == null) return "";
  const d = new Date(t);
  return `${String(d.getHours()).padStart(2, "0")}:${String(d.getMinutes()).padStart(2, "0")}`;
}

function Branch({ g }: { g: Git }) {
  return (
    <div>
      <span className="dim">branch </span>
      <strong>{g.branch}</strong>
      {g.ahead || g.behind ? (
        <span className="status-input">
          {" "}
          ↑{g.ahead} ↓{g.behind}
        </span>
      ) : null}
    </div>
  );
}

function Counters() {
  const g = useGit();
  if (!g?.ok) return null;
  return (
    <span>{g.dirty.length ? `${g.dirty.length} uncommitted` : "clean"}</span>
  );
}

function Tile() {
  const g = useGit();
  if (!g) return <div className="dim">reading git…</div>;
  if (!g.ok)
    return <div className="dim">{g.error || "not a git repository"}</div>;
  const claude = g.dirty.filter((d) => d.claude).length;
  return (
    <div className="git-tile">
      <ShowsMore when />
      <Branch g={g} />
      <div>
        {g.dirty.length ? (
          <>
            {g.dirty.length} uncommitted
            {claude ? (
              <span className="c-edit"> · {claude} ✎ claude</span>
            ) : null}
          </>
        ) : (
          <span className="diff-plus">clean</span>
        )}
      </div>
      <div className="dim">
        {g.commits.length} commit{g.commits.length === 1 ? "" : "s"} this
        session
      </div>
    </div>
  );
}

/** Rows a block takes, in CSS px (9.8c). */
const ROW = 20;
const SUB = 28;

function Full(props: PaneProps) {
  const g = useGit();
  const root = useBoard((s) => s.session?.cwd ?? "");
  if (!g) return <div className="dim">reading git…</div>;
  if (!g.ok)
    return <div className="dim">{g.error || "not a git repository"}</div>;
  // 9.8c: by priority, as many as fit: branch and counts; uncommitted; commits
  const dirty = Math.min(g.dirty.length, DIRTY_SHOWN);
  const blocks = [
    { key: "branch", h: ROW },
    {
      key: "dirty",
      h:
        SUB +
        ROW * Math.max(1, dirty) +
        (g.dirty.length > DIRTY_SHOWN ? ROW : 0),
    },
    { key: "commits", h: SUB + ROW * Math.max(1, g.commits.length) },
  ];
  const shown = new Set(fit(props.size, blocks));
  return (
    <div className="git-full">
      <ShowsMore when={shown.size < blocks.length} />
      <div data-block="branch">
        <Branch g={g} />
      </div>
      {shown.has("dirty") ? (
        <div data-block="dirty">
          <div className="git-sub">
            <strong>uncommitted ({g.dirty.length})</strong>
          </div>
          {g.dirty.length === 0 ? <div className="diff-plus">clean</div> : null}
          {g.dirty.slice(0, DIRTY_SHOWN).map((d) => (
            <div key={d.path} className="git-row">
              <span
                className={d.status.trim() === "??" ? "dim" : "status-input"}
              >
                {d.status.padEnd(2)}{" "}
              </span>
              {rel(d.path, root)}
              {d.claude ? <span className="c-edit"> ✎ claude</span> : null}
            </div>
          ))}
          {g.dirty.length > DIRTY_SHOWN ? (
            <div className="dim">… {g.dirty.length - DIRTY_SHOWN} more</div>
          ) : null}
        </div>
      ) : null}
      {shown.has("commits") ? (
        <div data-block="commits">
          <div className="git-sub">
            <strong>commits this session ({g.commits.length})</strong>
          </div>
          {g.commits.length === 0 ? <div className="dim">none yet</div> : null}
          {g.commits.map((c) => (
            <div key={c.hash} className="git-row">
              <span className="status-input">{c.hash} </span>
              <span className="dim">{clock(c.time)} </span>
              {c.subject.slice(0, 90)}
              {c.stat ? (
                <span className="dim"> {shortStat(c.stat)}</span>
              ) : null}
            </div>
          ))}
        </div>
      ) : null}
    </div>
  );
}

export default definePane({ manifest, Tile, Full, Counters });
