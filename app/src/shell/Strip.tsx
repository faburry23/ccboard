// The strip across the top (PLAN 3.2): the state's icon and word in its colour, how
// long in that state, what Claude is doing, the project and the turn. Idle looks idle:
// nothing moves unless Claude is working. While a running Claude Code session is not the
// one on the board, one row per running session below it; a click on a row locks the
// window onto that session (FLW-4).
import { useEffect, useRef, useState } from "react";

import { hint } from "../lib/keys";
import { notify, useCurrentNotice } from "../lib/notice";
import { sendPaneKey } from "../lib/paneKeys";
import { useUi } from "../store/ui";
import { entries } from "../store/slices";
import { useBoard } from "../store/store";
import {
  hasLog,
  type ClientFrame,
  type LiveSession,
  type LiveState,
} from "../store/types";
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

/** What the window does when a session starts or the one on the board ends (FLW-5;
 * crates/core follow::ON_NEW_SESSION, ON_SESSION_END). Both default to `ask`. */
export const ON_NEW_SESSION = "follow.on_new_session";
export const ON_SESSION_END = "follow.on_session_end";
export const FOLLOW_CHOICES = ["switch", "ask", "stay"] as const;
export type FollowChoice = (typeof FOLLOW_CHOICES)[number];

/** A follow setting's value, `ask` when unset or unknown. */
export function followChoice(
  settings: Record<string, unknown>,
  key: string,
): FollowChoice {
  const v = settings[key];
  return (FOLLOW_CHOICES as readonly unknown[]).includes(v)
    ? (v as FollowChoice)
    : "ask";
}

/** A line for the debug log (owner's note 20): why the window followed a session, asked,
 * or let go. Ids, counts and yes/no only, never a folder or a session's content; the
 * hub keeps it short and plain and writes it only while the debug log is on. */
export function trace(
  send: (f: ClientFrame) => void,
  what: string,
  data: Record<string, unknown> = {},
): void {
  send({ type: "log", what, data });
}

/** The setting that keeps the window's lock across restarts (FLW-4). A setting, not
 * `localStorage`: the app's server takes a free port at each start, so the page's origin,
 * and its storage, change every time (Decisions log). */
export const LOCK_KEY = "follow.lock";
/** The session the window last showed: a restart reopens on it while it runs, locked or
 * not (owner, 2026-12-09). */
export const LAST_KEY = "follow.last";

const savedOf = (settings: Record<string, unknown>, key: string) =>
  typeof settings[key] === "string" ? (settings[key] as string) : null;
/** The saved lock, if any. */
export const lockOf = (settings: Record<string, unknown>) =>
  savedOf(settings, LOCK_KEY);
/** The session last shown, if any. */
export const lastOf = (settings: Record<string, unknown>) =>
  savedOf(settings, LAST_KEY);

/** Keep `id` (or nothing) under `key`, here at once and in the settings. */
function save(
  key: string,
  id: string | null,
  send: (f: ClientFrame) => void,
): void {
  const settings = useBoard.getState().settings;
  if (savedOf(settings, key) === id) return;
  const next = { ...settings };
  if (id == null) delete next[key];
  else next[key] = id;
  useBoard.setState({ settings: next });
  send({ type: "settings_put", values: { [key]: id } });
}

const saveLock = (id: string | null, send: (f: ClientFrame) => void) =>
  save(LOCK_KEY, id, send);

/** Put a session on the board: a tab, Follow, Switch, go to, `F`, a continuation, the
 * restart. It never locks (owner, 2026-12-09: a pick is not a lock); moving to another
 * session than the locked one lets the lock go. */
export function follow(
  id: string,
  send: (f: ClientFrame) => void,
  why: string,
): void {
  const { pinned } = useBoard.getState();
  trace(send, "follow", { id, why });
  const away = pinned != null && pinned !== id;
  useBoard.setState({ replaying: null, ...(away ? { pinned: null } : {}) });
  if (away) saveLock(null, send);
  save(LAST_KEY, id, send);
  send({
    type: "subscribe",
    sub: "main",
    project: null,
    session: id,
    history: "all",
  });
}

