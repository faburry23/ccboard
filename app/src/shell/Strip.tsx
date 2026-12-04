// The strip across the top (PLAN 3.2): the state's icon and word in its colour, how
// long in that state, what Claude is doing, the project and the turn. Idle looks idle:
// nothing moves unless Claude is working. With several Claude Code sessions running, one
// row per session below it; a click on a row puts that session on the board.
import { useEffect, useState } from "react";

import { hint } from "../lib/keys";
import { useCurrentNotice } from "../lib/notice";
import { sendPaneKey } from "../lib/paneKeys";
import { useUi } from "../store/ui";
import { entries } from "../store/slices";
import { useBoard } from "../store/store";
import type { LiveSession, LiveState } from "../store/types";
import { liveSubscribe } from "../transport/live";
import { useBoardApi } from "./context";

export const WORDS: Record<LiveState, [string, string]> = {
  working: ["◐", "WORKING"],
  your_turn: ["✓", "YOUR TURN"],
  needs_approval: ["⚠", "NEEDS APPROVAL"],
  needs_input: ["▣", "NEEDS INPUT"],
  not_running: ["○", "NOT RUNNING"],
};

export function elapsed(since: number | null | undefined, now: number): string {
  if (since == null) return "";
  const s = Math.max(0, Math.floor((now - since) / 1000));
  if (s < 60) return `${s}s`;
  if (s < 3600)
    return `${Math.floor(s / 60)}m${String(s % 60).padStart(2, "0")}s`;
  return `${Math.floor(s / 3600)}h${String(Math.floor((s % 3600) / 60)).padStart(2, "0")}m`;
}

/** The last part of a folder: the project's name. */
const projectOf = (cwd: string | null | undefined) =>
  (cwd ?? "").split("/").filter(Boolean).pop() ?? "";

/** One row per running session when there are several (3.2): its state, how long, its
 * project. The one on the board is marked; a click on another follows it instead. */
export function SessionRows({ now }: { now: number }) {
  const live = useBoard((s) => s.live);
  const current = useBoard((s) => s.session?.id ?? null);
  const pinned = useBoard((s) => s.pinned);
  const api = useBoardApi();
  // the pinned session ended, or it is the only one left: back to following live, so the
  // board is never stuck on a session that is gone
  const back =
    pinned != null && !live.some((r) => r.id === pinned && live.length > 1);
  useEffect(() => {
    if (!back) return;
    // following live again ends a replay too (review BRD-12)
    useBoard.setState({ pinned: null, replaying: null });
    api.send(liveSubscribe());
  }, [back, api]);
  if (live.length < 2) return null;
  const show = (r: LiveSession) => {
    if (r.id === current) return;
    // the board follows that session now, not a replay (review BRD-12)
    useBoard.setState({ pinned: r.id, replaying: null });
    api.send({
      type: "subscribe",
      sub: "main",
      project: null,
      session: r.id,
      history: "all",
    });
  };
  return (
    <div className="strip-rows" aria-label="running sessions">
      {live.map((r) => {
        const [icon, word] = WORDS[r.state] ?? WORDS.not_running;
        const here = r.id === current;
        return (
          <button
            type="button"
            key={r.id}
            className={`strip-row state-${r.state}${here ? " current" : ""}`}
            data-session={r.id}
            title={here ? "on the board" : "show this session on the board"}
            onClick={() => show(r)}
          >
            <span className="strip-state">
              {icon} {word}
            </span>
            {r.state === "working" && r.since ? (
              <span className="strip-time"> · {elapsed(r.since, now)}</span>
            ) : null}
            <span className="strip-row-where">
              {" "}
              · {projectOf(r.cwd) || r.id.slice(0, 8)}
            </span>
            {here ? <span className="dim"> · on the board</span> : null}
          </button>
        );
      })}
    </div>
  );
}

export function Strip() {
  const status = useBoard((s) => s.status);
  const session = useBoard((s) => s.session);
  const meta = useBoard((s) => s.meta);
  const none = useBoard((s) => s.none);
  const notice = useCurrentNotice();
  const paused = useUi((s) => s.paused.size);
  const keys = useUi((s) => s.keys);
  const lastTurn = useBoard((s) =>
    Math.max(
      0,
      ...entries<{ turn?: number }>(s.slices.turns ?? null).map(
        (t) => t.turn ?? 0,
      ),
    ),
  );
  const connection = useBoard((s) => s.connection);
  // read only while offline: it changes with every frame
  const lastUpdate = useBoard((s) =>
    s.connection === "open" ? null : s.lastUpdate,
  );
  const offline = connection !== "open";
  const state: LiveState = status?.state ?? "not_running";
  const working = state === "working";
  // several sessions: a working one in the rows ticks too
  const rowsWorking = useBoard(
    (s) => s.live.length > 1 && s.live.some((r) => r.state === "working"),
  );
  const ticking =
    working || rowsWorking || (offline && connection !== "refused");
  const [now, setNow] = useState(() => Date.now());
  useEffect(() => {
    if (!ticking) return; // idle looks idle: no timer
    setNow(Date.now());
    const t = setInterval(() => setNow(Date.now()), 1000);
    return () => clearInterval(t);
  }, [ticking]);
  const [icon, word] = WORDS[state];
  const project = (session?.cwd ?? "").split("/").filter(Boolean).pop() ?? "";
  // the session's meta is sent once; the turns slice grows as turns start
  const turns = Math.max(
    typeof meta.turns === "number" ? meta.turns : 0,
    lastTurn,
  );
  return (
    <>
      <div className={`strip state-${state}`} data-testid="strip">
        <span className="strip-state">
          {icon} {word}
        </span>
        {working && status?.since ? (
          <span className="strip-time"> · {elapsed(status.since, now)}</span>
        ) : null}
        {status?.doing && (working || state === "needs_approval") ? (
          <span className="strip-doing"> · {status.doing}</span>
        ) : null}
        {offline ? (
          <span className="strip-offline">
            {" "}
            {connection === "refused"
              ? " · refused: open the address the server printed"
              : " · disconnected"}
            {lastUpdate ? ` · last update ${elapsed(lastUpdate, now)} ago` : ""}
          </span>
        ) : null}
        {paused ? (
          <button
            type="button"
            className="strip-paused"
            onClick={() =>
              document
                .querySelectorAll(".leaf")
                .forEach((leaf) => sendPaneKey(leaf, "follow"))
            }
          >
            ⏸ {paused} pane{paused === 1 ? "" : "s"} paused ·{" "}
            {hint("follow", keys)}
          </button>
        ) : null}
        {notice ? <span className="strip-notice">{notice}</span> : null}
        <span className="strip-where">
          {none
            ? "No Claude Code session found in a project yet. Run `ccboard init` to install the hook, or start Claude Code."
            : project
              ? `${project} · turn ${turns}`
              : ""}
        </span>
      </div>
      <SessionRows now={now} />
    </>
  );
}
