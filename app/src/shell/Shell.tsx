// The whole window: the strip, the board, the board's keys, and saving the layout.
import { useEffect } from "react";

import { Board } from "../layout/Board";
import { leaves, neighbour, parse } from "../layout/tree";
import { actionFor, keyName } from "../lib/keys";
import { sendPaneKey } from "../lib/paneKeys";
import { applyTheme } from "../lib/theme";
import { useBoard } from "../store/store";
import { toggleZoom, useUi } from "../store/ui";
import { useBoardApi } from "./context";
import { Strip } from "./Strip";

function moveTurn(step: number): void {
  const turns = Number(useBoard.getState().meta.turns ?? 0);
  const cur = useBoard.getState().selection?.turn ?? turns;
  const turn = Math.min(Math.max(1, cur + step), Math.max(1, turns));
  useBoard.setState({ selection: { turn, origin: "here" } });
}

/** What a board-level key does. True when it was handled. */
export function boardKey(action: string | null): boolean {
  const ui = useUi.getState();
  const dirs: Record<string, "left" | "right" | "up" | "down"> = {
    focus_left: "left",
    focus_right: "right",
    focus_up: "up",
    focus_down: "down",
  };
  switch (action) {
    case "zoom":
      toggleZoom();
      return true;
    case "back":
      if (ui.zoomed != null) useUi.setState({ zoomed: null });
      else useUi.setState({ filters: { ...ui.filters, [ui.focused]: "" } });
      return true;
    case "prev_turn":
      moveTurn(-1);
      return true;
    case "next_turn":
      moveTurn(1);
      return true;
    default:
      if (action && action in dirs) {
        useUi.setState({
          focused: neighbour(ui.tree, ui.focused, dirs[action]),
        });
        return true;
      }
      return false;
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
  const tree = useUi((s) => s.tree);
  const layout = useBoard((s) => s.layout);
  useEffect(() => applyTheme(theme, density), [theme, density]);
  useEffect(() => api.send({ type: "layout_get", name: "last" }), [api]);
  useEffect(() => {
    // the saved "last" layout, once, when the server sends it
    const saved = layout?.name === "last" ? parse(layout.tree) : null;
    if (saved) useUi.setState({ tree: saved, focused: leaves(saved)[0].path });
  }, [layout]);
  useEffect(() => {
    const t = setTimeout(
      () => api.send({ type: "layout_put", name: "last", tree }),
      500,
    );
    return () => clearTimeout(t);
  }, [tree, api]);
  useEffect(() => {
    const onKey = (e: KeyboardEvent) => {
      const target = e.target as HTMLElement | null;
      if (
        target &&
        (target.tagName === "INPUT" || target.tagName === "TEXTAREA")
      )
        return;
      const ui = useUi.getState();
      const view =
        leaves(ui.tree).find((l) => l.path === ui.focused)?.leaf.view ?? null;
      const name = keyName(e);
      const action =
        name === "Escape" ? "back" : actionFor(name, ui.keys, view);
      if (boardKey(action)) e.preventDefault();
      else if (action) {
        paneAction(action, ui.focused);
        e.preventDefault();
      }
    };
    const onVisibility = () =>
      useUi.setState({ windowVisible: document.visibilityState !== "hidden" });
    window.addEventListener("keydown", onKey);
    document.addEventListener("visibilitychange", onVisibility);
    return () => {
      window.removeEventListener("keydown", onKey);
      document.removeEventListener("visibilitychange", onVisibility);
    };
  }, []);
  return (
    <div className="shell">
      <Strip />
      <Board sizes={sizes} />
    </div>
  );
}