/** The 🔒 toggle, locking: the window stays on the session it shows; it never moves it
 * (FLW-4, as the owner decided 2026-12-08 and 2026-12-09). */
export function lockHere(send: (f: ClientFrame) => void): void {
  const id = useBoard.getState().session?.id;
  if (!id) return;
  trace(send, "lock", { id });
  useBoard.setState({ pinned: id });
  saveLock(id, send);
}

/** The 🔒 toggle, letting go: the window stays where it is, and may move by itself again. */
export function unlock(send: (f: ClientFrame) => void): void {
  trace(send, "unlock", { id: useBoard.getState().pinned });
  useBoard.setState({ pinned: null });
  saveLock(null, send);
}

/** A continuation of the window's session (FLW-5b) is followed whatever the settings,
 * and a lock moves with it; during a replay only the lock and the way back move. */
function carryOn(to: string, send: (f: ClientFrame) => void): void {
  const { pinned, replaying, returnTo } = useBoard.getState();
  if (replaying) {
    if (pinned != null) {
      useBoard.setState({ pinned: to });
      saveLock(to, send);
    }
    if (returnTo != null) useBoard.setState({ returnTo: to });
    return;
  }
  follow(to, send, "continuation");
  if (pinned != null) {
    useBoard.setState({ pinned: to });
    saveLock(to, send);
  }
}

/** The question's third answer, "New window", waits for more than one window (owner's
 * notes 10 and 18): the code path is here, the button is not shown until then. */
export const NEW_WINDOW = false;

export type NewAnswer = "switch" | "stay" | "window";

/** The answer to "New session in <project>" (FLW-5c). */
export function answerNew(
  id: string,
  answer: NewAnswer,
  send: (f: ClientFrame) => void,
): void {
  trace(send, "answer", { id, answer });
  useBoard.setState({ asking: null });
  if (answer === "switch") follow(id, send, "answer: switch");
  // "window": a window of its own (note 10); until then the board stays, as on Stay
}

/** A session started that does not carry on this window's (FLW-5c): `on_new_session`
 * says what to do. A lock means "do not move me by yourself", not "do not tell me"
 * (owner, 2026-12-08): a locked window asks, also where `switch` would have moved it. A
 * replay or an empty board does nothing. The newest one asks, replacing an older
 * question. */
function started(added: string[], send: (f: ClientFrame) => void): string {
  const s = useBoard.getState();
  const id = added[added.length - 1];
  if (id == null) return "none started";
  if (s.replaying) return "nothing: a replay";
  if (!s.session) return "nothing: no session on the board";
  const choice = followChoice(s.settings, ON_NEW_SESSION);
  if (choice === "stay") return "nothing: stay";
  if (choice === "switch" && s.pinned == null) {
    follow(id, send, "setting: switch");
    return "switched";
  }
  useBoard.setState({ asking: id });
  return "asked";
}

/** The session on the board ended in a `live` list (FLW-5d). `switch` moves to the
 * running one most recently active, saying so for a few seconds; `ask` and `stay` leave
 * the board on it (the banner asks or only says so); a locked window is never moved by
 * itself, so it asks (owner, 2026-12-08). Nothing else running: every setting stays. */
function endedOnBoard(id: string, send: (f: ClientFrame) => void): boolean {
  const s = useBoard.getState();
  if (followChoice(s.settings, ON_SESSION_END) !== "switch") return false;
  if (s.pinned != null) return false;
  const next = newestRunning(s.live, id);
  if (!next) return false;
  useBoard.setState({ ended: null });
  follow(next.id, send, "end: switch");
  const name = (cwd: string | null | undefined, x: string) =>
    projectOf(cwd) || x.slice(0, 8);
  notify(`${name(s.session?.cwd, id)} ended, now ${name(next.cwd, next.id)}`);
  return true;
}

