// Cost (Appendix D; the reference's cost pane: what `/cost` shows, live). Tile: the total
// cost and the context gauge with the compaction forecast. Full: the four /cost lines
// (cost with the estimate since Claude Code last saved it, API and wall time, lines
// added and removed), the per-model table, the gauge, tokens per turn as a sparkline,
// and the newest turns' tokens. Both show their blocks by priority, as many as fit
// (9.8c): total; context; models; tokens per turn; API and wall time; lines; turns.
import { duration, money } from "../../lib/format";
import { Gauge, Sparkline } from "../../lib/instruments";
import { fit, present, ShowsMore } from "../../lib/fit";
import { useEntries, useWhole } from "../../lib/slice";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";

interface Saved {
  total_usd: number;
  lines_added: number;
  lines_removed: number;
  model_usage: Record<string, Record<string, number>>;
  api_ms: number;
  wall_ms: number;
}
interface TurnTokens {
  input: number;
  output: number;
  cache_read: number;
  cache_create: number;
  calls: number;
}
interface Cost {
  saved: Saved | null;
  since_saved: number;
  total_usd: number;
  context: number;
  window: number;
  context_share: number;
  turns_to_compact: number | null;
  per_turn: Record<string, TurnTokens>;
}

/** Share of the window at which Claude Code compacts on its own (state/cost.rs). */
export const AUTOCOMPACT_SHARE = 0.92;
/** Turns listed in the full view. */
export const RECENT_TURNS = 25;

const manifest: PaneManifest = {
  timeline: false,
  id: "cost",
  title: "Cost",
  kind: "passive",
  slices: ["cost", "turns"],
  tileThreshold: { w: 380, h: 220 },
  keys: [],
};

export const tokens = (n: number) =>
  n >= 1_000_000
    ? `${(n / 1e6).toFixed(1)}M`
    : n >= 1000
      ? `${(n / 1e3).toFixed(1)}k`
      : String(n);

const useCost = () => useWhole<Cost>("cost");

/** "≈ $4.21" when part of it is an estimate, else "$4.21". */
function total(c: Cost): string {
  return c.since_saved >= 0.005
    ? `≈ ${money(c.total_usd)}`
    : money(c.total_usd);
}

function Forecast({ c }: { c: Cost }) {
  if (c.turns_to_compact == null) return null;
  if (c.turns_to_compact === 0)
    return <div className="status-input">compaction is close</div>;
  const n = c.turns_to_compact;
  return (
    <div className="dim">
      ≈ {n} turn{n === 1 ? "" : "s"} to auto-compact at this rate
    </div>
  );
}

function Context({ c }: { c: Cost }) {
  if (!c.context) return null;
  return (
    <div className="context-now">
      <div>
        <strong>context now </strong>
        <span className="dim">
          {tokens(c.context)} / {tokens(c.window)} (
          {Math.round(c.context_share * 100)}%)
          {c.window > 200_000 ? " · assuming a 1M window" : ""}
        </span>
      </div>
      <Gauge share={c.context_share} mark={AUTOCOMPACT_SHARE} />
      <Forecast c={c} />
    </div>
  );
}

function Counters() {
  const c = useCost();
  if (!c || (!c.saved && !c.context)) return null;
  return (
    <span>
      {total(c)}
      {c.context ? ` · ${Math.round(c.context_share * 100)} %` : ""}
    </span>
  );
}

/** Rows a block takes, in CSS px (9.8c): a line of body text, a table row. */
const LINE = 20;
const ROW = 22;

function Tile(props: PaneProps) {
  const c = useCost();
  if (!c || (!c.saved && !c.context))
    return <div className="dim">No cost data yet</div>;
  // the full view's first blocks at a small size: the total, then the context bar
  const shown = fit(
    props.size,
    present([
      { key: "total", h: 34 },
      !!c.context && { key: "context", h: 60 },
    ]),
  );
  return (
    <div className="cost-tile">
      <ShowsMore when />
      <div className="cost-total" data-block="total">
        {total(c)}
      </div>
      {shown.includes("context") ? (
        <div data-block="context">
          <Context c={c} />
        </div>
      ) : null}
    </div>
  );
}

