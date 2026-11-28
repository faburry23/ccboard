# Writing a pane

A pane is one module of the board that shows one kind of information: commands, diffs,
cost and so on. Each pane lives in its own folder, `app/src/panes/<name>/`, with four
files: `manifest.ts`, `Tile.tsx`, `Full.tsx` and a test.

A pane has two renderings. The **tile** is small: a few lines, no scrolling, shown when
the pane's rectangle is below the size its manifest declares. The **full view** is large:
everything, with scrolling and controls. The board picks one by size; the user does not.

## The manifest

```ts
export interface PaneManifest {
  id: string;                      // "commands"
  title: string;                   // "Commands"
  kind: "passive" | "active";
  slices: SliceName[];             // which store slices the pane reads, e.g. ["calls", "status"]
  tileThreshold: { w: number; h: number }; // show the tile when the leaf is smaller (CSS px)
  keys: KeyDef[];                  // id, default, what, scope: "pane" | "entries"
  maxEntries?: number;             // default 2000
}
```

A **passive** pane only redraws when new data arrives and may stay visible all day. An
**active** pane (a game, an animated chart) has its own loop, which runs only while the
pane is visible and focused or zoomed.

## The props

```ts
export interface PaneProps {
  mode: "tile" | "full";
  visible: boolean;                // false when hidden, zoomed away, or the window is hidden
  focused: boolean;
  selection: Selection | null;
  select(sel: Selection): void;
  copy(text: string): void;
  requestHistory(turn: number): Promise<Event[]>;
  filter: string;                  // current filter text for this pane ("" when none)
  following: boolean; pause(): void; follow(): void;
}
```

## Rules

- Read data **only** from the store slices listed in the manifest, with the store's
  hooks. Never import the transport. Never use `fetch`, `localStorage`, or any browser
  API that reaches outside the page.
- Everything a pane shows must already be in a slice. If something is missing, add it to
  the slice in the Rust core (and to the frames), not to the pane.
- An active pane starts its loop in an effect that depends on
  `visible && (focused || mode === "full" && zoomed)` and stops it in the cleanup.
- Per-entry state (expanded, selected) lives in a `Map` keyed by the event's `seq`.
- Declare every key the pane handles in its manifest, so the board can detect clashes and
  show hints with the current key.
- A pane that throws is caught by its frame's error boundary: the frame shows
  "failed · reload" and the other panes keep running.
- Every pane has a test that renders its tile and its full view from a fixture and checks
  the key facts (counts, first line, status glyph).