/** What the window does when the running sessions change (FLW-5). */
export function useFollowPolicy(): void {
  const change = useBoard((s) => s.liveChange);
  const known = useBoard((s) => s.liveKnown);
  const api = useBoardApi();
  // the connection's first list is what runs, not what started (FLW-5b): say which it
  // was, the baseline every later change is measured against (owner's note 22)
  // what the board holds once a session has arrived (owner's note 33: an empty board at
  // some starts): the session, still loading or not, how many events
  const shownId = useBoard((s) => s.session?.id ?? null);
  const loading = useBoard((s) => s.loading);
  useEffect(() => {
    if (shownId == null) return;
    const s = useBoard.getState();
    trace(api.send, "shows", {
      session: shownId,
      loading,
      events: s.events.length,
      replaying: s.replaying != null,
    });
  }, [shownId, loading, api]);
  useEffect(() => {
    if (!known) return;
    const s = useBoard.getState();
    trace(api.send, "first list", {
      sessions: s.live.map((r) => r.id),
      board: s.session?.id ?? null,
      locked: s.pinned,
    });
  }, [known, api]);
  useEffect(() => {
    if (!change) return;
    const s = useBoard.getState();
    const facts = {
      added: change.added,
      continued: change.continued,
      ended: change.ended,
      ...change.why,
      locked: s.pinned,
      on_new_session: followChoice(s.settings, ON_NEW_SESSION),
      on_session_end: followChoice(s.settings, ON_SESSION_END),
    };
    if (change.continued) carryOn(change.continued, api.send);
    // moved on: the sessions that started are not asked about in the same breath
    if (change.ended && endedOnBoard(change.ended, api.send)) {
      trace(api.send, "live change", { ...facts, outcome: "moved on: ended" });
      return;
    }
    const outcome = started(change.added, api.send);
    trace(api.send, "live change", { ...facts, outcome });
  }, [change, api]);
}

/** "New session in <project> · Switch · Stay" (FLW-5c), in the strip line. */
function NewSessionQuestion() {
  const asked = useBoard((s) => s.live.find((r) => r.id === s.asking) ?? null);
  const api = useBoardApi();
  if (!asked) return null;
  const answer = (a: NewAnswer) => answerNew(asked.id, a, api.send);
  return (
    <span className="strip-question" role="status">
      New session in {projectOf(asked.cwd) || asked.id.slice(0, 8)} ·{" "}
      <button type="button" onClick={() => answer("switch")}>
        Switch
      </button>{" "}
      ·{" "}
      <button type="button" onClick={() => answer("stay")}>
        Stay
      </button>
      {NEW_WINDOW ? (
        <>
          {" "}
          ·{" "}
          <button type="button" onClick={() => answer("window")}>
            New window
          </button>
        </>
      ) : null}
    </span>
  );
}

/** The running session started last. */
export function newestStarted(live: LiveSession[]): LiveSession | null {
  return live
    .filter(hasLog)
    .reduce<LiveSession | null>(
      (best, r) =>
        best == null || (r.started ?? 0) > (best.started ?? 0) ? r : best,
      null,
    );
}

/** "Follow newest" (`F`): the board picks the running session started last itself and
 * follows it, letting a lock go. Never the hub's `any`, which picks once at start and
 * stays (FLW-3): asking it went back to that pick, even ended (owner's test,
 * 2026-12-09). With no running session listed, the hub's pick is all there is. */
export function followNewest(send: (f: ClientFrame) => void): void {
  const s = useBoard.getState();
  const newest = newestStarted(s.live);
  trace(send, "follow newest", { had_lock: s.pinned, to: newest?.id ?? null });
  if (s.pinned != null) unlock(send);
  if (newest) follow(newest.id, send, "newest");
  else {
    useBoard.setState({ replaying: null });
    send(liveSubscribe(null));
  }
  notify("following the newest session");
}

/** The rows' order: oldest on the left, a new session added on the right, like tabs
 * (owner, 2026-12-08; the hub lists the newest first). */
