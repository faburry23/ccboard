// The layout on screen: splits with draggable dividers (8 px hit area, leaves at least
// 120 × 80 px), leaves with their pane frames, and zoom. Nothing moves by itself.
import {
  useCallback,
  useEffect,
  useRef,
  useState,
  type ReactNode,
} from "react";

import { useEdge } from "../lib/edge";
import { foundText, Needle, type Found } from "../lib/find";
import { useFollowState } from "../lib/follow";
import { copied, notify } from "../lib/notice";
import { hint } from "../lib/keys";
import { LeafArgs, LeafContext, PANE_KEY, sendPaneKey } from "../lib/paneKeys";
import { PANES } from "../panes/registry";
import { PaneFrame, modeFor } from "../shell/PaneFrame";
import { useBoardApi } from "../shell/context";
import { useBoard, type Selection } from "../store/store";
import { toggleZoom, useUi } from "../store/ui";
import {
  isSplit,
  nodeAt,
  replaceAt,
  withSize,
  type LayoutNode,
  type Path,
} from "./tree";

export const MIN_LEAF = { w: 120, h: 80 };

/** The smallest share a split's first or second part may have on screen: MIN_LEAF over the
 * split's own size (0 when the split is not on screen, as in tests). Used by a divider drag
 * and by the resize keys alike. */
export function splitMin(at: Path, axis: "right" | "down"): number {
  const el = document.querySelector(`[data-split="${at}"]`);
  const box = el?.getBoundingClientRect();
  const total = axis === "right" ? (box?.width ?? 0) : (box?.height ?? 0);
  if (total <= 0) return 0;
  return (axis === "right" ? MIN_LEAF.w : MIN_LEAF.h) / total;
}

/** An element's size, kept current with ResizeObserver where there is one. A hidden
 * element (a leaf zoomed away, `display: none`) measures 0 × 0: that is not a size, so
 * the last real one is kept and the pane does not fall to its tile and back. */
export function useSize<T extends HTMLElement>(): [
  React.RefObject<T>,
  { w: number; h: number },
] {
  const ref = useRef<T>(null);
  const [size, setSize] = useState({ w: 0, h: 0 });
  useEffect(() => {
    const el = ref.current;
    if (!el) return;
    const measure = () =>
      setSize((was) => {
        const now = { w: el.clientWidth, h: el.clientHeight };
        return now.w === 0 && now.h === 0 && (was.w || was.h) ? was : now;
      });
    measure();
    if (typeof ResizeObserver === "undefined") return;
    const ro = new ResizeObserver(measure);
    ro.observe(el);
    return () => ro.disconnect();
  }, []);
  return [ref, size];
}

const NO_ARGS: Record<string, unknown> = Object.freeze({});

