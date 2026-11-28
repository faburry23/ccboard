// The layout on screen: splits with draggable dividers (8 px hit area, leaves at least
// 120 × 80 px), leaves with their pane frames, and zoom. Nothing moves by itself.
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";

import { PaneFrame, type Edge } from "../shell/PaneFrame";
import { useBoardApi } from "../shell/context";
import { useBoard } from "../store/store";
import { toggleZoom, useUi } from "../store/ui";
import { isSplit, nodeAt, withSize, type LayoutNode, type Path } from "./tree";

export const MIN_LEAF = { w: 120, h: 80 };

/** An element's size, kept current with ResizeObserver where there is one. */
export function useSize<T extends HTMLElement>(): [
  React.RefObject<T>,
  { w: number; h: number },
] {
  const ref = useRef<T>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () => setSize({ w: el.clientWidth, h: el.clientHeight });
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return [ref, size];
}

function Leaf({
  path,
  view,
  sizeOverride,
}: {
  path: Path;
  view: string;
  sizeOverride?: { w: number; h: number };
}) {
  const [ref, measured] = useSize<HTMLDivElement>();
  const size = sizeOverride ?? measured;
  const focused = useUi((s) => s.focused === path);
  const zoomed = useUi((s) => s.zoomed === path);
  const hidden = useUi((s) => s.zoomed != null && s.zoomed !== path);
  const windowVisible = useUi((s) => s.windowVisible);
  const filter = useUi((s) => s.filters[path] ?? "");
  const selection = useBoard((s) => s.selection);
  const api = useBoardApi();
  const [following, setFollowing] = useState(true);
  const select = useCallback(
    (sel: { turn: number; call?: string | null; file?: string | null }) => {
      useBoard.setState({ selection: { ...sel, origin: "here" } });
      api.send({ type: "select", sub: "main", ...sel });
    },
    [api],
  );
  const edge: Edge = "quiet";
  return (
    <div
      ref={ref}
      className="leaf"
      data-path={path}
      style={hidden ? { display: "none" } : undefined}
    >
      <PaneFrame
        view={view}
        size={size}
        edge={edge}
        onFocus={() => useUi.setState({ focused: path })}
        onTitleDoubleClick={() => toggleZoom(path)}
        pane={{
          visible: !hidden && windowVisible,
          focused,
          zoomed,
          selection,
          select,
          copy: api.copy,
          requestHistory: async () => [],
          filter,
          following,
          pause: () => setFollowing(false),
          follow: () => setFollowing(true),
        }}
      />
    </div>
  );
}

function Divider({
  path,
  direction,
}: {
  path: Path;
  direction: "right" | "down";
}) {
  const onPointerDown = (e: React.PointerEvent<HTMLDivElement>) => {
    const parent = e.currentTarget.parentElement;
    if (!parent) return;
    const box = parent.getBoundingClientRect();
    const move = (ev: PointerEvent) => {
      const total = direction === "right" ? box.width : box.height;
      const pos =
        direction === "right" ? ev.clientX - box.left : ev.clientY - box.top;
      const min =
        (direction === "right" ? MIN_LEAF.w : MIN_LEAF.h) / Math.max(total, 1);
      const share = Math.min(1 - min, Math.max(min, pos / Math.max(total, 1)));
      useUi.setState((s) => ({ tree: withSize(s.tree, path, share) }));
    };
    const up = () => {
      window.removeEventListener("pointermove", move);
      window.removeEventListener("pointerup", up);
    };
    window.addEventListener("pointermove", move);
    window.addEventListener("pointerup", up);
  };
  return (
    <div
      className={`divider divider-${direction}`}
      onPointerDown={onPointerDown}
      role="separator"
    />
  );
}

function Node({
  node,
  path,
  sizes,
}: {
  node: LayoutNode;
  path: Path;
  sizes?: Record<Path, { w: number; h: number }>;
}): ReactNode {
  if (!isSplit(node))
    return <Leaf path={path} view={node.view} sizeOverride={sizes?.[path]} />;
  const style = { flexBasis: `${node.size * 100}%` };
  const rest = { flexBasis: `${(1 - node.size) * 100}%` };
  return (
    <div className={`split split-${node.split}`}>
      <div className="split-part" style={style}>
        <Node node={node.first} path={path + "f"} sizes={sizes} />
      </div>
      <Divider path={path} direction={node.split} />
      <div className="split-part" style={rest}>
        <Node node={node.second} path={path + "s"} sizes={sizes} />
      </div>
    </div>
  );
}

/** The board's panes. `sizes` fixes leaf sizes (tests). */
export function Board({
  sizes,
}: {
  sizes?: Record<Path, { w: number; h: number }>;
}) {
  const tree = useUi((s) => s.tree);
  const zoomed = useUi((s) => s.zoomed);
  const zoomedNode = zoomed != null ? nodeAt(tree, zoomed) : null;
  return (
    <div className={`board${zoomedNode ? " zoomed" : ""}`} data-testid="board">
      <Node node={tree} path="" sizes={sizes} />
    </div>
  );
}
