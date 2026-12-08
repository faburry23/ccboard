// The pane contract (PLAN 9.2).
import type { ComponentType } from "react";

import type { Found } from "../lib/find";
import type { BoardState, Selection } from "../store/store";
import type { BoardEvent, SliceName } from "../store/types";

export interface PaneManifest {
  id: string;
  title: string;
  kind: "passive" | "active";
  /** The store slices the pane reads. */
  slices: (SliceName | "status" | "events" | "session" | "system")[];
  /** Show the tile when the leaf is smaller than this (CSS px). State panes only. */
  tileThreshold?: { w: number; h: number };
  /** False for a list pane: it shows its full view at every size and has no tile
   * (additions.md 9.1). */
  tile?: false;
  /** False for a pane that shows one current state (cost, to-dos, questions...): a selection
   * made elsewhere never pauses it (the reference's TIMELINE = False). Default true. */
  timeline?: boolean;
  /** Built but turned off: not offered in the pane menu; a saved layout that has it
   * shows the pane's notice (the Web page pane, 2026-12-08). */
  off?: true;
}

export interface PaneProps {
  mode: "tile" | "full";
  /** The leaf's measured size in CSS px, the title row included (9.8): what a pane shows
   * can follow it (lib/fit). */
  size: { w: number; h: number };
  /** False when hidden, zoomed away, or the window is hidden. */
  visible: boolean;
  focused: boolean;
  /** The leaf is zoomed to fill the board. */
  zoomed: boolean;
  /** Zoom this leaf, or back to every pane (what a double-click on the title row does). */
  toggleZoom(): void;
  selection: Selection | null;
  select(sel: Omit<Selection, "origin">): void;
  copy(text: string): void;
  requestHistory(turn: number): Promise<BoardEvent[]>;
  /** The pane's filter text ("" when none). */
  filter: string;
  /** What the filter box's counter shows ("3 of 12"); null when the pane has no count
   * (9.9b). A pane that never calls it shows no counter. */
  setFound(found: Found | null): void;
  following: boolean;
  pause(): void;
  follow(): void;
  /** The leaf's own settings, saved with the layout (the web page pane's address). */
  args: Record<string, unknown>;
  setArgs(args: Record<string, unknown>): void;
}

export interface PaneModule {
  manifest: PaneManifest;
  /** The glance view of a state pane; absent when the manifest says `tile: false`. */
  Tile?: ComponentType<PaneProps>;
  Full: ComponentType<PaneProps>;
  /** Counters shown in the frame's title row ("3 ✗"). */
  Counters?: ComponentType;
  /** The pane holds danger or something that needs the user: its edge turns red. */
  alert?: (s: BoardState) => boolean;
}