function Leaf({
  path,
  view,
  args = NO_ARGS,
  sizeOverride,
}: {
  path: Path;
  view: string;
  args?: Record<string, unknown>;
  sizeOverride?: { w: number; h: number };
}) {
  const [ref, measured] = useSize<HTMLDivElement>();
  const size = sizeOverride ?? measured;
  const focused = useUi((s) => s.focused === path);
  const zoomed = useUi((s) => s.zoomed === path);
  const hidden = useUi((s) => s.zoomed != null && s.zoomed !== path);
  const windowVisible = useUi((s) => s.windowVisible);
  // a session switch starts every pane afresh, as the reference does (additions 6
  // "Session switch"; review PAN-7): no entry stays open by a seq of the old session
  const generation = useBoard((s) => s.generation);
  const filterOpen = useUi((s) => s.filterOpen === path);
  const seconds = useUi((s) => s.followAgainSeconds);
  const keys = useUi((s) => s.keys);
  const selection = useBoard((s) => s.selection);
  const api = useBoardApi();
  const filter = useUi((s) => s.filters[path] ?? "");
  // the filter box's counter, as the pane reports it (9.9b)
  const [found, setFound] = useState<Found | null>(null);
  const { following, left, pause, follow } = useFollowState(
    seconds,
    filter !== "",
  );
  useEffect(() => {
    // the strip counts the paused panes ("⏸ 2 panes paused · f")
    useUi.setState((s) => {
      const paused = new Set(s.paused);
      if (following) paused.delete(path);
      else paused.add(path);
      return { paused };
    });
    return () =>
      useUi.setState((s) => {
        const paused = new Set(s.paused);
        paused.delete(path);
        return { paused };
      });
  }, [following, path]);
  const [target] = useState(() => new EventTarget());
  const filtering = useRef(false);
  filtering.current = filter !== "";
  useEffect(() => {
    // the shell sends keys to the leaf's element; the pane listens on its context
    const el = ref.current;
    if (!el) return;
    const relay = (e: Event) =>
      target.dispatchEvent(
        new CustomEvent(PANE_KEY, { detail: (e as CustomEvent).detail }),
      );
    el.addEventListener(PANE_KEY, relay);
    return () => el.removeEventListener(PANE_KEY, relay);
  }, [ref, target]);
  const me = `leaf:${path}`;
  const timeline = PANES[view]?.manifest.timeline !== false;
  const tile = modeFor(view, size) === "tile";
  useEffect(() => {
    // a selection made elsewhere: this pane shows it, so it stops following; a pane that
    // shows one current state has nothing to show for it and keeps following
    if (selection && selection.origin !== me && timeline) pause();
  }, [selection, me, pause, timeline]);
  useEffect(() => {
    // f follows every paused pane except one with a filter: Escape clears that first
    const on = (e: Event) => {
      if ((e as CustomEvent).detail !== "follow" || filtering.current) return;
      follow();
      // already following (a click here pauses nothing): still go to the newest
      ref.current
        ?.querySelectorAll(".vlist")
        .forEach((l) => l.scrollTo?.({ top: l.scrollHeight }));
    };
    target.addEventListener(PANE_KEY, on);
    return () => target.removeEventListener(PANE_KEY, on);
  }, [target, follow, ref]);
  const select = useCallback(
    (sel: Omit<Selection, "origin">) => {
      const full = { src: view, ...sel };
      useBoard.setState({ selection: { ...full, origin: me } });
      api.send({ type: "select", sub: "main", ...full });
    },
    [api, me, view],
  );
  const setFilter = (text: string) =>
    useUi.setState((s) => ({ filters: { ...s.filters, [path]: text } }));
  const { edge, unread } = useEdge(PANES[view], focused || zoomed);
  return (
    <div
      ref={ref}
      className="leaf"
      data-path={path}
      style={hidden ? { display: "none" } : undefined}
    >
      <LeafContext.Provider value={target}>
        <LeafArgs.Provider value={args}>
          <Needle.Provider value={filter}>
            <PaneFrame
              key={generation}
              view={view}
              size={size}
              edge={edge}
              unread={unread}
              onFocus={() => useUi.setState({ focused: path })}
              onTitleDoubleClick={() => toggleZoom(path)}
              onTitleContextMenu={() =>
                useUi.setState({ focused: path, menu: true })
              }
              pane={{
                size,
                visible: !hidden && windowVisible,
                focused,
                zoomed,
                toggleZoom: () => toggleZoom(path),
                selection,
                select,
                copy: (text: string) => {
                  api.copy(text);
                  notify(copied(text));
                },
                requestHistory: api.history,
                filter,
                setFound,
                following,
                pause,
                follow,
                args,
                setArgs: (next: Record<string, unknown>) =>
                  useUi.setState((s) => ({
                    tree: replaceAt(s.tree, path, { view, args: next }),
                  })),
              }}
            />
          </Needle.Provider>
          {filterOpen ? (
            <div className="filter-bar">
              <input
                className="filter-box"
                autoFocus
                aria-label="filter"
                value={filter}
                onChange={(e) => {
                  setFilter(e.target.value);
                  pause();
                }}
                onKeyDown={(e) => {
                  if (e.key === "Escape") {
                    setFilter("");
                    useUi.setState({ filterOpen: null });
                    follow();
                  } else if (e.key === "Enter") {
                    // like an editor's find: Enter the next match, Shift+Enter the previous
                    e.preventDefault();
                    sendPaneKey(target, e.shiftKey ? "find_prev" : "find_next");
                  }
                }}
              />
              {filter && found ? (
                <>
                  <span className="find-count" aria-label="matches">
                    {foundText(found)}
                  </span>
                  {found.steps !== false && found.total > 0 ? (
                    <>
                      <button
                        type="button"
                        className="find-step"
                        title="previous match (Shift+Enter)"
                        aria-label="previous match"
                        onClick={() => sendPaneKey(target, "find_prev")}
                      >
                        ↑
                      </button>
                      <button
                        type="button"
                        className="find-step"
                        title="next match (Enter)"
                        aria-label="next match"
                        onClick={() => sendPaneKey(target, "find_next")}
                      >
                        ↓
                      </button>
                    </>
                  ) : null}
                </>
              ) : null}
            </div>
          ) : null}
          {!following && !tile ? (
            <button type="button" className="paused-marker" onClick={follow}>
              {filter
                ? "⏸ paused · filter active, Esc"
                : `⏸ paused · following again in ${left} s · click or press ${hint("follow", keys)}`}
            </button>
          ) : null}
        </LeafArgs.Provider>
      </LeafContext.Provider>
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
  zoomed,
  sizes,
}: {
  node: LayoutNode;
  path: Path;
  zoomed: Path | null;
  sizes?: Record<Path, { w: number; h: number }>;
}): ReactNode {
  if (!isSplit(node))
    return (
      <Leaf
        path={path}
        view={node.view}
        args={node.args}
        sizeOverride={sizes?.[path]}
      />
    );
  // zoomed: the part on the way to the zoomed leaf fills the split, the other hides
  const inside = zoomed != null && zoomed.startsWith(path) && zoomed !== path;
  const toFirst = inside && zoomed[path.length] === "f";
  const toSecond = inside && zoomed[path.length] === "s";
  const part = (share: number, show: boolean, fill: boolean) =>
    show
      ? { flexBasis: fill ? "100%" : `${share * 100}%` }
      : { display: "none" };
  return (
    <div className={`split split-${node.split}`} data-split={path}>
      <div className="split-part" style={part(node.size, !toSecond, toFirst)}>
        <Node
          node={node.first}
          path={path + "f"}
          zoomed={zoomed}
          sizes={sizes}
        />
      </div>
      {inside ? null : <Divider path={path} direction={node.split} />}
      <div
        className="split-part"
        style={part(1 - node.size, !toFirst, toSecond)}
      >
        <Node
          node={node.second}
          path={path + "s"}
          zoomed={zoomed}
          sizes={sizes}
        />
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
      <Node
        node={tree}
        path=""
        zoomed={zoomedNode ? zoomed : null}
        sizes={sizes}
      />
    </div>
  );
}
