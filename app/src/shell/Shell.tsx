// The whole window: the strip, the board, the board's keys, and saving the layout.
import { useEffect, useRef, useState } from "react";

import { Board, splitMin } from "../layout/Board";
import {
  PRESETS,
  focusFrom,
  leaves,
  parse,
  readingOrder,
  resizeLeaf,
} from "../layout/tree";
import { actionFor, hint, keyName } from "../lib/keys";
import { notify } from "../lib/notice";
import { boardText } from "../lib/summary";
import { sendPaneKey } from "../lib/paneKeys";
import { applyFonts, applyTheme } from "../lib/theme";
import { PANES } from "../panes/registry";
import { entries } from "../store/slices";
import { useBoard } from "../store/store";
import type { ClientFrame } from "../store/types";
import { closePane, setLayout, toggleZoom, useUi } from "../store/ui";
import { devPane, inApp } from "../transport/live";
import { registerUserPanes } from "../userPanes";
import { useBoardApi } from "./context";
import { type HashAction, parseHash } from "./hash";
import { PaneMenu } from "./PaneMenu";
import { ReplayBar, Screens, applySettings, clampScale } from "./Screens";
import { Strip, followNewest } from "./Strip";

/** How long the board waits at startup for the saved layout before it draws the
 * default one (no server yet, or a slow one). */
export const LAYOUT_WAIT_MS = 2000;

function moveTurn(step: number, send: (f: ClientFrame) => void): void {
  const last = lastTurn();
  if (!last) return;
  // with no selection yet, [ goes to the last turn and ] stays there (the reference)
  const cur =
    useBoard.getState().selection?.turn ?? (step < 0 ? last + 1 : last);
  const turn = Math.min(Math.max(1, cur + step), last);
  // the start of the turn in every pane, like a click on a turn line
  useBoard.setState({ selection: { turn, src: "turns", origin: "here" } });
  send({ type: "select", sub: "main", turn, src: "turns" }); // other clients follow
}

/** What a bookmark is about: the first line of the selected entry (the command, the
 * prompt, the answer), read from the events the board holds. */
function labelOf(seq: number | null | undefined): string {
  if (seq == null) return "";
  const e = useBoard.getState().events.find((x) => x.seq === seq);
  const text = String(e?.summary ?? e?.text ?? "");
  return text.trim().split("\n")[0].slice(0, 120);
}

/** `b`: bookmark the selected entry's turn and line, with a label (the newest turn when
 * nothing is selected), or remove the turn's bookmark (additions.md 5). */
function toggleMark(send: (f: ClientFrame) => void): void {
  const s = useBoard.getState();
  const session = s.session?.id;
  const turn = s.selection?.turn ?? lastTurn();
  if (!session || !turn) return;
  // the list sent replaces every bookmark: made before this session's arrive, it would
  // wipe them (review PAN-27)
  if (!s.marksLoaded) {
    notify("bookmarks are still loading");
    return;
  }
  const had = s.markList.some((m) => m.turn === turn);
  const seq = s.selection?.turn === turn ? s.selection.seq : null;
  const markList = had
    ? s.markList.filter((m) => m.turn !== turn)
    : [...s.markList, { turn, line: seq ?? null, label: labelOf(seq) }].sort(
        (a, b) => a.turn - b.turn,
      );
  const marks = [...new Set(markList.map((m) => m.turn))];
  useBoard.setState({ marks, markList });
  send({
    type: "marks_set",
    sub: "main",
    session,
    turns: marks,
    marks: markList.map((m) => ({
      turn: m.turn,
      line: m.line ?? null,
      label: m.label ?? "",
    })),
  });
  notify(`${had ? "bookmark removed" : "bookmarked"}: turn ${turn}`);
}

/** `B`: the first bookmark after the selected turn, wrapping; the panes land on its entry. */
function nextMark(send: (f: ClientFrame) => void): void {
  const { markList, selection } = useBoard.getState();
  if (markList.length === 0) {
    const keys = useUi.getState().keys;
    notify(`no bookmarks yet: ${hint("mark", keys)} marks the selected entry`);
    return;
  }
  const cur = selection?.turn ?? 0;
  const m = markList.find((x) => x.turn > cur) ?? markList[0];
  const sel = { turn: m.turn, seq: m.line ?? null, src: "marks" };
  useBoard.setState({ selection: { ...sel, origin: "here" } });
  send({ type: "select", sub: "main", ...sel });
}

/** The newest turn: the turns slice grows live, the session meta does not. */
function lastTurn(): number {
  const s = useBoard.getState();
  return entries<{ turn?: number }>(s.slices.turns ?? null).reduce(
    (m, t) => Math.max(m, t.turn ?? 0),
    Number(s.meta.turns ?? 0),
  );
}

