// A pane is a manifest, a tile and a full view (PLAN 9.2). definePane registers it.
import { register } from "./registry";
import type { PaneModule } from "./types";

export function definePane(pane: PaneModule): PaneModule {
  register(pane);
  return pane;
}
