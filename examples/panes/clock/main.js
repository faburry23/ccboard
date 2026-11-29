// Clock: an active pane, to show the lifecycle. Its timer runs only while the board shows
// the pane (props.visible); it lists what the board told it (mode, visible, focused,
// zoomed) and Claude's state, so you can watch them change.
import { connect, render } from "./pane-sdk.js";

const log = [];
let ticks = 0;
let timer = null;

const time = () => new Date().toLocaleTimeString();

function note(text) {
  log.unshift(`${time()} ${text}`);
  log.length = Math.min(log.length, 12);
}

/** Run the timer only while the pane is on screen: an active pane's loop stops when
 * hidden (PLAN 3.5). */
function follow(pane, drawing) {
  const want = pane.props.visible;
  if (want && !timer)
    timer = setInterval(() => {
      ticks += 1;
      drawing.redraw();
    }, 1000);
  if (!want && timer) {
    clearInterval(timer);
    timer = null;
  }
}

function tile(el) {
  el.innerHTML = `<div class="total"></div>`;
  el.firstChild.textContent = time();
}

function full(el, pane) {
  const p = pane.props;
  el.innerHTML = "";
  const head = document.createElement("div");
  head.className = "total";
  head.textContent = time();
  const state = document.createElement("div");
  state.textContent =
    `mode ${p.mode} · visible ${p.visible} · focused ${p.focused} · zoomed ${p.zoomed}` +
    ` · ${ticks} ticks · Claude: ${pane.status?.state ?? "?"}`;
  const list = document.createElement("pre");
  list.textContent = log.join("\n");
  el.append(head, state, list);
}

export async function start(root, channel) {
  const pane = await connect(channel);
  const drawing = render(pane, { tile, full }, root);
  note(`connected, ${pane.props.mode}`);
  pane.onProps((p) => {
    note(`mode ${p.mode}, visible ${p.visible}, focused ${p.focused}, zoomed ${p.zoomed}`);
    follow(pane, drawing);
  });
  pane.onStatus((s) => note(`Claude: ${s?.state ?? "?"}`));
  follow(pane, drawing);
  return { drawing, running: () => timer != null, ticks: () => ticks };
}

if (typeof document !== "undefined" && document.getElementById("root"))
  start(document.getElementById("root"));