/** What a board-level key does. True when it was handled. */
export function boardKey(
  action: string | null,
  send: (f: ClientFrame) => void = () => {},
  copy: (text: string) => void = () => {},
): boolean {
  const ui = useUi.getState();
  const dirs: Record<string, "left" | "right" | "up" | "down"> = {
    focus_left: "left",
    focus_right: "right",
    focus_up: "up",
    focus_down: "down",
  };
  const resize: Record<string, ["right" | "down", number]> = {
    resize_left: ["right", -0.05],
    resize_right: ["right", 0.05],
    resize_up: ["down", -0.05],
    resize_down: ["down", 0.05],
  };
  if (action && action in resize) {
    // additions.md 9.3; zoomed there is nothing to resize. `last` is saved like a drag.
    if (ui.zoomed == null) {
      const [axis, delta] = resize[action];
      useUi.setState({
        tree: resizeLeaf(ui.tree, ui.focused, axis, delta, (at) =>
          splitMin(at, axis),
        ),
      });
    }
    return true;
  }
  switch (action) {
    case "zoom":
      toggleZoom();
      return true;
    case "pane_menu":
      useUi.setState({ menu: !ui.menu });
      return true;
    case "close_pane":
      closePane();
      return true;
    case "back":
      if (ui.menu) useUi.setState({ menu: false });
      else if (ui.screen != null) useUi.setState({ screen: null });
      else if (ui.zoomed != null) useUi.setState({ zoomed: null });
      else useUi.setState({ filters: { ...ui.filters, [ui.focused]: "" } });
      return true;
    case "prev_turn":
      moveTurn(-1, send);
      return true;
    case "next_turn":
      moveTurn(1, send);
      return true;
    case "settings":
    case "sessions":
    case "export":
    case "help":
    case "search":
      useUi.setState({
        screen: ui.screen === action ? null : action,
        helpAt: null,
      });
      return true;
    case "replay_pause": {
      // only while a replay is on the board; otherwise space is not the board's
      const r = useBoard.getState().replaying;
      if (!r || r.done) return false;
      send({ type: "replay_pause", sub: "main", paused: !r.paused });
      return true;
    }
    case "mark":
      toggleMark(send);
      return true;
    case "follow_newest":
      followNewest(send);
      return true;
    case "copy_board": {
      // phase 9.4d: the board as plain text, for a chat
      const text = boardText(useBoard.getState(), Date.now());
      copy(text);
      notify(`copied board (${text.split("\n").length} lines)`);
      return true;
    }
    case "next_mark":
      nextMark(send);
      return true;
    default:
      if (action && action in dirs) {
        if (ui.zoomed != null) {
          // zoomed there is no geometry on screen: the arrows step through the panes in
          // reading order, 1 to n and around (the owner, 2026-12-01); right and down go
          // forward, left and up back; the zoom moves with the focus
          const order = readingOrder(ui.tree);
          const i = Math.max(0, order.indexOf(ui.focused));
          const step =
            dirs[action] === "right" || dirs[action] === "down" ? 1 : -1;
          const next = order[(i + step + order.length) % order.length];
          useUi.setState({ focused: next, zoomed: next });
          return true;
        }
        useUi.setState({
          focused: focusFrom(ui.tree, ui.focused, dirs[action]),
        });
        return true;
      }
      return false;
  }
}

/** Do what a #fragment asked for (the desktop app's menu bar and tray, PLAN 9.1). */
export function runHashAction(
  action: HashAction,
  send: (f: ClientFrame) => void,
  copy: (text: string) => void = () => {},
): void {
  switch (action.kind) {
    case "screen":
      useUi.setState({
        screen: action.screen,
        helpAt: action.section ?? null,
        menu: false,
      });
      return;
    case "key":
      if (!boardKey(action.id, send, copy))
        paneAction(action.id, useUi.getState().focused);
      return;
    case "layout":
      setLayout(PRESETS[action.preset], action.preset);
      notify(`layout: ${action.preset}`);
      return;
    case "menu":
      useUi.setState({ menu: true, menuStep: action.step, screen: null });
      return;
    case "theme":
    case "density": {
      const values = {
        ...useBoard.getState().settings,
        [action.kind]: action.value,
      };
      applySettings(values);
      useBoard.setState({ settings: values });
      send({ type: "settings_put", values: { [action.kind]: action.value } });
      return;
    }
  }
}

/** Hand an action to the focused pane (or, for follow, to every pane). */
export function paneAction(action: string, focused: string): void {
  if (action === "filter") {
    useUi.setState({ filterOpen: focused });
    return;
  }
  const selector =
    action === "follow" ? ".leaf" : `.leaf[data-path="${focused}"]`;
  document
    .querySelectorAll(selector)
    .forEach((leaf) => sendPaneKey(leaf, action));
}

