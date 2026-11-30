// The day view (phase 9.3c): a year of squares above the sessions table, one per local
// day, 53 columns of 7 (Monday at the top, the current week last), coloured in five steps
// of the accent by the chosen series. Hover says the day; a click filters the table to
// that day (a ring marks it), a second click clears. Plain divs, no library.
import { useMemo, useState } from "react";

import { money } from "../lib/format";

export interface DayRow {
  day: string;
  sessions: number;
  turns: number;
  cost_usd: number;
  working_s: number;
  waiting_s: number;
  tests_passed: number;
  tests_failed: number;
}

export const SERIES: Record<string, (r: DayRow) => number | null> = {
  "working time": (r) => r.working_s,
  cost: (r) => r.cost_usd,
  turns: (r) => r.turns,
  "test pass rate": (r) =>
    r.tests_passed + r.tests_failed > 0
      ? r.tests_passed / (r.tests_passed + r.tests_failed)
      : null,
};

const WEEKS = 53;

/** `YYYY-MM-DD` of a local date. */
export function dayOf(d: Date): string {
  const p = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${p(d.getMonth() + 1)}-${p(d.getDate())}`;
}

/** The 53 × 7 days ending with the week of `today` (local), Monday first. */
export function grid(today: Date): string[][] {
  const monday = new Date(
    today.getFullYear(),
    today.getMonth(),
    today.getDate(),
  );
  monday.setDate(monday.getDate() - ((monday.getDay() + 6) % 7));
  const weeks: string[][] = [];
  for (let w = WEEKS - 1; w >= 0; w--) {
    const week: string[] = [];
    for (let d = 0; d < 7; d++) {
      const at = new Date(monday);
      at.setDate(monday.getDate() - w * 7 + d);
      week.push(dayOf(at));
    }
    weeks.push(week);
  }
  return weeks;
}

const hm = (secs: number) => {
  const m = Math.round(secs / 60);
  return m >= 60
    ? `${Math.floor(m / 60)}h${String(m % 60).padStart(2, "0")}m`
    : `${m}m`;
};

/** "Tue 12 Nov · 3 sessions · 2h10m working · $4.21". */
export function dayTitle(day: string, r: DayRow | undefined): string {
  const [y, m, d] = day.split("-").map(Number);
  const date = new Date(Date.UTC(y, m - 1, d)).toLocaleDateString("en-GB", {
    weekday: "short",
    day: "numeric",
    month: "short",
    timeZone: "UTC",
  });
  const head = date.replace(",", "");
  if (!r || r.sessions === 0) return `${head} · nothing`;
  const sessions = `${r.sessions} session${r.sessions === 1 ? "" : "s"}`;
  return `${head} · ${sessions} · ${hm(r.working_s)} working · ${money(r.cost_usd)}`;
}

export function DayView({
  rows,
  picked,
  onPick,
  today = new Date(),
}: {
  rows: DayRow[];
  picked: string | null;
  onPick(day: string | null): void;
  today?: Date;
}) {
  const [series, setSeries] = useState("working time");
  const byDay = useMemo(() => new Map(rows.map((r) => [r.day, r])), [rows]);
  const end = dayOf(today);
  // eslint-disable-next-line react-hooks/exhaustive-deps -- the day, not the instant
  const weeks = useMemo(() => grid(today), [end]);
  const value = SERIES[series];
  const max = Math.max(0, ...rows.map((r) => value(r) ?? 0));
  const level = (r: DayRow | undefined) => {
    const v = r ? value(r) : null;
    if (v == null || v <= 0 || max <= 0) return 0;
    return Math.max(1, Math.ceil((v / max) * 5));
  };
  return (
    <div className="day-view">
      <div className="day-grid" role="grid" aria-label="days">
        {weeks.map((week, w) => (
          <div key={w} className="day-week">
            {week.map((day) => {
              const r = byDay.get(day);
              const l = day > end ? 0 : level(r);
              return (
                <div
                  key={day}
                  role="gridcell"
                  className={`day${picked === day ? " picked" : ""}${day > end ? " future" : ""}`}
                  data-day={day}
                  data-level={l}
                  title={dayTitle(day, r)}
                  style={
                    l
                      ? {
                          background: `color-mix(in srgb, var(--accent) ${l * 20}%, var(--panel-2))`,
                        }
                      : undefined
                  }
                  onClick={() =>
                    day <= end && onPick(picked === day ? null : day)
                  }
                />
              );
            })}
          </div>
        ))}
      </div>
      <label className="dim">
        colour by{" "}
        <select
          aria-label="day series"
          value={series}
          onChange={(e) => setSeries(e.target.value)}
        >
          {Object.keys(SERIES).map((s) => (
            <option key={s}>{s}</option>
          ))}
        </select>
      </label>
      {picked ? (
        <span className="dim">
          {" "}
          · {picked} ·{" "}
          <button type="button" onClick={() => onPick(null)}>
            every day
          </button>
        </span>
      ) : null}
    </div>
  );
}
