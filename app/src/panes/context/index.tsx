// Context (Appendix D; the reference's context pane): what Claude has loaded now. Tile:
// model, mode, MCP count, skills used. Full: model, mode and permissions, then MCP
// servers, instruction files, skills used and available, agents, the environment (with
// secrets seen and unknown log shapes).
import { fitHeights, ShowsMore } from "../../lib/fit";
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
      <ShowsMore when />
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

/** Rows a block takes, in CSS px (9.8c). */
const ROW = 20;
const SUB = 24;

function Section({
  title,
  rows,
  block,
  height,
}: {
  title: string;
  rows: React.ReactNode[];
  block?: string;
  /** The height it got (9.8c): a longer list scrolls in it (review PAN-11). */
  height?: number;
}) {
  return (
    <div
      className="ctx-section"
      data-block={block}
      style={
        height != null ? { maxHeight: height, overflowY: "auto" } : undefined
      }
    >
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
  // 9.8c: chosen by priority (model and mode; MCP servers; skills used; memory files;
  // agents and environment; skills available), drawn in the usual order
  const section = (rows: number) => SUB + ROW * Math.max(1, rows);
  // a list shows 3 rows at least and scrolls in what it gets (review PAN-11)
  const list = (key: string, rows: number) => ({
    key,
    h: section(rows),
    min: section(Math.min(rows, 3)),
  });
  const blocks = [
    { key: "head", h: ROW },
    list("mcp", c.mcp.length),
    list("used", c.skills_used.length),
    list("memory", c.instructions.length),
    { key: "agents", h: section(c.agents.length) + section(env.length) },
    list("skills", skills.length),
  ];
  const heights = fitHeights(props.size, blocks);
  const shown = new Set(heights.keys());
  return (
    <div className="context-full">
      <ShowsMore when={shown.size < blocks.length} />
      <div data-block="head">
        <Head c={c} />
      </div>
      {shown.has("mcp") ? (
        <Section
          block="mcp"
          title="MCP servers"
          rows={c.mcp}
          height={heights.get("mcp")}
        />
      ) : null}
      {shown.has("memory") ? (
        <Section
          block="memory"
          title="instructions loaded (CLAUDE.md, memory)"
          rows={c.instructions.map(tilde)}
          height={heights.get("memory")}
        />
      ) : null}
      {shown.has("used") ? (
        <Section
          block="used"
          title="skills used"
          rows={c.skills_used}
          height={heights.get("used")}
        />
      ) : null}
      {shown.has("skills") ? (
        <Section
          block="skills"
          title={`skills available (${c.skills.length})`}
          rows={skills}
          height={heights.get("skills")}
        />
      ) : null}
      {shown.has("agents") ? (
        <>
          <Section block="agents" title="agents" rows={c.agents} />
          <Section block="agents" title="environment" rows={env} />
        </>
      ) : null}
    </div>
  );
}

export default definePane({ manifest, Tile, Full });
