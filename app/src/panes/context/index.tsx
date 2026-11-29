// Context (Appendix D; the reference's context pane): what Claude has loaded now. Tile:
// model, mode, MCP count, skills used. Full: model, mode and permissions, then MCP
// servers, instruction files, skills used and available, agents, the environment (with
// secrets seen and unknown log shapes).
import { useWhole } from "../../lib/slice";
import { useBoard } from "../../store/store";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";

interface Context {
  model: string | null;
  model_id: string | null;
  mode: string | null;
  permission: string | null;
  mcp: string[];
  skills: string[];
  skills_used: string[];
  instructions: string[];
  agents: string[];
  environment: string[];
  secrets: number;
}

/** Skills listed before "… N more". */
export const SKILLS_SHOWN = 40;
/** Permission modes that let Claude act without asking. */
const LOOSE = ["auto", "bypassPermissions"];

const manifest: PaneManifest = {
  timeline: false,
  id: "context",
  title: "Context",
  kind: "passive",
  slices: ["context"],
  tileThreshold: { w: 360, h: 200 },
  keys: [],
};

const useContext = () => useWhole<Context>("context");

/** The home folder as "~" ("/Users/<name>" or "/home/<name>"). */
const tilde = (p: string) => p.replace(/^\/(Users|home)\/[^/]+/, "~");

function Head({ c }: { c: Context }) {
  return (
    <div>
      <span className="dim">model </span>
      <strong>{c.model ?? "?"}</strong>
      {c.model_id ? <span className="dim"> ({c.model_id})</span> : null}
      <span className="dim"> · mode </span>
      <strong>{c.mode ?? "?"}</strong>
      <span className="dim"> · permissions </span>
      <strong
        className={LOOSE.includes(c.permission ?? "") ? "status-input" : ""}
      >
        {c.permission ?? "?"}
      </strong>
    </div>
  );
}

function Tile() {
  const c = useContext();
  if (!c) return <div className="dim">nothing loaded yet</div>;
  return (
    <div className="context-tile">
      <Head c={c} />
      <div>
        {c.mcp.length} MCP server{c.mcp.length === 1 ? "" : "s"} ·{" "}
        {c.skills.length} skills
      </div>
      <div className="dim">
        {c.skills_used.length
          ? `used: ${c.skills_used.join(", ")}`
          : "no skill used yet"}
      </div>
    </div>
  );
}

function Section({ title, rows }: { title: string; rows: React.ReactNode[] }) {
  return (
    <div className="ctx-section">
      <strong>{title}</strong>
      {rows.length === 0 ? <div className="dim ctx-row">none</div> : null}
      {rows.map((r, i) => (
        <div key={i} className="ctx-row">
          {r}
        </div>
      ))}
    </div>
  );
}

function Full(props: PaneProps) {
  void props;
  const c = useContext();
  const skipped = useBoard((s) =>
    Object.values(s.skipped).reduce((a, b) => a + b, 0),
  );
  if (!c) return <div className="dim">nothing loaded yet</div>;
  const skills =
    c.skills.length > SKILLS_SHOWN
      ? [
          ...c.skills.slice(0, SKILLS_SHOWN),
          `… ${c.skills.length - SKILLS_SHOWN} more`,
        ]
      : c.skills;
  const env: React.ReactNode[] = [...c.environment];
  if (c.secrets)
    env.push(
      <span className="status-error">
        secrets in this log: {c.secrets} (errors pane; export with redaction)
      </span>,
    );
  if (skipped)
    env.push(
      <span className="status-input">
        parser: {skipped} unknown shapes (see the errors pane)
      </span>,
    );
  return (
    <div className="context-full">
      <Head c={c} />
      <Section title="MCP servers" rows={c.mcp} />
      <Section
        title="instructions loaded (CLAUDE.md, memory)"
        rows={c.instructions.map(tilde)}
      />
      <Section title="skills used" rows={c.skills_used} />
      <Section title={`skills available (${c.skills.length})`} rows={skills} />
      <Section title="agents" rows={c.agents} />
      <Section title="environment" rows={env} />
    </div>
  );
}

export default definePane({ manifest, Tile, Full });
