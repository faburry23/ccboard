// Plot (PLAN 3.5, step 5.2; Appendix D): one series over the turns, live, with uPlot.
// Pick a series: output tokens per turn and context size (cost slice), cost and duration
// per turn (turns slice). The pick is kept with the layout (the leaf's args). Tile: the
// series' current value and a sparkline. Full: the chart with axes and hover values.
import { useEffect, useMemo, useRef } from "react";
import type uPlot from "uplot";
import "uplot/dist/uPlot.min.css";

import { loadUPlot } from "./chartLib";

import { money } from "../../lib/format";
import { useEntries, useWhole } from "../../lib/slice";
import { useBoard } from "../../store/store";
import { definePane } from "../definePane";
import { token } from "../games/common";
import type { PaneManifest, PaneProps } from "../types";

interface Turn {
  turn: number;
  duration_ms?: number | null;
  cost_usd?: number | null;
}
interface Cost {
  context: number;
  per_turn: Record<string, { output: number }>;
}

export interface Series {
  id: string;
  label: string;
  /** How a value reads ("1.2k", "$0.03", "4.1 s"). */
  show(v: number): string;
}

const kilo = (v: number) =>
  v >= 1000
    ? `${(v / 1000).toFixed(v >= 10_000 ? 0 : 1)}k`
    : String(Math.round(v));

export const SERIES: Series[] = [
  { id: "tokens", label: "output tokens per turn", show: kilo },
  { id: "cost", label: "cost per turn", show: (v) => money(v) },
  {
    id: "duration",
    label: "duration per turn",
    show: (v) => `${v.toFixed(1)} s`,
  },
  { id: "context", label: "context size", show: kilo },
];

const manifest: PaneManifest = {
  timeline: false,
  id: "plot",
  title: "Plot",
  kind: "passive",
  slices: ["turns", "cost"],
  tileThreshold: { w: 340, h: 200 },
  keys: [],
};

/** The points of a series: x is the turn, y the value. */
export function points(
  id: string,
  turns: Turn[],
  cost: Cost | null,
  context: [number, number][],
): [number[], number[]] {
  let pairs: [number, number][];
  if (id === "tokens")
    pairs = Object.entries(cost?.per_turn ?? {}).map(([t, u]) => [
      Number(t),
      u.output,
    ]);
  else if (id === "cost")
    pairs = turns
      .filter((t) => t.cost_usd != null)
      .map((t) => [t.turn, t.cost_usd as number]);
  else if (id === "duration")
    pairs = turns
      .filter((t) => t.duration_ms != null)
      .map((t) => [t.turn, (t.duration_ms as number) / 1000]);
  else pairs = context;
  pairs.sort((a, b) => a[0] - b[0]);
  return [pairs.map((p) => p[0]), pairs.map((p) => p[1])];
}

/** The context size by turn, sampled while the board is open (the slices keep only the
 * current size): the newest sample of each turn. */
function useContextSamples(): [number, number][] {
  const context = useBoard(
    (s) => (s.slices.cost as Cost | undefined)?.context ?? 0,
  );
  const turn = useBoard((s) =>
    Object.keys(
      ((s.slices.turns as { byKey?: object } | undefined)?.byKey ??
        {}) as object,
    ).reduce((m, k) => Math.max(m, Number(k)), 0),
  );
  const generation = useBoard((s) => s.generation);
  const samples = useRef(new Map<number, number>());
  const seen = useRef(generation);
  if (seen.current !== generation) {
    samples.current = new Map(); // another session
    seen.current = generation;
  }
  if (context > 0 && turn > 0) samples.current.set(turn, context);
  return [...samples.current.entries()];
}

function useSeries(props: PaneProps) {
  const pick = SERIES.find((s) => s.id === props.args.series) ?? SERIES[0];
  const turns = useEntries<Turn>("turns");
  const cost = useWhole<Cost>("cost");
  const context = useContextSamples();
  const data = useMemo(
    () => points(pick.id, turns, cost, context),
    // context is a fresh array each render; its content follows cost and turns
    // eslint-disable-next-line react-hooks/exhaustive-deps
    [pick.id, turns, cost],
  );
  return { pick, data };
}

