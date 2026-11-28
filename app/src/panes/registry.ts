// Every built-in pane by id. Panes add themselves here (steps 3.3 to 3.5).
import type { PaneModule } from "./types";

export const PANES: Record<string, PaneModule> = {};

export function register(pane: PaneModule): void {
  PANES[pane.manifest.id] = pane;
}
