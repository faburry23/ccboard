// The board's one store: the derived state's slices, a bounded ring of events, the
// live status and session, the selection and the UI state. Frames change it only
// through apply.ts; panes read it with hooks and never touch the transport.
import { create } from "zustand";

import type {
  BoardEvent,
  LiveSession,
  SessionInfo,
  SliceName,
  Status,
  UserPaneInfo,
} from "./types";
import type { SliceValue } from "./slices";

/** System samples kept (one a second while a pane shows them). */
export const SYSTEM_MAX = 120;

/** Events kept in memory; older ones are fetched again through `history`. */
export const EVENTS_MAX = 5000;

export interface Selection {
  turn: number;
  call?: string | null;
  file?: string | null;
  /** The clicked entry's log line; none: the start of the turn. */
  seq?: number | null;
  /** The pane it was made in ("commands", "turns"...). */
  src?: string | null;
  /** Who made it: "here", a leaf ("leaf:<path>") or another client's id. */
  origin: string;
}

/** "refused": the server closed with 4403 (a token from before it restarted). */
export interface Mark {
  turn: number;
  line?: number | null;
  label?: string;
}

export type Connection = "connecting" | "open" | "closed" | "refused";

/** What a `live` list changed against the one before it (FLW-5), for the strip to act
 * on: the sessions that started, and the one that carries on the session the window
 * shows (a `/clear` keeps its process; `claude` again in its folder after it ended). */
export interface LiveChange {
  added: string[];
  continued: string | null;
  /** The session on the board, ended in this list (FLW-5d). */
  ended: string | null;
  /** Why it is a continuation or not, for the debug log (note 20): yes/no only. */
  why?: {
    board: string | null;
    board_running: boolean;
    same_pid: boolean;
    same_folder: boolean;
    folder_known: boolean;
  };
}

