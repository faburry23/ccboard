// Short notices in the strip (additions.md section 6, the reference's toasts): one line,
// shown for 3 s, the newest replacing the one before. "copied command (3 lines)",
// "turn 12 is not in this session", "zoomed · z shows every pane".
import { useEffect, useState } from "react";
import { create } from "zustand";

export const NOTICE_MS = 3000;

export const useNotice = create<{ text: string; at: number } | null>(
  () => null,
);

export function notify(text: string, now: number = Date.now()): void {
  useNotice.setState({ text, at: now }, true);
}

/** The notice to show now; its own timer hides it (no timer when there is none). */
export function useCurrentNotice(): string | null {
  const notice = useNotice();
  const [shown, setShown] = useState<string | null>(null);
  useEffect(() => {
    if (!notice) return;
    setShown(notice.text);
    const t = setTimeout(() => setShown(null), NOTICE_MS);
    return () => clearTimeout(t);
  }, [notice]);
  return shown;
}

/** "copied 3 lines". */
export function copied(text: string): string {
  const lines = text.split("\n").length;
  return `copied ${lines} line${lines === 1 ? "" : "s"}`;
}
