// Letter count: how many times Claude wrote the letter "a", per turn.
import { connect, render } from "./pane-sdk.js";

const LETTER = "a";

/** How many LETTERs a text has. */
const count = (text) =>
  (String(text ?? "").toLowerCase().match(new RegExp(LETTER, "g")) ?? []).length;

/** [turn, letters] for every turn Claude answered in, oldest first. */
export function perTurn(events) {
  const turns = new Map();
  for (const e of events)
    if (e.kind === "AssistantText")
      turns.set(e.turn, (turns.get(e.turn) ?? 0) + count(e.text));
  return [...turns.entries()].sort((a, b) => a[0] - b[0]);
}

/** Small: the total. */
function tile(el, pane) {
  const total = perTurn(pane.events).reduce((n, [, c]) => n + c, 0);
  el.innerHTML = `<div class="total"></div>`;
  el.firstChild.textContent = `${total} × "${LETTER}"`;
}

/** Large: one bar per turn; a click selects that turn on the whole board. */
function full(el, pane) {
  const rows = perTurn(pane.events);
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

/** Connect to the board and draw; `channel` is for tests. */
export async function start(root, channel) {
  const pane = await connect(channel);
  return render(pane, { tile, full }, root);
}

if (typeof document !== "undefined" && document.getElementById("root"))
  start(document.getElementById("root"));