export const byStart = (live: LiveSession[]) =>
  [...live].sort((a, b) => (a.started ?? 0) - (b.started ?? 0));

/** Rows show while a running session is not the one on the board (FLW-4). */
export const showsRows = (live: LiveSession[], current: string | null) =>
  live.some((r) => r.id !== current);

/** One row per running session while one of them is not on the board (3.2, FLW-4): its
 * state, how long, its project. The one on the board is marked; a click on another locks
 * the window onto it. */
export function SessionRows({ now }: { now: number }) {
  const live = useBoard((s) => s.live);
  const endedTabs = useBoard((s) => s.endedTabs);
  const current = useBoard((s) => s.session?.id ?? null);
  const pinned = useBoard((s) => s.pinned);
  const api = useBoardApi();
  const known = useBoard((s) => s.liveKnown && s.settingsLoaded);
  const restored = useRef(false);
  // at start and after a reconnect the page follows the hub's pick: back to the session
  // it last showed while that runs, and its lock with it when it was locked (owner,
  // 2026-12-09); a saved lock whose session no longer runs is forgotten. Once per
  // connection, when both the first list and the settings have come
  useEffect(() => {
    if (!known) {
      restored.current = false;
      return;
    }
    if (restored.current) return;
    restored.current = true;
    const s = useBoard.getState();
    if (s.replaying) return;
    const runs = (id: string | null) =>
      id != null && s.live.some((r) => r.id === id);
    const lock = lockOf(s.settings);
    // the session last shown while it runs, else the hub's pick; followed by its id even
    // when the hub picked it already: the owner's board stayed empty on the hub's pick at
    // some starts and showed at once when followed by id (the owner's log, 2026-12-09)
    const saved = [lastOf(s.settings), lock].find((id) => runs(id)) ?? null;
    const target = saved ?? s.session?.id ?? null;
    if (lock != null && !runs(lock)) {
      trace(api.send, "lock forgotten: not running", { id: lock });
      saveLock(null, api.send);
    }
    if (target == null) return;
    follow(target, api.send, saved ? "restore" : "start");
    if (lock === target) {
      trace(api.send, "lock restored", { id: lock });
      useBoard.setState({ pinned: lock });
    }
  }, [known, api]);
  // a running session gets a tab once it has a conversation (owner's note 34)
  const tabs = byStart([...live.filter(hasLog), ...endedTabs]);
  if (!showsRows(tabs, current)) return null;
  const show = (r: LiveSession) => {
    if (r.id !== current) follow(r.id, api.send, "tab");
  };
  return (
    <div className="strip-rows" aria-label="running sessions">
      {tabs.map((r) => {
        const over = endedTabs.some((t) => t.id === r.id);
        const [icon, word] = over
          ? ["○", "ENDED"]
          : (WORDS[r.state] ?? WORDS.not_running);
        const here = r.id === current;
        const locked = r.id === pinned;
        const row = (
          <button
            type="button"
            key={r.id}
            className={`strip-row state-${r.state}${here ? " current" : ""}${over ? " ended" : ""}`}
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
            {locked ? (
              <span
                className="strip-row-lock"
                title="the window is locked on it"
              >
                {" "}
                🔒
              </span>
            ) : null}
          </button>
        );
        if (!over) return row;
        // an ended session's tab stays until closed (owner's note 24)
        return (
          <span className="strip-tab" key={r.id}>
            {row}
            <button
              type="button"
              className="strip-close"
              aria-label={`close ${projectOf(r.cwd) || r.id.slice(0, 8)}`}
              title="close this tab"
              onClick={() => closeTab(r.id, api.send)}
            >
              ×
            </button>
          </span>
        );
      })}
    </div>
  );
}

/** × on an ended session's tab (owner's note 24): the tab goes; when it was the one on
 * the board, the newest running session takes its place (none running: the board stays). */
