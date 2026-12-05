// Tests (Appendix D; the reference's tests view). At any size (additions 9.1): the head
// (last run, runs, green ones, the trend, the newest unverified claim), then one block
// per run under a bar per turn: framework, counts, duration, command, failing tests
// (five, Enter for all and the output's tail).
import { useCallback, useEffect, useMemo, useState } from "react";

import { Marked, useFindCount } from "../../lib/find";
import { duration } from "../../lib/format";
import { useNewDivider } from "../../lib/follow";
import { usePaneKey } from "../../lib/paneKeys";
import { currentOf, useJump } from "../../lib/jump";
import { useEntries } from "../../lib/slice";
import { VirtualList } from "../../lib/VirtualList";
import { definePane } from "../definePane";
import type { PaneManifest, PaneProps } from "../types";
import { fullOutput, useOldOutputs } from "../commands/data";

export interface Run {
  call_id: string;
  turn: number;
  seq: number;
  command: string;
  framework: string;
  passed: number;
  failed: number;
  skipped: number;
  errors: number;
  duration?: number | null;
  failing: string[];
  parsed: boolean;
  ok: boolean;
  is_error: boolean;
  duration_ms?: number | null;
}
interface Claim {
  turn: number;
  finding_kind: string;
  text: string;
}

/** Runs shown in the trend. */
export const TREND = 30;
const FAILING_SHOWN = 5;

const manifest: PaneManifest = {
  id: "tests",
  title: "Tests",
  kind: "passive",
  slices: ["tests", "findings", "turns", "events"],
  tile: false,
};

const useRuns = () => useEntries<Run>("tests");
/** A run with counts: one the parser understood. */
const finished = (r: Run) => r.parsed;
const bad = (r: Run) => (r.parsed && !r.ok) || r.is_error;

function Trend({ runs }: { runs: Run[] }) {
  return (
    <span className="trend" aria-label="recent runs">
      {runs.slice(-TREND).map((r) => (
        <span key={r.call_id} className={r.ok ? "diff-plus" : "status-error"}>
          █
        </span>
      ))}
    </span>
  );
}

function Counters() {
  const last = useRuns().filter(finished).pop();
  if (!last) return null;
  return (
    <span>
      <span className="diff-plus">{last.passed} ✓</span>
      {last.failed + last.errors ? (
        <span className="status-error"> {last.failed + last.errors} ✗</span>
      ) : null}
    </span>
  );
}

function Head({ runs, claim }: { runs: Run[]; claim: Claim | null }) {
  const done = runs.filter(finished);
  const last = done[done.length - 1];
  return (
    <div className="tests-head">
      {last ? (
        <>
          <div>
            <span className="diff-plus">last: {last.passed} passed</span>
            {last.failed + last.errors ? (
              <span className="status-error">
                , {last.failed + last.errors} failed
              </span>
            ) : null}
            <span className="dim">
              {" "}
              · {done.length} runs, {done.filter((r) => r.ok).length} green
            </span>
          </div>
          <Trend runs={done} />
        </>
      ) : (
        <div className="dim">no finished test runs yet</div>
      )}
      {claim ? (
        <div className="status-input">
          last claim: unverified · {claim.text} (heuristic)
        </div>
      ) : null}
    </div>
  );
}

/** The command's line a run draws: its first line, 150 characters at most. */
const commandLine = (r: Run): string =>
  r.command.trim().split("\n")[0].slice(0, 150);

/** The last lines of a run's output, which an open run draws: from the board's events,
 * else as read from the log for an old run (review PAN-9). */
const tailOf = (r: Run, fetched?: string): string =>
  (fullOutput(r.call_id) ?? fetched ?? "")
    .replace(/\n+$/, "")
    .split("\n")
    .slice(-30)
    .join("\n");

