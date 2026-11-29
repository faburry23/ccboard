// Tiles follow the selection (additions.md 1.4, owner 2026-11-29): while a selection is
// live (the pane paused on it), a tile shows the selected turn instead of the newest,
// marked "turn N · f for live"; when the pane follows again it shows the newest.
import { hint } from "./keys";
import { useUi } from "../store/ui";
import type { PaneProps } from "../panes/types";

/** The turn a tile shows instead of the newest, or null while following. */
export function tileTurn(
  props: Pick<PaneProps, "following" | "selection">,
): number | null {
  return !props.following && props.selection ? props.selection.turn : null;
}

/** "turn N · f for live" over a tile that shows a selected turn. */
export function TileMark({ turn }: { turn: number }) {
  const keys = useUi((s) => s.keys);
  return (
    <div className="tile-mark">
      turn {turn} · {hint("follow", keys)} for live
    </div>
  );
}