export function closeTab(id: string, send: (f: ClientFrame) => void): void {
  const s = useBoard.getState();
  trace(send, "close tab", { id, on_board: s.session?.id === id });
  useBoard.setState({ endedTabs: s.endedTabs.filter((t) => t.id !== id) });
  if (s.session?.id !== id) return;
  const next = newestStarted(s.live);
  if (next) follow(next.id, send, "tab closed");
}

/** The running session most recently active (its state's start), not `but`. */
export function newestRunning(
  live: LiveSession[],
  but: string | null,
): LiveSession | null {
  const when = (r: LiveSession) => r.since ?? r.started ?? 0;
  return live
    .filter((r) => r.id !== but && hasLog(r))
    .reduce<LiveSession | null>(
      (best, r) => (best == null || when(r) > when(best) ? r : best),
      null,
    );
}

/** "This session ended" when the session on the board stops running (FLW-4b): go to the
 * running one most recently active (locking onto it), or stay. With none running, or
 * under `stay`, the words alone; under `switch` the window has moved (FLW-5d). */
export function EndedBanner() {
  // not again for a session the user already said "stay" to: its tab says ENDED
  const ended = useBoard((s) =>
    s.ended != null &&
    s.ended === s.session?.id &&
    !s.replaying &&
    !s.stayed.includes(s.ended)
      ? s.ended
      : null,
  );
  const live = useBoard((s) => s.live);
  // `stay` says so quietly, no question (FLW-5d, note 19); `switch` has moved already
  const asks = useBoard(
    (s) => followChoice(s.settings, ON_SESSION_END) !== "stay",
  );
  const api = useBoardApi();
  if (ended == null) return null;
  const next = asks ? newestRunning(live, ended) : null;
  return (
    <div className="strip-ended" role="status">
      This session ended
      {next ? (
        <>
          {" · "}
          <button
            type="button"
            onClick={() => {
              useBoard.setState({ ended: null });
              follow(next.id, api.send, "go to");
            }}
          >
            go to {projectOf(next.cwd) || next.id.slice(0, 8)}
          </button>
          {" · "}
          <button
            type="button"
            onClick={() => {
              trace(api.send, "ended: stay", { id: ended });
              useBoard.setState((s) => ({
                ended: null,
                stayed: [...s.stayed, ended],
              }));
            }}
          >
            stay
          </button>
        </>
      ) : null}
    </div>
  );
}

/** The lock, a toggle before the project (owner, 2026-12-09): 🔓 locks the window on
 * the session it shows, 🔒 lets go; neither moves the window. Locked, it is never moved
 * by itself (a new session asks, an end asks). */
function LockButton() {
  const shown = useBoard((s) =>
    s.session && !s.replaying ? s.session.id : null,
  );
  const locked = useBoard((s) => s.pinned != null && s.pinned === shown);
  const api = useBoardApi();
  if (shown == null) return null;
  return (
    <button
      type="button"
      className={`strip-lock${locked ? " locked" : ""}`}
      aria-label={locked ? "locked on this session" : "lock on this session"}
      aria-pressed={locked}
      title={
        locked
          ? "Locked: the window does not move by itself. Click to unlock; it stays here."
          : "Lock the window on this session: it will not move by itself."
      }
      onClick={() => (locked ? unlock(api.send) : lockHere(api.send))}
    >
      {locked ? "🔒" : "🔓"}
    </button>
  );
}

export function Strip() {
  useFollowPolicy();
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
  // rows shown: a working one in them ticks too
  const rowsWorking = useBoard(
    (s) =>
      showsRows(s.live, s.session?.id ?? null) &&
      s.live.some((r) => r.state === "working"),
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
        <NewSessionQuestion />
        {notice ? <span className="strip-notice">{notice}</span> : null}
        <span className="strip-where">
          <LockButton />
          {none
            ? "No Claude Code session found in a project yet. Run `ccboard init` to install the hook, or start Claude Code."
            : project
              ? `${project} · turn ${turns}`
              : ""}
        </span>
      </div>
      <EndedBanner />
      <SessionRows now={now} />
    </>
  );
}
