// Following (PLAN 3.3): a pane sticks to the newest entry while Claude works. It pauses
// when the user scrolls up, clicks, expands, filters or a selection arrives; it
// follows again after N seconds without interaction, on End or f, on a click on the
// marker, or when scrolled to the bottom. Entries that arrive while paused start under
// a "── new ──" divider.
import { useCallback, useEffect, useRef, useState } from "react";

import { useBoard } from "../store/store";
import { useUi } from "../store/ui";
import { useNeedle } from "./find";

export const FOLLOW_AGAIN_SECONDS = 20;

export interface FollowState {
  following: boolean;
  /** Seconds left before following again (while paused). */
  left: number;
  pause(): void;
  follow(): void;
}

/** A leaf's following state. Each `pause()` starts the countdown over. */
export function useFollowState(
  seconds: number = FOLLOW_AGAIN_SECONDS,
  /** An active filter keeps the pane paused: no countdown (the reference). */
  filtering = false,
): FollowState {
  const [following, setFollowing] = useState(true);
  const [touched, setTouched] = useState(0);
  const [left, setLeft] = useState(seconds);
  const follow = useCallback(() => setFollowing(true), []);
  const pause = useCallback(() => {
    setFollowing(false);
    setTouched((n) => n + 1);
  }, []);
  useEffect(() => {
    if (following || filtering) return;
    setLeft(seconds);
    const tick = setInterval(() => setLeft((l) => Math.max(0, l - 1)), 1000);
    const back = setTimeout(() => setFollowing(true), seconds * 1000);
    return () => {
      clearInterval(tick);
      clearTimeout(back);
    };
  }, [following, touched, seconds, filtering]);
  return { following, left, pause, follow };
}

/** Where the "── new ──" divider goes: the first entry that arrived while paused. Not
 * during a replay, and a filter that changes the list is not new entries (additions 4;
 * review BRD-11). */
export function useNewDivider(
  count: number,
  following: boolean,
): number | null {
  // entries that arrive while the window is in the background are new too (the reference)
  const away = useUi((s) => !s.windowVisible);
  const replaying = useBoard((s) => s.replaying != null);
  const needle = useNeedle();
  const looking = (following && !away) || replaying;
  const atPause = useRef<number | null>(null);
  const [from, setFrom] = useState<number | null>(null);
  // the filter changed: the count is of another list now, counted from here
  const lastNeedle = useRef(needle);
  useEffect(() => {
    if (lastNeedle.current === needle) return;
    lastNeedle.current = needle;
    if (atPause.current != null) atPause.current = count;
    setFrom(null);
  }, [needle, count]);
  useEffect(() => {
    if (looking) {
      atPause.current = null;
      setFrom(null);
      return;
    }
    if (atPause.current == null) atPause.current = count;
    if (count > atPause.current && from == null) setFrom(atPause.current);
  }, [count, looking, from]);
  return from;
}