/** A sparkline as an SVG path, 0..w by 0..h. */
export function sparkPath(ys: number[], w: number, h: number): string {
  if (ys.length === 0) return "";
  const max = Math.max(...ys, 0);
  const min = Math.min(...ys, 0);
  const span = max - min || 1;
  const dx = ys.length > 1 ? w / (ys.length - 1) : 0;
  return ys
    .map(
      (y, i) =>
        `${i ? "L" : "M"}${(i * dx).toFixed(1)},${(h - ((y - min) / span) * h).toFixed(1)}`,
    )
    .join(" ");
}

function Tile(props: PaneProps) {
  const { pick, data } = useSeries(props);
  const ys = data[1];
  return (
    <div className="plot-tile">
      <div className="dim">{pick.label}</div>
      <div className="plot-now">
        {ys.length ? pick.show(ys[ys.length - 1]) : "no data yet"}
      </div>
      <svg viewBox="0 0 100 24" preserveAspectRatio="none" className="spark">
        <path d={sparkPath(ys.slice(-40), 100, 24)} />
      </svg>
    </div>
  );
}

/** The legend's line under the chart (the hovered turn and value). */
const LEGEND = 32;

function Chart({ data, pick }: { data: [number[], number[]]; pick: Series }) {
  const box = useRef<HTMLDivElement>(null);
  const chart = useRef<uPlot | null>(null);
  const latest = useRef(data);
  latest.current = data;
  // a new chart when the series changes; new points only update it. uPlot is loaded
  // when a plot is first shown (it is the board's only chart, and needs a real screen)
  useEffect(() => {
    let stop: (() => void) | null = null;
    let gone = false;
    void loadUPlot().then((UPlot) => {
      if (!gone) stop = draw(UPlot);
    });
    return () => {
      gone = true;
      stop?.();
    };
    // draw only reads refs and `pick`
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [pick]);
  function draw(UPlot: typeof uPlot): (() => void) | null {
    const el = box.current;
    if (!el) return null;
    const fg = token("--fg-muted", "#a7aeba");
    const grid = token("--border", "#2a2f38");
    const axis = {
      stroke: fg,
      grid: { stroke: grid },
      ticks: { stroke: grid },
    };
    const opts: uPlot.Options = {
      width: Math.max(100, el.clientWidth),
      height: Math.max(80, el.clientHeight - LEGEND),
      legend: { show: true },
      cursor: { drag: { x: false, y: false } },
      scales: { x: { time: false } },
      axes: [
        // whole turns only
        {
          ...axis,
          label: "turn",
          incrs: [1, 2, 5, 10, 20, 50, 100, 200, 500, 1000],
        },
        { ...axis, values: (_u, vals) => vals.map((v) => pick.show(v)) },
      ],
      series: [
        { label: "turn" },
        {
          label: pick.label,
          stroke: token("--accent", "#39c5cf"),
          width: 2,
          points: { show: true },
          value: (_u, v) => (v == null ? "–" : pick.show(v)),
        },
      ],
    };
    const u = new UPlot(opts, latest.current, el);
    chart.current = u;
    const ro =
      typeof ResizeObserver === "undefined"
        ? null
        : new ResizeObserver(() =>
            u.setSize({
              width: Math.max(100, el.clientWidth),
              height: Math.max(80, el.clientHeight - LEGEND),
            }),
          );
    ro?.observe(el);
    return () => {
      ro?.disconnect();
      u.destroy();
      chart.current = null;
    };
  }
  useEffect(() => {
    chart.current?.setData(data);
  }, [data, pick]);
  return <div className="plot-chart" ref={box} />;
}

function Full(props: PaneProps) {
  const { pick, data } = useSeries(props);
  return (
    <div className="plot-full">
      <div className="pane-tools">
        <select
          aria-label="series"
          value={pick.id}
          onChange={(e) =>
            props.setArgs({ ...props.args, series: e.target.value })
          }
        >
          {SERIES.map((s) => (
            <option key={s.id} value={s.id}>
              {s.label}
            </option>
          ))}
        </select>
        <span className="dim">
          {pick.id === "context" ? "sampled while the board is open" : ""}
        </span>
      </div>
      {data[0].length ? null : <div className="dim">No data yet.</div>}
      <Chart data={data} pick={pick} />
    </div>
  );
}

export default definePane({ manifest, Tile, Full });
