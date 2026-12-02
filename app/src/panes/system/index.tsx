// System (Appendix D): the machine while Claude works. Samples arrive once a second, and
// only while this pane is on screen (the shell asks with system_on). Tile: CPU and
// memory gauges, Claude's CPU and memory. Full: per core, memory, swap, load, and
// sparklines of CPU, memory and Claude's CPU over the last two minutes.
import { size } from "../../lib/format";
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

function Meters({ s }: { s: Sample }) {
  return (
    <>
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
      <div className="sys-row">
        <span className="sys-label">claude</span>{" "}
        <span title="Claude Code's own processes, as a share of the whole machine">
          {pct(claudeCpu(s))} CPU · {size(s.claude.rss) || "0B"}
        </span>
      </div>
    </>
  );
}

function Tile() {
  const s = useSample();
  if (!s) return <div className="dim">waiting for the first sample…</div>;
  return (
    <div className="system-tile">
      <Meters s={s} />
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
  return (
    <div className="system-full">
      <Meters s={s} />
      <div className="sys-row">
        <span className="sys-label">swap</span> <Gauge share={share(s.swap)} />{" "}
        <span className="dim">
          {size(s.swap.used) || "0B"} / {size(s.swap.total) || "0B"}
        </span>
      </div>
      <div className="sys-row">
        <span className="sys-label">load</span>{" "}
        {s.load.map((l) => l.toFixed(2)).join("  ")}
      </div>
      <div className="sys-sub">
        <strong>per core</strong>
      </div>
      <div className="sys-cores">
        {s.cpu_per_core.map((c, i) => (
          <div key={i} className="sys-core" title={`core ${i + 1}: ${pct(c)}`}>
            <Gauge share={c / 100} />
          </div>
        ))}
      </div>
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
  );
}

export default definePane({ manifest, Tile, Full });
