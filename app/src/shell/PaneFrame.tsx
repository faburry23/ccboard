// One leaf's frame: a 3 px edge (neutral, accent when something arrived in the last
// 5 s, red when the pane holds danger or something that needs the user), a title row
// with the pane's name and counters, the tile or full view chosen by the leaf's size,
// and an error boundary so a pane that throws never takes the board down.
import { Component, useState, type ReactNode } from "react";

import type { Edge } from "../lib/edge";
import { More } from "../lib/fit";
import { PANES } from "../panes/registry";
import { leaves, readingOrder } from "../layout/tree";
import { useBoard } from "../store/store";
import { useUi } from "../store/ui";
import type { PaneProps } from "../panes/types";

class Boundary extends Component<
  {
    children: ReactNode;
    name: string;
    /** What shows instead when it failed (the pane's body: "failed · reload"). */
    fallback?: ReactNode;
  },
  { failed: boolean }
> {
  state = { failed: false };
  static getDerivedStateFromError() {
    return { failed: true };
  }
  componentDidCatch(error: unknown) {
    console.error(`[ccboard] pane ${this.props.name} failed`, error);
  }
  render() {
    if (this.state.failed && this.props.fallback !== undefined)
      return this.props.fallback;
    if (this.state.failed) {
      return (
        <div className="pane-failed">
          failed ·{" "}
          <button
            type="button"
            onClick={() => this.setState({ failed: false })}
          >
            reload
          </button>
        </div>
      );
    }
    return this.props.children;
  }
}

export interface FrameProps {
  view: string;
  size: { w: number; h: number };
  edge: Edge;
  /** Data arrived since the pane was last focused. */
  unread?: boolean;
  pane: Omit<PaneProps, "mode">;
  onTitleDoubleClick?: () => void;
  /** A right-click on the title row: the pane menu for this pane (additions.md 9.4). */
  onTitleContextMenu?: () => void;
  onFocus?: () => void;
}

export function modeFor(
  view: string,
  size: { w: number; h: number },
): "tile" | "full" {
  const m = PANES[view]?.manifest;
  if (!m) return "tile";
  const t = m.tileThreshold;
  if (m.tile === false || !t) return "full"; // a list pane: its list at any size
  return size.w < t.w || size.h < t.h ? "tile" : "full";
}

/** While zoomed: every pane of the layout in a list; picking one zooms it instead (the
 * owner, 2026-12-01). The keys do the same: Alt+arrows move the zoom. */
function ZoomPick() {
  const tree = useUi((s) => s.tree);
  const zoomed = useUi((s) => s.zoomed);
  // numbered in reading order, the order Alt+arrows step through while zoomed
  const order = readingOrder(tree);
  const views = new Map(leaves(tree).map((l) => [l.path, l.leaf.view]));
  return (
    <select
      className="pane-zoom-pick"
      aria-label="zoomed pane"
      title="another pane fills the board (Alt+arrows step through them in this order)"
      value={zoomed ?? ""}
      onChange={(e) =>
        useUi.setState({ zoomed: e.target.value, focused: e.target.value })
      }
    >
      {order.map((path, i) => (
        <option key={path} value={path}>
          {i + 1} ·{" "}
          {PANES[views.get(path) ?? ""]?.manifest.title ?? views.get(path)}
        </option>
      ))}
    </select>
  );
}

export function PaneFrame({
  view,
  size,
  edge,
  unread,
  pane,
  onTitleDoubleClick,
  onTitleContextMenu,
  onFocus,
}: FrameProps) {
  useBoard((s) => s.userPanes); // a user pane registered later: render again
  // a state pane that left a block out says so; the counters end with "…" (9.8c)
  const [more, setMore] = useState(false);
  const module = PANES[view];
  const mode = modeFor(view, size);
  const title = module ? module.manifest.title : `unknown pane: ${view}`;
  const View = module ? (mode === "tile" && module.Tile) || module.Full : null;
  return (
    <section
      className={`pane edge-${edge}${pane.focused ? " focused" : ""}`}
      data-view={view}
      data-mode={mode}
      onMouseDown={onFocus}
    >
      <header
        className="pane-title"
        onDoubleClick={onTitleDoubleClick}
        onContextMenu={(e) => {
          if (!onTitleContextMenu) return;
          e.preventDefault(); // no browser menu
          onTitleContextMenu();
        }}
      >
        <span className="pane-name">
          {title}
          {unread ? (
            <span className="unread-dot" title="new since you last looked">
              {" "}
              ●
            </span>
          ) : null}
        </span>
        <span className="pane-counters">
          {module?.Counters ? (
            // a counter that throws is the title's own failure, not the board's
            // (review BRD-17)
            <Boundary
              key={view}
              name={`${view} counters`}
              fallback={
                <span className="status-error" title="the counters failed">
                  !
                </span>
              }
            >
              <module.Counters />
            </Boundary>
          ) : null}
          {more ? (
            <span className="more" title="a bigger pane shows more">
              …
            </span>
          ) : null}
          {pane.zoomed ? <ZoomPick /> : null}
        </span>
      </header>
      <div className="pane-body">
        {View ? (
          // keyed by view: Change pane to… starts the new view without the old
          // one's failure (review BRD-17)
          <Boundary key={view} name={view}>
            <More.Provider value={setMore}>
              <View {...pane} mode={mode} />
            </More.Provider>
          </Boundary>
        ) : null}
      </div>
    </section>
  );
}
