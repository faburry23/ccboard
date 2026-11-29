// A pane is a manifest, a full view and, for a state pane, a tile (PLAN 9.2;
// additions.md 9.1). definePane registers it.
import { register } from "./registry";
import type { PaneModule } from "./types";

export function definePane(pane: PaneModule): PaneModule {
  const tiled = pane.manifest.tile !== false;
  if (tiled !== Boolean(pane.Tile && pane.manifest.tileThreshold))
    throw new Error(
      `pane ${pane.manifest.id}: a Tile and a tileThreshold, or tile: false`,
    );
  register(pane);
  return pane;
}
