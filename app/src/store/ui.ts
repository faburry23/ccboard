// The board's own state: the layout, which leaf is focused or zoomed, filters, the
// user's key changes and look. Kept apart from the session's data.
import { create } from "zustand";

import {
  PRESETS,
  leaves,
  removeLeaf,
  type LayoutNode,
  type Path,
} from "../layout/tree";
import { hint, type Changes } from "../lib/keys";
import { notify } from "../lib/notice";
import type { ThemeChoice } from "../lib/theme";

/** The screens over the board (PLAN 3.6). */
export type Screen = "settings" | "sessions" | "export" | "help" | "search";

export interface UiState {
  tree: LayoutNode;
  layoutName: string;
  zoomed: Path | null;
  focused: Path;
  filters: Record<Path, string>;
  /** The leaf whose filter box is open. */
  filterOpen: Path | null;
  followAgainSeconds: number;
  keys: Changes;
  theme: ThemeChoice;
  density: "comfortable" | "compact";
  /** The board's fonts as CSS font-family lists; "" is the bundled default. */
  fontSans: string;
  fontMono: string;
  /** The board's text size, 1 = 100 % (Cmd+ and Cmd- in the app; saved as ui_scale). */
  scale: number;
  windowVisible: boolean;
  /** Leaves not following now (the strip counts them). */
  paused: Set<Path>;
  /** The screen over the board, if any (PLAN 3.6). */
  screen: Screen | null;
  /** The help section to show when the help screen opens (a heading's slug). */
  helpAt: string | null;
  /** A search hit opened: select its turn once its replay's session has arrived, which
   * is a session frame after `after` (the board's generation when the hit was opened: the
   * board may show that session already, review BRD-6). */
  jumpTo: { session: string; turn: number; after: number } | null;
  /** The pane menu is open (additions.md 6). */
  menu: boolean;
  /** The pin's pop-up is open (under the countdown; owner, 2026-12-09): the return waits. */
  pinPop: boolean;
  /** Seconds before the window goes back to the pinned tab, while it shows another and the
   * return is on; null otherwise. The strip shows it; the return fires at 0. */
  returnLeft: number | null;
  /** The step the pane menu opens at (the menu bar's Save layout as… / Load layout…). */
  menuStep: "name" | "layout" | null;
  /** A saved layout asked from the server, applied when its frame arrives. */
  pendingLayout: string | null;
  /** At startup, the board draws no pane until the saved layout ("last") has come, the
   * server said there is none, or LAYOUT_WAIT_MS passed: the default layout's panes
   * subscribed and drew for nothing, then gave way (the owner, 2026-12-03). Set by the
   * app's entry (main.tsx); off in tests unless they turn it on. */
  layoutWait: boolean;
}

export const initialUi = (): UiState => ({
  tree: PRESETS.default,
  layoutName: "default",
  zoomed: null,
  focused: leaves(PRESETS.default)[0].path,
  filters: {},
  filterOpen: null,
  followAgainSeconds: 20,
  keys: {},
  theme: "system",
  density: "comfortable",
  fontSans: "",
  fontMono: "",
  scale: 1,
  windowVisible: true,
  screen: null,
  helpAt: null,
  jumpTo: null,
  menu: false,
  pinPop: false,
  returnLeft: null,
  menuStep: null,
  pendingLayout: null,
  layoutWait: false,
  paused: new Set(),
});

export const useUi = create<UiState>(() => initialUi());

export function resetUi(): void {
  useUi.setState(initialUi(), true);
}

/** Zoom the focused leaf, or back when one is zoomed. */
export function toggleZoom(path?: Path): void {
  const zoom = useUi.getState().zoomed == null;
  useUi.setState((s) => ({
    zoomed: s.zoomed != null ? null : (path ?? s.focused),
    focused: s.zoomed == null ? (path ?? s.focused) : s.focused,
  }));
  notify(
    zoom
      ? `zoomed · ${hint("zoom", useUi.getState().keys)} shows every pane`
      : "every pane",
  );
}

/** The filters and the open filter box of the layout `old`, placed on `tree`: each goes
 * with its view, not its place (review BRD-3). A view on one leaf before and one after
 * takes its filter along (Move pane, a split, a close, a loaded layout); a leaf that
 * still shows the same view where it was keeps its own; any other is dropped, so a view
 * changed with Change pane to… starts fresh (additions 6). */
export function followViews(
  old: LayoutNode,
  tree: LayoutNode,
  filters: Record<Path, string>,
  filterOpen: Path | null,
): { filters: Record<Path, string>; filterOpen: Path | null } {
  const before = leaves(old);
  const after = leaves(tree);
  const count = (ls: typeof before, view: string) =>
    ls.filter((l) => l.leaf.view === view).length;
  const place = (p: Path): Path | null => {
    const view = before.find((l) => l.path === p)?.leaf.view;
    if (view == null) return null;
    if (count(before, view) === 1 && count(after, view) === 1)
      return after.find((l) => l.leaf.view === view)!.path;
    return after.find((l) => l.path === p)?.leaf.view === view ? p : null;
  };
  const out: Record<Path, string> = {};
  for (const [p, text] of Object.entries(filters)) {
    const to = place(p);
    if (to != null && text) out[to] = text;
  }
  return {
    filters: out,
    filterOpen: filterOpen == null ? null : place(filterOpen),
  };
}

/** Show `tree` as the layout: the first pane focused, nothing zoomed (the reference's
 * `_rebuild`), `focus` focused when given; filters go with their views. */
export function setLayout(tree: LayoutNode, name?: string, focus?: Path): void {
  const first = leaves(tree)[0].path;
  useUi.setState((s) => ({
    tree,
    layoutName: name ?? s.layoutName,
    zoomed: null,
    focused:
      focus != null && leaves(tree).some((l) => l.path === focus)
        ? focus
        : first,
    ...followViews(s.tree, tree, s.filters, s.filterOpen),
  }));
}

/** Close the focused pane: its neighbour takes the room. The last pane stays. */
export function closePane(): void {
  const s = useUi.getState();
  const tree = removeLeaf(s.tree, s.focused);
  if (tree == null) {
    notify(
      `the last pane stays · ${hint("pane_menu", s.keys)} changes it to another view`,
    );
    return;
  }
  setLayout(tree);
}