function Block({
  r,
  open,
  fetched,
  onFetch,
  selected,
  onSelect,
  onToggle,
}: {
  r: Run;
  open: boolean;
  /** The output read from the log for a run older than the board's events. */
  fetched?: string;
  onFetch(call: { id: string; turn: number }): void;
  selected: boolean;
  onSelect(): void;
  onToggle(): void;
}) {
  // an open run older than the board's events: its output comes from the log (PAN-9)
  useEffect(() => {
    if (open) onFetch({ id: r.call_id, turn: r.turn });
  }, [open, r.call_id, r.turn, onFetch]);
  const running = !r.parsed && !r.is_error && r.duration_ms == null;
  const cls = bad(r) ? " bad" : r.parsed ? " ok" : "";
  const names = open ? r.failing : r.failing.slice(0, FAILING_SHOWN);
  const tail = open ? tailOf(r, fetched) : "";
  return (
    <div
      className={`run-block${cls}${selected ? " selected" : ""}`}
      data-call={r.call_id}
      onClick={onSelect}
      onDoubleClick={onToggle}
    >
      <div>
        <strong>
          <Marked text={r.framework} />
        </strong>{" "}
        {running ? (
          <span className="c-running">◐ running</span>
        ) : r.parsed ? (
          <>
            <span className="diff-plus">{r.passed} passed</span>
            {r.failed ? (
              <span className="status-error"> {r.failed} failed</span>
            ) : null}
            {r.errors ? (
              <span className="status-error"> {r.errors} errors</span>
            ) : null}
            {r.skipped ? (
              <span className="dim"> {r.skipped} skipped</span>
            ) : null}
            {r.duration ? (
              <span className="dim"> {duration(r.duration * 1000)}</span>
            ) : null}
          </>
        ) : r.is_error ? (
          <span className="status-error">✗ error</span>
        ) : (
          <span className="dim">finished (no summary found)</span>
        )}
      </div>
      <div className="dim">
        $ <Marked text={commandLine(r)} />
      </div>
      {names.map((n, i) => (
        <div key={`${i}:${n}`} className="status-error">
          ✗ <Marked text={n} />
        </div>
      ))}
      {!open && r.failing.length > FAILING_SHOWN ? (
        <div className="dim">
          … {r.failing.length - FAILING_SHOWN} more · Enter
        </div>
      ) : null}
      {tail ? (
        <pre className="call-output">
          <Marked text={tail} />
        </pre>
      ) : null}
    </div>
  );
}

function useClaim(): Claim | null {
  const findings = useEntries<Claim>("findings");
  const turns = useEntries<{ turn: number }>("turns");
  const current = turns.reduce((m, t) => Math.max(m, t.turn), 0);
  const claim = [...findings].reverse().find((f) => f.finding_kind === "Claim");
  return claim && claim.turn === current ? claim : null;
}

function Full(props: PaneProps) {
  const runs = useRuns();
  const claim = useClaim();
  const [open, setOpen] = useState<Map<number, boolean>>(new Map());
  const [cursor, setCursor] = useState<string | null>(null);
  const { fetched, fetch: fetchOutput } = useOldOutputs(props.requestHistory);
  const filter = props.filter.toLowerCase();
  const shown = useMemo(
    () =>
      filter
        ? runs.filter((r) =>
            [r.framework, r.command, ...r.failing]
              .join("\n")
              .toLowerCase()
              .includes(filter),
          )
        : runs,
    [runs, filter],
  );
  // 9.9: the filter's matches marked, and counted in what each run shows (review PAN-15)
  const findTexts = useMemo(
    () =>
      shown.map((r) => {
        const o = !!open.get(r.seq);
        return [
          r.framework,
          commandLine(r),
          ...(o ? r.failing : r.failing.slice(0, FAILING_SHOWN)),
          o ? tailOf(r, fetched.get(r.call_id)) : "",
        ].join("\n");
      }),
    [shown, open, fetched],
  );
  useFindCount(findTexts, props);
  // the divider stays until it has scrolled off the top (additions 4; BRD-11)
  const [top, setTop] = useState(0);
  const divider = useNewDivider(shown.length, props.following, top);
  const { reveal, flash, mine } = useJump(shown, props.selection);
  const current = currentOf(
    shown,
    reveal,
    shown.find((r) => r.call_id === cursor),
  );
  const toggle = useCallback(
    (r: Run) => {
      setOpen((m) => new Map(m).set(r.seq, !m.get(r.seq)));
      props.pause();
    },
    [props],
  );
  usePaneKey("sync", () => {
    if (!current) return;
    const sel = { turn: current.turn, seq: current.seq, call: current.call_id };
    mine(sel);
    props.select(sel);
  });
  usePaneKey("expand", () => current && toggle(current));
  usePaneKey("copy", () => current && props.copy(current.command));
  usePaneKey(
    "copy_more",
    () =>
      current &&
      props.copy(
        fullOutput(current.call_id) ?? fetched.get(current.call_id) ?? "",
      ),
  );
  return (
    <div className="tests-full">
      <Head runs={runs} claim={claim} />
      <VirtualList
        items={shown}
        keyOf={(r) => r.call_id}
        following={props.following}
        dividerAt={divider}
        onTop={setTop}
        reveal={reveal}
        flash={flash}
        onScrollUp={props.pause}
        onBottom={props.follow}
        estimate={60}
        render={(r, i) => (
          <>
            {i === 0 || shown[i - 1].turn !== r.turn ? (
              <div className="turn-bar">
                <strong>turn {r.turn}</strong>
              </div>
            ) : null}
            <Block
              r={r}
              open={!!open.get(r.seq)}
              fetched={fetched.get(r.call_id)}
              onFetch={fetchOutput}
              selected={props.selection?.turn === r.turn}
              onToggle={() => toggle(r)}
              onSelect={() => {
                setCursor(r.call_id);
                const sel = { turn: r.turn, call: r.call_id, seq: r.seq };
                mine(sel);
                props.select(sel);
                props.pause();
              }}
            />
          </>
        )}
      />
    </div>
  );
}

export default definePane({ manifest, Full, Counters });
