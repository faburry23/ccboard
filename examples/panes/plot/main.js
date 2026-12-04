// Plot, rebuilt as a user pane (step 8.3): the built-in plot pane's series from the turns
// and cost slices, drawn as SVG; the pick is kept in the pane's own settings. It proves a
// user pane can do what a built-in one does with the same data.
import { connect, render } from "./pane-sdk.js";

export const SERIES = {
  tokens: ["output tokens per turn", (s) => perTurn(s.cost?.per_turn, (u) => u.output)],
  cost: ["cost per turn", (s) => fromTurns(s.turns, (t) => t.cost_usd)],
  // a running turn has no duration yet: left out, not plotted at 0 (review PAN-17)
  duration: [
    "duration per turn (s)",
    (s) => fromTurns(s.turns, (t) => (t.duration_ms == null ? null : t.duration_ms / 1000)),
  ],
};

function perTurn(map, value) {
  return Object.entries(map ?? {})
    .map(([turn, u]) => [Number(turn), value(u)])
    .sort((a, b) => a[0] - b[0]);
}

function fromTurns(turns, value) {
  return (turns?.entries ?? [])
    .map((t) => [t.turn, value(t)])
    .filter(([, v]) => v != null && Number.isFinite(v))
    .sort((a, b) => a[0] - b[0]);
}

let pick = "duration";

const svg = (tag, attrs) => {
  const el = document.createElementNS("http://www.w3.org/2000/svg", tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  return el;
};

/** A line through the points, scaled to w × h, with a dot per turn. */
function chart(points, w, h, pane) {
  const root = svg("svg", { viewBox: `0 0 ${w} ${h}`, width: "100%", height: h });
  if (points.length === 0) return root;
  const xs = points.map((p) => p[0]);
  const ys = points.map((p) => p[1]);
  const [x0, x1] = [Math.min(...xs), Math.max(...xs)];
  const top = Math.max(...ys, 0) || 1;
  const X = (x) => 10 + ((x - x0) / Math.max(1, x1 - x0)) * (w - 20);
  const Y = (y) => h - 10 - (y / top) * (h - 20);
  const d = points.map(([x, y], i) => `${i ? "L" : "M"}${X(x)},${Y(y)}`).join(" ");
  root.append(svg("path", { d, fill: "none", stroke: "#39c5cf", "stroke-width": 2 }));
  for (const [x, y] of points) {
    const dot = svg("circle", { cx: X(x), cy: Y(y), r: 4, fill: "#39c5cf" });
    dot.append(svg("title", {}));
    dot.firstChild.textContent = `turn ${x}: ${Math.round(y * 100) / 100}`;
    dot.onclick = () => pane?.select({ turn: x });
    root.append(dot);
  }
  return root;
}

export const pointsOf = (slices) => SERIES[pick][1](slices);

function tile(el, pane) {
  const points = pointsOf(pane.slices);
  const last = points[points.length - 1];
  el.replaceChildren(
    `${SERIES[pick][0]}: ${last ? Math.round(last[1] * 100) / 100 : "no data yet"}`,
    chart(points.slice(-30), 200, 40),
  );
}

function full(el, pane) {
  const select = document.createElement("select");
  for (const [id, [label]] of Object.entries(SERIES)) select.append(new Option(label, id, false, id === pick));
  select.onchange = () => {
    pick = select.value;
    pane.settings.set("series", pick);
    full(el, pane);
  };
  el.replaceChildren(select, chart(pointsOf(pane.slices), 600, 240, pane));
}

export async function start(root, channel) {
  const pane = await connect(channel);
  // a saved pick this version does not have (an old one) keeps the default (PAN-17)
  const saved = await pane.settings.get("series").catch(() => null);
  if (Object.prototype.hasOwnProperty.call(SERIES, saved)) pick = saved;
  return render(pane, { tile, full }, root);
}

if (typeof document !== "undefined" && document.getElementById("root"))
  start(document.getElementById("root"));
