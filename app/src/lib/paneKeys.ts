// Keys reach the focused pane as events on its leaf, so a pane handles only the keys
// its manifest declares and never listens to the whole window.
import { createContext, useContext, useEffect } from "react";

export const LeafContext = createContext<EventTarget | null>(null);
/** The leaf's own settings (its `args`), for what a pane shows outside its view: the
 * title row's counters (phase 9.4c). */
export const LeafArgs = createContext<Record<string, unknown>>({});

export const PANE_KEY = "ccboard-key";

/** Tell the focused leaf about an action. */
export function sendPaneKey(target: EventTarget, action: string): void {
  target.dispatchEvent(new CustomEvent(PANE_KEY, { detail: action }));
}

/** Run `fn` when the pane's leaf gets `action`. */
export function usePaneKey(action: string, fn: () => void): void {
  const target = useContext(LeafContext);
  useEffect(() => {
    if (!target) return;
    const on = (e: Event) => {
      if ((e as CustomEvent).detail === action) fn();
    };
    target.addEventListener(PANE_KEY, on);
    return () => target.removeEventListener(PANE_KEY, on);
  }, [target, action, fn]);
}
