// The protocol's frames and events as the board sees them (PLAN Appendix A and B;
// docs/PROTOCOL.md). Unknown frame types and fields are ignored.

export type LiveState =
  "working" | "your_turn" | "needs_approval" | "needs_input" | "not_running";

/** One event: the common fields, `kind`, and the variant's own fields. */
export interface BoardEvent {
  kind: string;
  turn: number;
  seq: number;
  ts?: string | null;
  sidechain?: boolean;
  uuid?: string | null;
  [field: string]: unknown;
}

export interface SessionInfo {
  id: string;
  path: string;
  cwd?: string | null;
  project?: string | null;
  title?: string | null;
  started?: string | null;
}

export interface Status {
  state: LiveState;
  detail?: string | null;
  since?: number | null;
  doing: string;
}

export type DeltaOp =
  | { op: "upsert"; key: string; value: unknown }
  | { op: "remove"; key: string; dropped?: number }
  | { op: "set"; value: unknown };

export type ServerFrame =
  | {
      type: "welcome";
      v: number;
      server: { version: string; pid: number; started: string };
    }
  | {
      type: "session";
      sub: string;
      session: SessionInfo;
      meta: Record<string, unknown>;
      switched: boolean;
    }
  | { type: "none"; sub: string; project?: string | null; recent: string[] }
  | {
      type: "snapshot";
      sub: string;
      events: BoardEvent[];
      more: boolean;
      tail_seq: number;
      /** On the last chunk: older events left out of this first page (9.7b). */
      before?: number;
    }
  | {
      type: "events";
      sub: string;
      events: BoardEvent[];
      replay: boolean;
      history: boolean;
      /** A history answer's chunk with more chunks to come. */
      more?: boolean;
      /** The turn a history answer is for (review PRO-9). */
      turn?: number;
    }
  | {
      type: "state";
      sub: string;
      slice: string;
      snapshot?: unknown;
      delta?: DeltaOp;
      /** Several changes of one tick, in order (review PRO-14). */
      deltas?: DeltaOp[];
    }
  | ({ type: "status"; sub: string } & Status)
  | {
      type: "select";
      sub: string;
      turn: number;
      call?: string | null;
      file?: string | null;
      seq?: number | null;
      src?: string | null;
      origin: string;
    }
  | { type: "recorder"; sub: string; on: boolean; stopped?: string }
  | { type: "system"; sub: string; sample: Record<string, unknown> }
  | {
      type: "skipped";
      sub: string;
      counts: Record<string, number>;
      shapes?: Record<string, string[]>;
    }
  | { type: "notes"; sub: string; text: string }
  | {
      type: "marks";
      sub: string;
      turns: number[];
      marks?: { turn: number; line?: number | null; label?: string }[];
    }
  | { type: "layouts"; names: string[] }
  | { type: "layout"; name: string; tree: unknown }
  | { type: "settings"; values: Record<string, unknown> }
  | { type: "sessions"; rows: unknown[] }
  | { type: "search"; hits: unknown[] }
  | {
      type: "task_output";
      sub: string;
      task_id: string;
      lines: string[];
      note: string;
    }
  | {
      type: "replay_state";
      sub: string;
      speed: number;
      paused: boolean;
      done: boolean;
    }
  | { type: "file_history"; sub: string; path: string; rows: unknown[] }
  | { type: "approvals"; sub: string; rows: unknown[] }
  | { type: "days"; rows: unknown[] }
  | {
      type: "file_change";
      sub: string;
      session: string;
      call_id: string;
      path: string;
      files: unknown[];
      note: string;
    }
  | {
      type: "project_files";
      sub: string;
      root: string;
      paths: string[];
      truncated: boolean;
    }
  | {
      type: "file";
      sub: string;
      path: string;
      content: string | null;
      note: string;
    }
  | { type: "stats"; rows: unknown[] }
  | { type: "panes"; panes: UserPaneInfo[] }
  | { type: "pane_reload"; id: string }
  | {
      type: "query";
      pane: string;
      req: number;
      result: unknown;
      error?: string;
    }
  | {
      type: "export";
      session: string;
      format: string;
      name: string;
      content: string;
    }
  | { type: "error"; code: string; message: string; sub?: string }
  | { type: "pong" }
  | { type: "live"; sessions: LiveSession[] }
  | { type: "webhook_test"; ok: boolean; message: string };

/** A Claude Code session running now (3.2): the strip's rows. */
export interface LiveSession {
  id: string;
  cwd: string;
  state: LiveState;
  since?: number | null;
  started?: number | null;
  /** The Claude Code process: a `/clear` keeps it and changes the id. */
  pid?: number | null;
  /** Its log exists (a first prompt was typed); false for `claude --resume`'s picker, which
   * never has one (owner's note 34). Absent from an older server: taken as true. */
  has_log?: boolean;
}

/** A running session that has a conversation: one without a log is not asked about, gets
 * no tab and leaves no ENDED tab (owner's note 34). */
export const hasLog = (r: LiveSession) => r.has_log !== false;

export type ClientFrame = { type: string; [field: string]: unknown };

/** The slices of the derived state (PLAN 7.3), in the order the server sends them. */
export const SLICES = [
  "turns",
  "calls",
  "files",
  "diffs",
  "tests",
  "todos",
  "cost",
  "context",
  "questions",
  "background",
  "errors",
  "web",
  "git",
  "timing",
  "findings",
] as const;

export type SliceName = (typeof SLICES)[number];

/** An installed user pane (step 8.1): its manifest.json and what the user accepted. */
export interface UserPaneInfo {
  manifest: {
    id: string;
    title: string;
    kind: "passive" | "active";
    slices: string[];
    version: string;
    entry: string;
    permissions: { query: boolean; network: string[] };
    tileThreshold?: { w: number; h: number };
    [field: string]: unknown;
  };
  accepted: { query: boolean; network: string[] };
}
