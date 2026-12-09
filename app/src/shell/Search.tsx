// The search screen (phase 9.3a): every recorded session, searched by the server's
// index. A hit opens that session as a replay and selects its turn, so every pane lands
// there (additions.md 1.3); the replay bar's "back to live" returns. With no words and a
// kind it lists the newest entries of that kind: "prompts" is the prompt library.
import { useEffect, useMemo, useState } from "react";

import { localDay, parseTs } from "../lib/format";
import { notify } from "../lib/notice";
import { useBoard } from "../store/store";
import type { ClientFrame } from "../store/types";
import { useUi } from "../store/ui";
import { useBoardApi } from "./context";

export interface Hit {
  started: string | null;
  session_id: string;
  project: string | null;
  turn: number;
  kind: string;
  line: string;
}

export const KINDS = [
  "all",
  "prompts",
  "commands",
  "files",
  "answers",
  "notes",
];
const PAGE = 50;

/** The query as the server reads it (crates/core store/search.rs): a regular expression
 * when it has regex characters, stacks no quantifier ("C++") and builds, matched with
 * case; otherwise `null`, the words as typed. */
function asRegex(query: string): RegExp | null {
  const q = query.trim();
  if (!/[.^$*+?{}[\]\\|()]/.test(q) || /[*+?]\s*[*+]/.test(q)) return null;
  try {
    return new RegExp(q, "g");
  } catch {
    return null;
  }
}

/** The line with what the query matched marked: the regular expression's matches, or
 * the query's words (a note of the 2026-12-05 review: a regex marked nothing). */
function marked(line: string, query: string) {
  const rx = asRegex(query);
  if (rx) {
    const parts: (string | JSX.Element)[] = [];
    let last = 0;
    for (const m of line.matchAll(rx)) {
      if (m[0] === "" || m.index == null) continue;
      parts.push(line.slice(last, m.index));
      parts.push(<mark key={m.index}>{m[0]}</mark>);
      last = m.index + m[0].length;
    }
    parts.push(line.slice(last));
    return parts;
  }
  const words = query
    .trim()
    .split(/\s+/)
    .filter((w) => w.length > 1)
    .map((w) => w.replace(/[.*+?^${}()|[\]\\]/g, "\\$&"));
  if (words.length === 0) return line;
  const parts = line.split(new RegExp(`(${words.join("|")})`, "gi"));
  return parts.map((p, i) => (i % 2 ? <mark key={i}>{p}</mark> : p));
}

/** The local day a session started (review BRD-8: the UTC day is off by one in the
 * evening). */
const dayOf = (started: string | null): string => {
  const t = parseTs(started);
  return t == null ? "" : localDay(t);
};

const folder = (p: string | null) =>
  (p ?? "").split(/[\\/]/).filter(Boolean).pop() ?? "";

/** Open a hit: replay its session from the start, then select its turn (Shell does it
 * once the replay's own session frame has arrived, which clears the selection: when the
 * board already shows that session, waiting for the session alone selected too early). */
export function openHit(hit: Hit, send: (f: ClientFrame) => void): void {
  send({ type: "replay", sub: "main", session: hit.session_id, speed: 0 });
  // back to live returns to the session shown now (owner, 2026-12-09); its session
  // ending does not end this replay (review BRD-28)
  useBoard.setState((s) => ({
    replaying: { session: hit.session_id, speed: 0 },
    returnTo: s.replaying ? s.returnTo : (s.session?.id ?? null),
  }));
  useUi.setState({
    screen: null,
    jumpTo: {
      session: hit.session_id,
      turn: hit.turn,
      after: useBoard.getState().generation,
    },
  });
}

export function Search() {
  const api = useBoardApi();
  const hits = useBoard((s) => s.searchHits as Hit[]);
  const [query, setQuery] = useState("");
  const [kind, setKind] = useState("all");
  const [limit, setLimit] = useState(PAGE);
  const [at, setAt] = useState(0);
  useEffect(() => {
    const words = query.trim();
    if (!words && kind === "all") {
      useBoard.setState({ searchHits: [] });
      return;
    }
    const frame: ClientFrame = { type: "search", limit };
    if (words) frame.query = words;
    if (kind !== "all") frame.kind = kind;
    api.send(frame);
  }, [api, query, kind, limit]);
  useEffect(() => setAt(0), [query, kind]);
  const shown = useMemo(() => hits.slice(0, limit), [hits, limit]);
  const copy = (h: Hit) => {
    api.copy(h.line);
    notify("copied the line");
  };
  const onKey = (e: React.KeyboardEvent) => {
    if (e.key === "Escape") return; // the board closes the screen
    e.stopPropagation();
    if (e.key === "ArrowDown" || e.key === "ArrowUp") {
      e.preventDefault();
      const step = e.key === "ArrowDown" ? 1 : -1;
      setAt((i) => Math.min(Math.max(0, i + step), shown.length - 1));
    } else if (e.key === "Enter" && shown[at]) {
      e.preventDefault();
      openHit(shown[at], api.send);
    } else if (e.key === "y" && e.target instanceof HTMLTableRowElement) {
      e.preventDefault();
      if (shown[at]) copy(shown[at]);
    }
  };
  return (
    <div className="screen-body search" onKeyDown={onKey}>
      <div className="search-bar">
        <input
          autoFocus
          aria-label="search words"
          placeholder="words or a regular expression"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />{" "}
        <select
          aria-label="search kind"
          value={kind}
          onChange={(e) => setKind(e.target.value)}
        >
          {KINDS.map((k) => (
            <option key={k}>{k}</option>
          ))}
        </select>
      </div>
      {!query.trim() && kind === "all" ? (
        <p className="dim">
          Type words to search every recorded session, or pick a kind to list
          its newest entries (prompts: your prompt library).
        </p>
      ) : shown.length === 0 ? (
        <p className="dim">Nothing found.</p>
      ) : (
        <table className="search-hits">
          <thead>
            <tr>
              <th>Date</th>
              <th>Project</th>
              <th>Session</th>
              <th>Turn</th>
              <th>Kind</th>
              <th>Line</th>
            </tr>
          </thead>
          <tbody>
            {shown.map((h, i) => (
              <tr
                key={`${h.session_id}-${h.kind}-${h.turn}-${i}`}
                className={i === at ? "selected" : undefined}
                tabIndex={0}
                aria-selected={i === at}
                onFocus={() => setAt(i)}
                onClick={() => openHit(h, api.send)}
              >
                <td>{dayOf(h.started)}</td>
                <td>{folder(h.project)}</td>
                <td>
                  <code>{h.session_id.slice(0, 8)}</code>
                </td>
                <td>{h.turn}</td>
                <td>{h.kind}</td>
                <td>{marked(h.line, query)}</td>
              </tr>
            ))}
          </tbody>
        </table>
      )}
      {hits.length >= limit ? (
        <button type="button" onClick={() => setLimit((n) => n + PAGE)}>
          more
        </button>
      ) : null}
    </div>
  );
}