function Full(props: PaneProps) {
  const c = useCost();
  const turns = useEntries<{ turn: number; preview: string }>("turns");
  if (!c || (!c.saved && !c.context))
    return (
      <div className="dim">
        No cost data yet. Claude Code writes it after the first turn.
      </div>
    );
  const s = c.saved;
  const perTurn = Object.entries(c.per_turn)
    .map(([t, u]) => [Number(t), u] as const)
    .sort((a, b) => a[0] - b[0]);
  const recent = perTurn.slice(-RECENT_TURNS);
  const preview = (t: number) => turns.find((x) => x.turn === t)?.preview ?? "";
  const models = s ? Object.entries(s.model_usage) : [];
  // 9.8c: by priority, as many as fit from the top; a bigger pane shows more
  const blocks = present([
    {
      key: "total",
      h: (w) => (w < 520 && c.since_saved >= 0.005 ? 2 : 1) * ROW,
    },
    !!c.context && {
      key: "context",
      h: LINE + 14 + (c.turns_to_compact != null ? LINE : 0),
    },
    models.length > 0 && { key: "models", h: ROW * (models.length + 1) + 8 },
    perTurn.length > 0 && { key: "spark", h: LINE + 4 + 36 },
    !!s && { key: "time", h: ROW * 2 },
    !!s && { key: "lines", h: ROW },
    recent.length > 0 && { key: "turns", h: ROW * (recent.length + 1) + 8 },
  ]);
  const shown = new Set(fit(props.size, blocks));
  return (
    <div className="cost-full">
      <ShowsMore when={shown.size < blocks.length} />
      <table className="cost-lines" data-block="total">
        <tbody>
          <tr>
            <th>Total cost:</th>
            <td>
              <strong className="diff-plus">{total(c)}</strong>
              {s && c.since_saved >= 0.005 ? (
                <span className="dim">
                  {" "}
                  ({money(s.total_usd)} saved by Claude Code + ≈
                  {money(c.since_saved)} since)
                </span>
              ) : null}
            </td>
          </tr>
        </tbody>
      </table>
      {shown.has("context") ? (
        <div data-block="context">
          <Context c={c} />
        </div>
      ) : null}
      {s && shown.has("models") ? (
        <table className="cost-models" data-block="models">
          <thead>
            <tr>
              <th>model</th>
              <th>input</th>
              <th>output</th>
              <th>cache read</th>
              <th>cache write</th>
              <th>cost</th>
            </tr>
          </thead>
          <tbody>
            {models.map(([name, u]) => (
              <tr key={name}>
                <td>{name.replace("claude-", "")}</td>
                <td>{tokens(u.inputTokens ?? 0)}</td>
                <td>{tokens(u.outputTokens ?? 0)}</td>
                <td>{tokens(u.cacheReadInputTokens ?? 0)}</td>
                <td>{tokens(u.cacheCreationInputTokens ?? 0)}</td>
                <td>{money(u.costUSD ?? 0)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : null}
      {shown.has("spark") ? (
        <div data-block="spark">
          <div className="cost-sub">
            <strong>output tokens per turn</strong>
          </div>
          <Sparkline
            values={perTurn.map(([, u]) => u.output)}
            label="output tokens per turn"
          />
        </div>
      ) : null}
      {s && shown.has("time") ? (
        <table className="cost-lines" data-block="time">
          <tbody>
            <tr>
              <th>Total duration (API):</th>
              <td>{duration(s.api_ms)}</td>
            </tr>
            <tr>
              <th>Total duration (wall):</th>
              <td>{duration(s.wall_ms)}</td>
            </tr>
          </tbody>
        </table>
      ) : null}
      {s && shown.has("lines") ? (
        <table className="cost-lines" data-block="lines">
          <tbody>
            <tr>
              <th>Total code changes:</th>
              <td>
                <span className="diff-plus">{s.lines_added} added</span>,{" "}
                <span className="diff-minus">{s.lines_removed} removed</span>
              </td>
            </tr>
          </tbody>
        </table>
      ) : null}
      {shown.has("turns") ? (
        <table className="cost-turns" data-block="turns">
          <thead>
            <tr>
              <th>turn</th>
              <th>calls</th>
              <th>output</th>
              <th>new ctx</th>
              <th>prompt</th>
            </tr>
          </thead>
          <tbody>
            {recent.map(([t, u]) => (
              <tr key={t}>
                <td>{t}</td>
                <td>{u.calls}</td>
                <td>{tokens(u.output)}</td>
                <td>{tokens(u.cache_create + u.input)}</td>
                <td className="prompt-cell">{preview(t).slice(0, 60)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      ) : null}
    </div>
  );
}

export default definePane({ manifest, Tile, Full, Counters });
