// System (Appendix D): the machine while Claude works. Samples arrive once a second, and
// only while this pane is on screen (the shell asks with system_on). Tile: CPU and
// memory gauges, Claude's CPU and memory. Full: per core, memory, swap, load, and
// sparklines of CPU, memory and Claude's CPU over the last two minutes. Both show their
// blocks by priority, as many as fit (9.8c): gauges; Claude; swap and load; per core;
// the sparklines.
import { size } from "../../lib/format";
import { fit, ShowsMore } from "../../lib/fit";
import { Gauge, Sparkline } from "../../lib/instruments";
import { useBoard } from "../../store/store";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";

export interface Sample {
  cpu_per_core: number[];
  mem: { used: number; total: number };
  swap: { used: number; total: number };
  load: [number, number, number];
  claude: { cpu: number; rss: number };
}

const manifest: PaneManifest = {
  timeline: false,
  id: "system",
  title: "System",
  kind: "passive",
  slices: ["system"],
  tileThreshold: { w: 360, h: 200 },
  keys: [],
};

/** Claude's CPU as a share of the whole machine, like the gauge above it: the sample
 * counts it as a share of one core (150 % = one and a half cores busy). */
export const claudeCpu = (s: Sample) =>
  s.cpu_per_core.length ? s.claude.cpu / s.cpu_per_core.length : s.claude.cpu;

export const cpu = (s: Sample) =>
  s.cpu_per_core.length
    ? s.cpu_per_core.reduce((a, b) => a + b, 0) / s.cpu_per_core.length
    : 0;
const share = (x: { used: number; total: number }) =>
  x.total ? x.used / x.total : 0;
const pct = (n: number) => `${Math.round(n)} %`;

function useSample(): Sample | null {
  return useBoard((s) => s.system as Sample | null);
}

/** The CPU and memory gauges. */
function Gauges({ s }: { s: Sample }) {
  return (
    <div data-block="gauges">
      <div className="sys-row">
        <span className="sys-label">CPU</span> <Gauge share={cpu(s) / 100} />{" "}
        <span className="dim">{pct(cpu(s))}</span>
      </div>
      <div className="sys-row">
        <span className="sys-label">memory</span> <Gauge share={share(s.mem)} />{" "}
        <span className="dim">
          {size(s.mem.used)} / {size(s.mem.total)}
        </span>
      </div>
    </div>
  );
}

/** Claude's own share of the machine. */
function ClaudeRow({ s }: { s: Sample }) {
  return (
    <div className="sys-row" data-block="claude">
      <span className="sys-label">claude</span>{" "}
      <span title="Claude Code's own processes, as a share of the whole machine">
        {pct(claudeCpu(s))} CPU · {size(s.claude.rss) || "0B"}
      </span>
    </div>
  );
}

/** Rows a block takes, in CSS px (9.8c). */
const ROW = 22;
const SUB = 28;

function Tile(props: PaneProps) {
  const s = useSample();
  if (!s) return <div className="dim">waiting for the first sample…</div>;
  // the full view's first blocks: the gauges, then Claude's row when it fits
  const shown = fit(props.size, [
    { key: "gauges", h: ROW * 2 },
    { key: "claude", h: ROW },
  ]);
  return (
    <div className="system-tile">
      <ShowsMore when />
      <Gauges s={s} />
      {shown.includes("claude") ? <ClaudeRow s={s} /> : null}
    </div>
  );
}

/** A sparkline's height in a pane of this size: an eighth of it, 28 to 160 px (9.8b). */
export const sparkHeight = (size: { h: number }) =>
  Math.round(Math.min(160, Math.max(28, size.h / 8)));

function Full(props: PaneProps) {
  const height = sparkHeight(props.size);
  const s = useSample();
  const history = useBoard((st) => st.systemHistory as unknown as Sample[]);
  if (!s) return <div className="dim">waiting for the first sample…</div>;
  // 9.8c: by priority, as many as fit from the top
  const columns = (w: number) => Math.max(1, Math.floor((w - 16) / 124));
  const blocks = [
    { key: "gauges", h: ROW * 2 },
    { key: "claude", h: ROW },
    { key: "swapload", h: ROW * 2 },
    {
      key: "cores",
      h: (w: number) =>
        SUB + 16 * Math.ceil(s.cpu_per_core.length / columns(w)),
    },
    { key: "sparks", h: SUB + 3 * (height + 8) },
  ];
  const shown = new Set(fit(props.size, blocks));
  return (
    <div className="system-full">
      <ShowsMore when={shown.size < blocks.length} />
      <Gauges s={s} />
      {shown.has("claude") ? <ClaudeRow s={s} /> : null}
      {shown.has("swapload") ? (
        <div data-block="swapload">
          <div className="sys-row">
            <span className="sys-label">swap</span>{" "}
            <Gauge share={share(s.swap)} />{" "}
            <span className="dim">
              {size(s.swap.used) || "0B"} / {size(s.swap.total) || "0B"}
            </span>
          </div>
          <div className="sys-row">
            <span className="sys-label">load</span>{" "}
            {s.load.map((l) => l.toFixed(2)).join("  ")}
          </div>
        </div>
      ) : null}
      {shown.has("cores") ? (
        <div data-block="cores">
          <div className="sys-sub">
            <strong>per core</strong>
          </div>
          <div className="sys-cores">
            {s.cpu_per_core.map((c, i) => (
              <div
                key={i}
                className="sys-core"
                title={`core ${i + 1}: ${pct(c)}`}
              >
                <Gauge share={c / 100} />
              </div>
            ))}
          </div>
        </div>
      ) : null}
      {shown.has("sparks") ? (
        <div data-block="sparks">
          <div className="sys-sub">
            <strong>last {history.length} s</strong>
          </div>
          <div className="sys-row">
            <span className="sys-label">CPU</span>
            <Sparkline
              values={history.map(cpu)}
              label="CPU over time"
              height={height}
            />
          </div>
          <div className="sys-row">
            <span className="sys-label">memory</span>
            <Sparkline
              values={history.map((h) => share(h.mem) * 100)}
              label="memory over time"
              height={height}
            />
          </div>
          <div className="sys-row">
            <span className="sys-label">claude</span>
            <Sparkline
              values={history.map(claudeCpu)}
              label="Claude's CPU over time"
              height={height}
            />
          </div>
        </div>
      ) : null}
    </div>
  );
}

export default definePane({ manifest, Tile, Full });
