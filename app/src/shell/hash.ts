// The board's actions by the address's #fragment (PLAN 9.1): the desktop app's tray and
// menu bar act through `location.hash`, never through Tauri IPC (section 4.1).
//   #screen/<help|settings|sessions|export|search>   a screen (#screen/help/<s> scrolls)
//   #key/<id>                                  a board key by its id (zoom, pane_menu…)
//   #layout/<preset>                           a preset layout
//   #theme/<system|dark|light>, #density/<comfortable|compact>
//   #menu/<save_layout|load_layout>            the pane menu, open at that step
// `#sessions` (the tray's, before the grammar) still works. Anything else is ignored.
import { isPreset } from "../layout/tree";
import { DEFAULT_KEYS } from "../lib/keys";
import type { Screen } from "../store/ui";

export type HashAction =
  | { kind: "screen"; screen: Screen; section?: string }
  | { kind: "key"; id: string }
  | { kind: "layout"; preset: string }
  | { kind: "theme"; value: "system" | "dark" | "light" }
  | { kind: "density"; value: "comfortable" | "compact" }
  | { kind: "menu"; step: "name" | "layout" };

const SCREENS: Screen[] = ["help", "settings", "sessions", "export", "search"];
const THEMES = ["system", "dark", "light"] as const;
const DENSITIES = ["comfortable", "compact"] as const;

/** What a #fragment asks for, or null when the board does not know it. */
export function parseHash(hash: string): HashAction | null {
  const h = hash.replace(/^#/, "");
  if (SCREENS.includes(h as Screen) && h !== "help")
    return { kind: "screen", screen: h as Screen }; // the tray's #sessions
  const [kind, value, more] = h.split("/");
  if (!value) return null;
  switch (kind) {
    case "screen":
      if (!SCREENS.includes(value as Screen)) return null;
      if (more && value !== "help") return null;
      return more
        ? { kind, screen: "help", section: more }
        : { kind, screen: value as Screen };
    case "key":
      return DEFAULT_KEYS.some((d) => d.id === value && d.scope === "board") &&
        !more
        ? { kind, id: value }
        : null;
    case "layout":
      return isPreset(value) && !more ? { kind, preset: value } : null;
    case "theme":
      return (THEMES as readonly string[]).includes(value) && !more
        ? { kind, value: value as (typeof THEMES)[number] }
        : null;
    case "density":
      return (DENSITIES as readonly string[]).includes(value) && !more
        ? { kind, value: value as (typeof DENSITIES)[number] }
        : null;
    case "menu":
      if (more) return null;
      if (value === "save_layout") return { kind, step: "name" };
      if (value === "load_layout") return { kind, step: "layout" };
      return null;
    default:
      return null;
  }
}
