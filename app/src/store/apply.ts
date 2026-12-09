// What each frame does to the store. Pure: (state, frame) → the fields that change.
import {
  EVENTS_MAX,
  SYSTEM_MAX,
  type BoardState,
  type LiveChange,
} from "./store";
import { applyDelta, fromSnapshot } from "./slices";
import {
  SLICES,
  hasLog,
  type BoardEvent,
  type LiveSession,
  type ServerFrame,
  type SliceName,
} from "./types";

const isSlice = (name: string): name is SliceName =>
  (SLICES as readonly string[]).includes(name);

function withEvents(events: BoardEvent[], more: BoardEvent[]): BoardEvent[] {
  const all = events.concat(more);
  return all.length > EVENTS_MAX ? all.slice(all.length - EVENTS_MAX) : all;
}

function tail(events: BoardEvent[], tailSeq: number): number {
  return events.reduce((m, e) => Math.max(m, e.seq), tailSeq);
}

/** The changes one frame makes. `now` is ms since 1970 (for "last update"). */
export function applyFrame(
  s: BoardState,
  f: ServerFrame,
  now: number,
): Partial<BoardState> {
  const touched = { lastUpdate: now };
  switch (f.type) {
    case "session":
      if (f.switched || s.session?.id !== f.session.id) {
        return {
          ...touched,
          session: f.session,
          meta: f.meta,
          none: null,
          slices: {},
          changed: {},
          project: null,
          file: null,
          events: [],
          tailSeq: 0,
          olderEvents: 0,
          loading: true,
          selection: null,
          taskOutput: {},
          // the new session's counts and recorder come after its greeting (review PRO-1)
          skipped: {},
          skippedShapes: {},
          recording: null,
          // the old session's bookmarks, sent as this one's, would replace them (PAN-27)
          marks: [],
          markList: [],
          marksLoaded: false,
          generation: s.generation + 1,
          ended: endedOnArrival(s, f.session.id),
          asking: s.asking === f.session.id ? null : s.asking,
        };
      }
      return {
        ...touched,
        session: f.session,
        meta: f.meta,
        none: null,
        loading: true,
        events: [],
        tailSeq: 0,
        olderEvents: 0,
      };
    case "none":
      return {
        ...touched,
        none: { project: f.project, recent: f.recent },
        session: null,
        status: null, // no session: the strip says NOT RUNNING, not the last state
        slices: {},
        events: [],
        loading: false,
      };
    case "snapshot":
      return {
        ...touched,
        events: withEvents(s.events, f.events),
        tailSeq: Math.max(f.tail_seq, tail(f.events, s.tailSeq)),
        // the last chunk says how many older events the first page left out (9.7b)
        olderEvents: f.before ?? s.olderEvents,
        loading: f.more,
      };
    case "events":
      if (f.history) return touched; // a history answer goes to the pane that asked
      return {
        ...touched,
        events: withEvents(s.events, f.events),
        tailSeq: tail(f.events, s.tailSeq),
        changed: f.replay ? s.changed : { ...s.changed, events: now },
      };
    case "state": {
      if (!isSlice(f.slice)) return touched;
      // one change (`delta`), or a tick's changes to the slice in order (`deltas`)
      const ops = f.deltas ?? (f.delta ? [f.delta] : null);
      const slice = f.slice;
      const next = ops
        ? ops.reduce(
            (v, op) => applyDelta(slice, v, op),
            s.slices[slice] ?? null,
          )
        : fromSnapshot(slice, f.snapshot);
      return {
        ...touched,
        slices: { ...s.slices, [slice]: next },
        // a snapshot is the past; only a delta is something that just arrived
        changed: ops ? { ...s.changed, [slice]: now } : s.changed,
      };
    }
    case "status": {
      const status = {
        state: f.state,
        detail: f.detail,
        since: f.since,
        doing: f.doing,
      };
      // the server repeats the status every 5 s: an unchanged one re-renders nothing
      const same =
        s.status != null &&
        (Object.keys(status) as (keyof typeof status)[]).every(
          (k) => s.status?.[k] === status[k],
        );
      return same ? touched : { ...touched, status };
    }
    case "select":
      return {
        ...touched,
        selection: {
          turn: f.turn,
          call: f.call,
          file: f.file,
          seq: f.seq,
          src: f.src,
          origin: f.origin,
        },
      };
    case "recorder":
      return { ...touched, recording: { on: f.on, stopped: f.stopped } };
    case "skipped":
      return { ...touched, skipped: f.counts, skippedShapes: f.shapes ?? {} };
    case "system":
      return {
        ...touched,
        system: f.sample,
        systemHistory: [...s.systemHistory, f.sample].slice(-SYSTEM_MAX),
        // a sample a second is not news: no accent edge, no unread dot for it
      };
    case "notes":
      return { ...touched, notes: f.text };
    case "marks":
      return {
        ...touched,
        marks: f.turns,
        markList: f.marks ?? f.turns.map((turn) => ({ turn })),
        marksLoaded: true,
      };
    case "settings":
      return { ...touched, settings: f.values, settingsLoaded: true };
    case "panes":
      return { ...touched, userPanes: f.panes };
    case "pane_reload":
      return {
        ...touched,
        paneReloads: {
          ...s.paneReloads,
          [f.id]: (s.paneReloads[f.id] ?? 0) + 1,
        },
      };
    case "query":
      return {
        ...touched,
        queryReplies: {
          ...s.queryReplies,
          [`${f.pane}:${f.req}`]: { result: f.result, error: f.error },
        },
      };
    case "task_output":
      return {
        ...touched,
        taskOutput: {
          ...s.taskOutput,
          [f.task_id]: { lines: f.lines, note: f.note },
        },
      };
    case "replay_state":
      return s.replaying
        ? {
            ...touched,
            replaying: {
              ...s.replaying,
              speed: f.speed,
              paused: f.paused,
              done: f.done,
            },
          }
        : touched;
    case "sessions":
      return { ...touched, sessions: f.rows };
    case "search":
      return { ...touched, searchHits: f.hits };
    case "approvals":
      return { ...touched, approvals: f.rows };
    case "days":
      return { ...touched, days: f.rows };
    case "export":
      return {
        ...touched,
        exported: {
          session: f.session,
          format: f.format,
          name: f.name,
          content: f.content,
        },
      };
    case "project_files":
      return {
        ...touched,
        project: { root: f.root, paths: f.paths, truncated: f.truncated },
      };
    case "file":
      return {
        ...touched,
        file: { path: f.path, content: f.content, note: f.note },
      };
    case "file_change":
      return {
        ...touched,
        fileChange: {
          session: f.session,
          call_id: f.call_id,
          path: f.path,
          files: f.files,
          note: f.note,
        },
      };
    case "file_history":
      return { ...touched, fileHistory: { path: f.path, rows: f.rows } };
    case "layouts":
      return { ...touched, layouts: f.names };
    case "layout":
      return { ...touched, layout: { name: f.name, tree: f.tree } };
    case "error":
      return {
        ...touched,
        errors: [...s.errors.slice(-19), { code: f.code, message: f.message }],
      };
    case "live": {
      const change = liveChange(s, f.sessions);
      // a continuation is not an end: the window moves on (FLW-5b)
      const ended = change?.continued ? null : endedNow(s, f.sessions);
      // ended in this very list: `on_session_end` acts on it (FLW-5d)
      const endedHere = ended != null && ended !== s.ended ? ended : null;
      return {
        ...touched,
        live: f.sessions,
        liveKnown: true,
        liveChange:
          change || endedHere
            ? {
                added: change?.added ?? [],
                continued: change?.continued ?? null,
                why: change?.why,
                ended: endedHere,
              }
            : null,
        asking: f.sessions.some((r) => r.id === s.asking) ? s.asking : null,
        ended,
        endedTabs: keptTabs(s, f.sessions, change),
      };
    }
    case "webhook_test":
      return { ...touched, webhookTest: { ok: f.ok, message: f.message } };
    default:
      return touched; // welcome, pong, replies a screen asked for, unknown types
  }
}

