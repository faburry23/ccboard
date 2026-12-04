// Small text helpers: durations, sizes, money.

export function duration(ms: number | null | undefined): string {
  if (ms == null) return "";
  if (ms < 1000) return `${Math.round(ms)}ms`;
  const s = ms / 1000;
  if (s < 60) return `${s.toFixed(1)}s`;
  if (s < 3600)
    return `${Math.floor(s / 60)}m${String(Math.floor(s % 60)).padStart(2, "0")}s`;
  return `${Math.floor(s / 3600)}h${String(Math.floor((s % 3600) / 60)).padStart(2, "0")}m`;
}

export function size(n: number | null | undefined): string {
  if (!n) return "";
  if (n < 1024) return `${n}B`;
  if (n < 1024 * 1024) return `${(n / 1024).toFixed(1)}KB`;
  if (n < 1024 ** 3) return `${(n / 1024 / 1024).toFixed(1)}MB`;
  return `${(n / 1024 ** 3).toFixed(1)}GB`;
}

export function money(usd: number | null | undefined): string {
  return usd == null ? "" : `$${usd.toFixed(2)}`;
}

/** The local calendar day of a time, "YYYY-MM-DD": the day the user saw it happen (the
 * sessions screen's days are local too; the UTC day is off by one in the evening). */
export function localDay(ms: number): string {
  const d = new Date(ms);
  const two = (n: number) => String(n).padStart(2, "0");
  return `${d.getFullYear()}-${two(d.getMonth() + 1)}-${two(d.getDate())}`;
}

/** The local day and time of a time to the minute, "YYYY-MM-DD HH:MM" (the sessions
 * screen's dates: its day filter is local, review BRD-8). */
export function localTime(ms: number): string {
  const d = new Date(ms);
  const two = (n: number) => String(n).padStart(2, "0");
  return `${localDay(ms)} ${two(d.getHours())}:${two(d.getMinutes())}`;
}

/** Milliseconds since 1970 of an ISO time, or null. */
export function parseTs(ts: string | null | undefined): number | null {
  if (!ts) return null;
  const t = Date.parse(ts);
  return Number.isNaN(t) ? null : t;
}