export interface BoardState {
  slices: Partial<Record<SliceName, SliceValue>>;
  events: BoardEvent[];
  /** The newest event's seq seen. */
  tailSeq: number;
  /** Still receiving the history. */
  loading: boolean;
  /** Events older than the first page that the server left out (9.7b): a turn among
   * them comes back through history on demand. */
  olderEvents: number;
  /** Every Claude Code session running now (3.2): the strip's rows. */
  live: LiveSession[];
  /** The pinned tab (owner, 2026-12-09): the session the window comes back to after a
   * while on another. Kept when it ends; cleared by 📌, `F` or × on its tab. Saved as the
   * `follow.pin` setting (Strip.tsx). */
  pinned: string | null;
  /** The session on the board, when a `live` list stopped naming it while the board
   * showed it (FLW-4b): the strip's "This session ended" banner. */
  ended: string | null;
  /** A `live` list arrived on this connection: the next one's new ids started now. */
  liveKnown: boolean;
  /** The newest `live` frame's change, when it changed something (FLW-5). */
  liveChange: LiveChange | null;
  /** How the settings screen's "Send a test" went (owner's note 31). */
  webhookTest: { ok: boolean; message: string } | null;
  /** Tabs of sessions that ended, kept until closed with × (owner's note 24): as they
   * were last listed, `not_running`. Not reset on a reconnect. */
  endedTabs: LiveSession[];
  /** The ended sessions the user said "stay" to: their banner does not come back when
   * their tab is shown again (the owner's test, 2026-12-09). Kept until the app quits. */
  stayed: string[];
  /** The session shown before a replay opened: "back to live" returns there (owner,
   * 2026-12-09; it went to the hub's pick, even ended). */
  returnTo: string | null;
  /** This connection's settings have arrived: a restart's restore waits for them. */
  settingsLoaded: boolean;
  /** The new session the strip asks about (FLW-5c `ask`), until answered, it ends, or
   * the board shows it. One at a time. */
  asking: string | null;
  session: SessionInfo | null;
  meta: Record<string, unknown>;
  /** No session yet for the project (and recent folders that have one). */
  none: { project?: string | null; recent: string[] } | null;
  status: Status | null;
  skipped: Record<string, number>;
  /** Example shapes of what the adapter did not understand, by kind (phase 9.5a). */
  skippedShapes: Record<string, string[]>;
  recording: { on: boolean; stopped?: string } | null;
  selection: Selection | null;
  connection: Connection;
  /** When the last frame arrived (ms since 1970). */
  lastUpdate: number | null;
  /** When live data last arrived, by slice name and "events" (not history or replay). */
  changed: Record<string, number>;
  /** Bumped on a session switch: panes reset. */
  generation: number;
  notes: string;
  marks: number[];
  /** The bookmarks with the entry (log line) and what it was about (additions.md 5). */
  markList: Mark[];
  /** The session's bookmarks have arrived: `b` waits for them after a switch (review PAN-27). */
  marksLoaded: boolean;
  settings: Record<string, unknown>;
  layouts: string[];
  /** The archived sessions (reply to `sessions`). */
  sessions: unknown[];
  /** The newest reply to `search` (the search screen, phase 9.3a). */
  searchHits: unknown[];
  /** The newest export (reply to `export`), waiting to be saved. */
  exported: {
    session: string;
    format: string;
    name: string;
    content: string;
  } | null;
  /** An archived session being replayed instead of the live one. */
  replaying: {
    session: string;
    speed: number;
    paused?: boolean;
    done?: boolean;
  } | null;
  /** The project folder's files (reply to `project_files`). */
  project: { root: string; paths: string[]; truncated: boolean } | null;
  /** The newest file preview (reply to `file_read`). */
  file: { path: string; content: string | null; note: string } | null;
  /** Background tasks' output tails, by task id (reply to `task_output`). */
  taskOutput: Record<string, { lines: string[]; note: string }>;
  /** The newest `file_change` reply (a history row's diff). */
  fileChange: {
    session: string;
    call_id: string;
    path: string;
    files: unknown[];
    note: string;
  } | null;
  /** The newest `file_history` reply. */
  fileHistory: { path: string; rows: unknown[] } | null;
  /** The newest reply to `days` (the sessions screen's day view, phase 9.3c). */
  days: unknown[] | null;
  /** The newest reply to `approvals` (the approvals pane, phase 9.3b). */
  approvals: unknown[] | null;
  /** The installed user panes (reply to `panes`, step 8.1). */
  userPanes: UserPaneInfo[];
  /** Answers to user panes' `query`, by "<pane>:<req>". */
  queryReplies: Record<string, { result: unknown; error?: string }>;
  /** How many times each user pane was asked to reload (`ccboard pane dev`). */
  paneReloads: Record<string, number>;
  layout: { name: string; tree: unknown } | null;
  system: Record<string, unknown> | null;
  /** The newest system samples, oldest first (for sparklines). */
  systemHistory: Record<string, unknown>[];
  errors: { code: string; message: string }[];
}

export const initialState = (): BoardState => ({
  slices: {},
  events: [],
  tailSeq: 0,
  loading: false,
  olderEvents: 0,
  live: [],
  pinned: null,
  ended: null,
  liveKnown: false,
  liveChange: null,
  webhookTest: null,
  asking: null,
  returnTo: null,
  settingsLoaded: false,
  endedTabs: [],
  stayed: [],
  session: null,
  meta: {},
  none: null,
  status: null,
  skipped: {},
  skippedShapes: {},
  recording: null,
  selection: null,
  connection: "connecting",
  lastUpdate: null,
  changed: {},
  generation: 0,
  notes: "",
  marks: [],
  markList: [],
  marksLoaded: false,
  settings: {},
  layouts: [],
  fileHistory: null,
  approvals: null,
  days: null,
  userPanes: [],
  queryReplies: {},
  paneReloads: {},
  fileChange: null,
  taskOutput: {},
  project: null,
  file: null,
  sessions: [],
  searchHits: [],
  exported: null,
  replaying: null,
  layout: null,
  system: null,
  systemHistory: [],
  errors: [],
});

export const useBoard = create<BoardState>(() => initialState());

/** Reset the store (tests, and a new connection to another server). */
export function resetBoard(): void {
  useBoard.setState(initialState(), true);
}