/** The session on the board ended when the list named it and this one does not (a
 * replay is not live); it stops being ended when it runs again (a resume; FLW-4b). The
 * list emptied on a reconnect is not a frame, so it never counts. */
function endedNow(s: BoardState, now: LiveSession[]): string | null {
  const id = s.session?.id ?? null;
  const runs = (list: LiveSession[], x: string | null) =>
    x != null && list.some((r) => r.id === x);
  if (!s.replaying && runs(s.live, id) && !runs(now, id)) return id;
  return runs(now, s.ended) ? null : s.ended;
}

/** A session put on the board while it does not run (back to live to a session that
 * ended meanwhile, a tab of one just closed): ended, so the banner says so. Not for a
 * replay's own session, nor before the running sessions are known (an older Claude Code
 * writes no live files). */
function endedOnArrival(s: BoardState, id: string): string | null {
  if (s.replaying || !s.liveKnown) return null;
  return s.live.some((r) => r.id === id) ? null : id;
}

/** What this list changed (FLW-5); null for the first list of a connection (what runs,
 * not what started) and when nothing started. The window's session is the one on the
 * board, or during a replay the lock. It carries on in a new session with its process
 * (`/clear`, a resume: it left the list in this same frame), or in a new session in its
 * folder while it does not run (`/exit`, then `claude` there again). */
