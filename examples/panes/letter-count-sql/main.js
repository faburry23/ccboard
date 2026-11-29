// Letter count, from the database: the same numbers as letter-count, asked of the
// recorded answers with read-only SQL (needs recording on, and the database accepted at
// install). It asks again when a turn changes.
import { connect, render } from "./pane-sdk.js";

const LETTER = "a";

// one row per answered turn: [turn, letters] (docs/SCHEMA.md, table answers)
export const SQL = `
  SELECT turn,
         SUM(length(lower(text)) - length(replace(lower(text), ?, ''))) AS letters
  FROM answers WHERE session_id = ? GROUP BY turn ORDER BY turn`;

let rows = [];
let problem = "";

async function ask(pane) {
  if (!pane.session) return;
  try {
    rows = (await pane.query(SQL, [LETTER, pane.session.id])).rows;
    problem = "";
  } catch (e) {
    problem = String(e.message ?? e);
  }
}

function tile(el) {
  const total = rows.reduce((n, [, c]) => n + c, 0);
  el.textContent = problem || `${total} × "${LETTER}"`;
}

function full(el, pane) {
  if (problem) return void (el.textContent = problem);
  const max = Math.max(1, ...rows.map(([, c]) => c));
  el.replaceChildren(
    ...rows.map(([turn, c]) => {
      const row = document.createElement("div");
      row.className = "row";
      row.onclick = () => pane.select({ turn });
      const bar = document.createElement("span");
      bar.className = "bar";
      bar.style.width = `${(70 * c) / max}%`;
      row.append(`turn ${turn}`, bar, `${c}`);
      return row;
    }),
  );
}

export async function start(root, channel) {
  const pane = await connect(channel);
  const drawing = render(pane, { tile, full }, root);
  const refresh = () => ask(pane).then(drawing.redraw);
  pane.onSlice("turns", refresh); // a turn started or ended: the answers may have changed
  await refresh();
  return drawing;
}

if (typeof document !== "undefined" && document.getElementById("root"))
  start(document.getElementById("root"));