export function Shell({
  sizes,
}: {
  sizes?: Parameters<typeof Board>[0]["sizes"];
}) {
  const api = useBoardApi();
  const theme = useUi((s) => s.theme);
  const density = useUi((s) => s.density);
  // the installed user panes (step 8.1): asked for on each connection, registered once
  const userPanes = useBoard((s) => s.userPanes);
  const online = useBoard((s) => s.connection === "open");
  useEffect(() => {
    if (online) api.send({ type: "panes" });
  }, [online, api]);
  const registered = useRef("");
  const panesKey = JSON.stringify(userPanes);
  if (registered.current !== panesKey) {
    registered.current = panesKey;
    registerUserPanes(userPanes); // before the leaves render
  }
  const tree = useUi((s) => s.tree);
  const layout = useBoard((s) => s.layout);
  useEffect(() => applyTheme(theme, density), [theme, density]);
  const fontSans = useUi((s) => s.fontSans);
  const fontMono = useUi((s) => s.fontMono);
  useEffect(() => applyFonts(fontSans, fontMono), [fontSans, fontMono]);
  const scale = useUi((s) => s.scale);
  useEffect(() => {
    // the whole board, like a browser's zoom (the webview's own hotkeys need Tauri IPC,
    // which the board does not use)
    document.documentElement.style.zoom = scale === 1 ? "" : String(scale);
  }, [scale]);
  const sessionId = useBoard((s) => s.session?.id ?? null);
  const selection = useBoard((s) => s.selection);
  useEffect(() => {
    // a turn this session does not have (another client, an old bookmark)
    const last = lastTurn();
    if (selection && last && (selection.turn < 1 || selection.turn > last))
      notify(`turn ${selection.turn} is not in this session`);
  }, [selection]);
  const connection = useBoard((s) => s.connection);
  // "last" is read once per connection, and saved only after it was read: a frame
  // sent before the socket opens is dropped, and saving first would overwrite it
  const [layoutRead, setLayoutRead] = useState(false);
  useEffect(() => {
    if (connection !== "open") return;
    setLayoutRead(false);
    const dev = devPane();
    if (dev)
      useUi.setState({ tree: { view: dev }, focused: "", layoutWait: false });
    else api.send({ type: "layout_get", name: "last" });
    api.send({ type: "settings_get" });
    // a new connection subscribes to the live session again (the strip puts the window's
    // saved lock back once its session is listed, FLW-4); the running sessions come
    // again too, and none when none runs (the hub then sends no `live`; review BRD-12)
    // and the layout read is this connection's answer, not the frame kept from the last
    // save's echo, applied at once (review BRD-13: the focus moved, a change made in
    // another window was lost)
    useBoard.setState({
      replaying: null,
      pinned: null,
      ended: null,
      live: [],
      liveKnown: false,
      liveChange: null,
      asking: null,
      layout: null,
    });
  }, [api, connection]);
  const settings = useBoard((s) => s.settings);
  useEffect(() => applySettings(settings), [settings]);
  useEffect(() => {
    // the session's bookmarks (turns stars them; b and B use them) and notes
    if (sessionId && connection === "open") {
      api.send({ type: "marks_get", sub: "main" });
      api.send({ type: "notes_get", sub: "main" });
    }
  }, [api, sessionId, connection]);
  // system samples only while a pane that shows them is on screen (PLAN 2.2)
  const zoomed = useUi((s) => s.zoomed);
  const windowVisible = useUi((s) => s.windowVisible);
  const wantSystem =
    windowVisible &&
    leaves(tree).some(
      ({ path, leaf }) =>
        (zoomed == null || zoomed === path) &&
        (PANES[leaf.view]?.manifest.slices.includes("system") ?? false),
    );
  const systemOn = useRef(false); // what the server was told on this connection
  useEffect(() => {
    if (connection !== "open") {
      systemOn.current = false;
      return;
    }
    if (wantSystem === systemOn.current) return;
    systemOn.current = wantSystem;
    api.send({ type: wantSystem ? "system_on" : "system_off", sub: "main" });
  }, [api, connection, wantSystem]);
  useEffect(() => {
    if (layoutRead || layout?.name !== "last") return;
    setLayoutRead(true);
    const saved = parse(layout.tree);
    // the board draws now: the saved layout, or the default when there is none
    if (saved)
      useUi.setState({
        tree: saved,
        focused: leaves(saved)[0].path,
        layoutWait: false,
      });
    else useUi.setState({ layoutWait: false });
  }, [layout, layoutRead]);
  // no answer (no server yet, a slow one): the default after a while
  const layoutWait = useUi((s) => s.layoutWait);
  useEffect(() => {
    if (!layoutWait) return;
    const t = setTimeout(
      () => useUi.setState({ layoutWait: false }),
      LAYOUT_WAIT_MS,
    );
    return () => clearTimeout(t);
  }, [layoutWait]);
  useEffect(() => {
    // a saved layout picked in the pane menu, now here
    const pending = useUi.getState().pendingLayout;
    if (!layout || pending == null || layout.name !== pending) return;
    useUi.setState({ pendingLayout: null });
    const saved = parse(layout.tree);
    if (saved) {
      setLayout(saved, pending);
      notify(`layout: ${pending}`);
    } else notify(`no layout named ${pending}`);
  }, [layout]);
  useEffect(() => {
    if (!layoutRead || devPane()) return;
    const t = setTimeout(
      () => api.send({ type: "layout_put", name: "last", tree }),
      500,
    );
    return () => clearTimeout(t);
  }, [tree, api, layoutRead]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      // text fields and any editable element keep their keys (review B.14)
      const typing =
        target != null &&
        (["INPUT", "TEXTAREA", "SELECT"].includes(target.tagName) ||
          target.closest?.(
            '[contenteditable]:not([contenteditable="false"])',
          ) != null);
      const over = useUi.getState().screen || useUi.getState().menu;
      if (typing && !(e.key === "Escape" && over)) return;
      const ui = useUi.getState();
      const view =
        leaves(ui.tree).find((l) => l.path === ui.focused)?.leaf.view ?? null;
      const name = keyName(e);
      if (inApp() && (e.metaKey || e.ctrlKey) && !e.altKey) {
        // Cmd+ / Cmd- / Cmd+0: the text size, saved with the settings (the owner,
        // 2026-12-01); a browser tab has its own zoom for this
        const step = { "=": 0.1, "+": 0.1, "-": -0.1, "0": 0 }[e.key];
        if (step != null) {
          const next = step === 0 ? 1 : clampScale(ui.scale + step);
          const values = { ...useBoard.getState().settings, ui_scale: next };
          applySettings(values);
          useBoard.setState({ settings: values });
          api.send({ type: "settings_put", values: { ui_scale: next } });
          notify(`text ${Math.round(next * 100)} %`);
          e.preventDefault();
          return;
        }
      }
      if (name === "End") {
        // End (fixed): the focused pane follows again (f does every pane)
        document
          .querySelectorAll(`.leaf[data-path="${ui.focused}"]`)
          .forEach((leaf) => sendPaneKey(leaf, "follow"));
        e.preventDefault();
        return;
      }
      const action =
        name === "Escape" ? "back" : actionFor(name, ui.keys, view);
      if (boardKey(action, api.send, api.copy)) e.preventDefault();
      else if (action) {
        paneAction(action, ui.focused);
        e.preventDefault();
      }
    };
    // the desktop app's tray and menu bar act by the address's #fragment (PLAN 9.1)
    const onHash = () => {
      if (!window.location.hash) return;
      const action = parseHash(window.location.hash);
      history.replaceState(
        null,
        "",
        window.location.pathname + window.location.search,
      );
      if (action) runHashAction(action, api.send, api.copy);
    };
    onHash();
    window.addEventListener("hashchange", onHash);
    const onVisibility = () =>
      useUi.setState({ windowVisible: document.visibilityState !== "hidden" });
    window.addEventListener("keydown", onKey);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.removeEventListener("keydown", onKey);
      document.removeEventListener("visibilitychange", onVisibility);
      window.removeEventListener("hashchange", onHash);
    };
  }, [api]);
  // a search hit opened: once its replay's session is on the board, select the turn so
  // every pane lands there (phase 9.3a); its own session frame, not the session the
  // board already showed (review BRD-6)
  const jump = useUi((s) => s.jumpTo);
  const onBoard = useBoard((s) => s.session?.id);
  const replayed = useBoard((s) => s.replaying?.session);
  const generation = useBoard((s) => s.generation);
  useEffect(() => {
    if (
      !jump ||
      generation <= jump.after ||
      onBoard !== jump.session ||
      replayed !== jump.session
    )
      return;
    useBoard.setState({
      selection: { turn: jump.turn, src: "search", origin: "here" },
    });
    api.send({ type: "select", sub: "main", turn: jump.turn, src: "search" });
    useUi.setState({ jumpTo: null });
  }, [jump, onBoard, replayed, generation, api]);
  return (
    <div className="shell">
      <Strip />
      <ReplayBar />
      {layoutWait ? (
        <div className="board" data-testid="board" aria-busy="true" />
      ) : (
        <Board sizes={sizes} />
      )}
      <Screens />
      <PaneMenu />
    </div>
  );
}