function liveChange(s: BoardState, now: LiveSession[]): LiveChange | null {
  if (!s.liveKnown) return null;
  // new to the list at all (a /clear's new id counts at once), and new with a log: a
  // session is "started" when it has a conversation (owner's note 34)
  const freshAll = now.filter((r) => !s.live.some((p) => p.id === r.id));
  const wasLogged = (id: string) =>
    s.live.some((p) => p.id === id && hasLog(p));
  const freshLogged = now.filter((r) => hasLog(r) && !wasLogged(r.id));
  if (freshAll.length === 0 && freshLogged.length === 0) return null;
  const mine = s.replaying ? s.pinned : (s.session?.id ?? null);
  const before = s.live.find((r) => r.id === mine);
  const running = mine != null && now.some((r) => r.id === mine);
  const cwd = before?.cwd ?? (s.session?.id === mine ? s.session?.cwd : null);
  const byPid =
    before?.pid != null
      ? freshAll.find((r) => r.pid === before.pid)
      : undefined;
  // the same folder only with a log: `claude --resume`'s picker there is not the work
  // carrying on (owner's note 34, the advisor's reading of the log)
  const byDir = cwd ? freshLogged.find((r) => r.cwd === cwd) : undefined;
  const continued =
    mine != null && !running ? ((byPid ?? byDir)?.id ?? null) : null;
  return {
    added: freshLogged
      .map((r) => r.id)
      .filter((id) => id !== continued && id !== s.session?.id),
    continued,
    ended: null,
    why: {
      board: mine,
      board_running: running,
      same_pid: byPid != null,
      same_folder: byDir != null,
      folder_known: Boolean(cwd),
    },
  };
}

/** The ended sessions' tabs after this list (owner's note 24): a session that left it
 * stays as a tab, marked not running, until closed; one running again (a resume) is a
 * live tab again. A continuation's old id is not kept: the work carries on in the new one. */
function keptTabs(
  s: BoardState,
  now: LiveSession[],
  change: LiveChange | null,
): LiveSession[] {
  const runs = (id: string) => now.some((r) => r.id === id);
  const carried = change?.continued ? change.why?.board : null;
  // no tab for a session that never had a conversation, nor for one whose process goes
  // on under another id (a /clear or a resume, for any tab: owner's note 34)
  const goesOn = (r: LiveSession) =>
    r.pid != null && now.some((n) => n.pid === r.pid);
  const left = s.live
    .filter((r) => !runs(r.id) && r.id !== carried && hasLog(r) && !goesOn(r))
    .map((r) => ({ ...r, state: "not_running" as const }));
  const kept = s.endedTabs.filter(
    (t) => !runs(t.id) && !left.some((r) => r.id === t.id),
  );
  return kept.length === s.endedTabs.length && left.length === 0
    ? s.endedTabs
    : [...kept, ...left];
}
