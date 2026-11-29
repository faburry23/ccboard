// The board's own state: the layout, which leaf is focused or zoomed, filters, the
// user's key changes and look. Kept apart from the session's data.
import { create } from "zustand";

import { PRESETS, leaves, type LayoutNode, type Path } from "../layout/tree";
import type { Changes } from "../lib/keys";
import type { ThemeChoice } from "../lib/theme";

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
  windowVisible: boolean;
  /** The screen over the board, if any (PLAN 3.6). */
  screen: "settings" | "sessions" | "export" | null;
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
  windowVisible: true,
  screen: null,
});

export const useUi = create<UiState>(() => initialUi());

export function resetUi(): void {
  useUi.setState(initialUi(), true);
}

/** Zoom the focused leaf, or back when one is zoomed. */
export function toggleZoom(path?: Path): void {
  useUi.setState((s) => ({
    zoomed: s.zoomed != null ? null : (path ?? s.focused),
  }));
}
