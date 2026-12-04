// Find in a pane (PLAN 9.9): every occurrence of the pane's filter text is marked in the
// rows on screen, and a collapsed entry whose preview holds none shows its first matching
// line (9.9a); the filter box counts them and steps through them (9.9b). Case-insensitive,
// plain text (no regex), like the filter itself.
import {
  createContext,
  useContext,
  useEffect,
  useMemo,
  useRef,
  useState,
  type ReactNode,
  type RefObject,
} from "react";

import type { PaneProps } from "../panes/types";
import { usePaneKey } from "./paneKeys";

/** The filter text of the pane being drawn ("" when none); the leaf provides it. */
export const Needle = createContext("");

/** The pane's filter text, for code that marks or counts. */
export const useNeedle = (): string => useContext(Needle);

/** Lowercase with the same length as `text`, so offsets found in it fit `text` (a few
 * characters, "İ" for one, grow when lowercased; those stay as they are). A final sigma
 * is a sigma: lowercasing turns a word's last "Σ" into "ς", which "σ" would not find
 * (review BRD-19). */
function lower(text: string): string {
  const l = text.toLowerCase();
  const same =
    l.length === text.length
      ? l
      : Array.from(text, (c) => {
          const x = c.toLowerCase();
          return x.length === c.length ? x : c;
        }).join("");
  return same.replace(/ς/g, "σ");
}

/** The start offsets of the matches of `needle` in `text`, each after the end of the one
 * before (as `<Marked>` draws them, so a count is the number of marks: "aaaa" holds "aa"
 * twice, review BRD-5); none for an empty needle. */
export function occurrences(text: string, needle: string): number[] {
  if (!needle) return [];
  const hay = lower(text);
  const n = lower(needle);
  const out: number[] = [];
  for (let i = hay.indexOf(n); i !== -1; i = hay.indexOf(n, i + n.length))
    out.push(i);
  return out;
}

/** True when `text` holds `needle` (case-insensitive). */
export const holds = (text: string, needle: string): boolean =>
  !!needle && lower(text).includes(lower(needle));

/** A text marks at most this many matches: one letter typed into the box on an expanded
 * 10,000-line output would otherwise build tens of thousands of elements per keystroke. */
export const MARK_CAP = 1000;

/** `text` with every match in `<mark className="match">`, the `current`-th one (0-based)
 * also "current". The needle comes from the pane's filter unless given. */
export function Marked({
  text,
  needle,
  current,
}: {
  text: string;
  needle?: string;
  current?: number;
}) {
  const fromPane = useNeedle();
  const n = needle ?? fromPane;
  const at = occurrences(text, n);
  if (at.length === 0) return <>{text}</>;
  const parts: ReactNode[] = [];
  let end = 0;
  let marks = 0;
  at.forEach((start, k) => {
    if (start < end || marks >= MARK_CAP) return;
    parts.push(text.slice(end, start));
    end = start + n.length;
    marks += 1;
    parts.push(
      <mark key={k} className={k === current ? "match current" : "match"}>
        {text.slice(start, end)}
      </mark>,
    );
  });
  parts.push(text.slice(end));
  return <>{parts}</>;
}

/** "· 3 matches": the end of a collapsed entry's header when its preview shows none. */
export function MatchCount({ n }: { n: number }) {
  return n > 0 ? (
    <span className="dim match-count">
      {" "}
      · {n} match{n === 1 ? "" : "es"}
    </span>
  ) : null;
}

/** A collapsed entry's preview lines: as they are when one holds a match (or there is no
 * needle); else the last one (or a new one when there are none) becomes "… " and the
 * first hidden line with a match. `swapped` says whether that happened. */
export function previewWith(
  shown: string[],
  hidden: string[],
  needle: string,
): { lines: string[]; swapped: boolean } {
  if (!needle || shown.some((l) => holds(l, needle)))
    return { lines: shown, swapped: false };
  const hit = hidden.find((l) => holds(l, needle));
  if (hit == null) return { lines: shown, swapped: false };
  return {
    lines: [
      ...shown.slice(0, Math.max(0, shown.length - 1)),
      `… ${hit.trim()}`,
    ],
    swapped: true,
  };
}

/** A node of the Markdown tree (hast), as far as marking needs it. */
interface HNode {
  type: string;
  value?: string;
  tagName?: string;
  properties?: Record<string, unknown>;
  children?: HNode[];
}

/** Every text node of the tree with its matches in `<mark class="match">`. */
export function markTree(node: HNode, needle: string): void {
  if (!node.children || !needle) return;
  const out: HNode[] = [];
  for (const c of node.children) {
    if (c.type !== "text" || !c.value) {
      markTree(c, needle);
      out.push(c);
      continue;
    }
    const text = c.value;
    const at = occurrences(text, needle);
    let end = 0;
    let marks = 0;
    for (const start of at) {
      if (start < end || marks >= MARK_CAP) continue;
      if (start > end)
        out.push({ type: "text", value: text.slice(end, start) });
      end = start + needle.length;
      marks += 1;
      out.push({
        type: "element",
        tagName: "mark",
        properties: { className: ["match"] },
        children: [{ type: "text", value: text.slice(start, end) }],
      });
    }
    if (end < text.length) out.push({ type: "text", value: text.slice(end) });
  }
  node.children = out;
}

/** A rehype plugin (react-markdown's `rehypePlugins`) that marks `needle`. */
export const rehypeMark = (needle: string) => () => (tree: HNode) =>
  markTree(tree, needle);

/** What the filter box shows: the match stepped to (0-based; -1 before the first step) of
 * how many; `steps: false` for a pane that counts but does not step (no ↑ ↓). */
export interface Found {
  index: number;
  total: number;
  steps?: boolean;
}

/** The counter in the filter box: "3 of 12", "12 matches" before a step, "no matches". */
export function foundText(f: Found): string {
  if (f.total === 0) return "no matches";
  if (f.index < 0) return `${f.total} match${f.total === 1 ? "" : "es"}`;
  return `${f.index + 1} of ${f.total}`;
}

/** A count-only pane (tasks, to-dos, files, recap, web): the filter box says how many
 * matches the entries it shows hold. */
export function useFindCount(
  texts: string[],
  props: Pick<PaneProps, "filter" | "setFound">,
): void {
  const needle = props.filter;
  const total = useMemo(
    () =>
      needle ? texts.reduce((n, t) => n + occurrences(t, needle).length, 0) : 0,
    [texts, needle],
  );
  const { setFound } = props;
  useEffect(() => {
    setFound(needle ? { index: -1, total, steps: false } : null);
  }, [needle, total, setFound]);
  useEffect(() => () => setFound(null), [setFound]);
}

export interface FindOptions<T> {
  /** The entries the pane shows, filtered, in order. */
  shown: T[];
  keyOf(item: T): string;
  /** The text the entry draws with `<Marked>` once open, all of it and nothing else, so
   * the counter agrees with the marks (review PAN-5, PAN-6). Kept stable (a module
   * function or a `useCallback`): the counts are taken again when it changes. */
  textOf(item: T): string;
  /** A CSS selector for an entry's element inside the pane ('[data-call="…"]'). */
  rowOf(key: string): string;
  /** Open a collapsed entry, so a match inside its hidden part shows. */
  expand?(item: T): void;
  props: Pick<PaneProps, "filter" | "setFound" | "selection">;
}

export interface FindState<T> {
  /** On the pane's element: where the rows are looked for. */
  root: RefObject<HTMLDivElement>;
  /** The entry stepped to, for the list's reveal (null until a step, and after a
   * selection, a click or an arrow step took over). */
  reveal: number | null;
  /** That entry: the pane's current one (g, Enter, y act on it) while `reveal` holds. */
  item: T | null;
}

/** Step through the filter's matches (9.9b): find_next / find_prev (the box's Enter and
 * Shift+Enter, its ↑ ↓, Ctrl+g / Ctrl+Shift+g in the pane). The place is kept as the
 * entry's key and the match's number inside it, so a live list that grows keeps it; an
 * entry that is gone moves to the first match. The match stepped to is the n-th mark of
 * the entry's element once drawn: a collapsed entry that draws fewer is opened first. */
export function useFind<T>(o: FindOptions<T>): FindState<T> {
  const needle = o.props.filter;
  const fns = useRef(o);
  fns.current = o;
  const { shown, textOf } = o;
  const counts = useMemo(
    () =>
      needle ? shown.map((it) => occurrences(textOf(it), needle).length) : [],
    [shown, needle, textOf],
  );
  const starts = useMemo(() => {
    const out: number[] = [];
    let n = 0;
    for (const c of counts) {
      out.push(n);
      n += c;
    }
    return out;
  }, [counts]);
  const total = counts.reduce((a, b) => a + b, 0);
  const [at, setAt] = useState<{
    needle: string;
    key: string;
    n: number;
    tick: number;
  } | null>(null);
  const [active, setActive] = useState(false);
  // where the place is now: its entry in `shown` and its number among all the matches
  let itemIndex = -1;
  let index = -1;
  if (at && at.needle === needle && total > 0) {
    itemIndex = o.shown.findIndex((it) => fns.current.keyOf(it) === at.key);
    if (itemIndex < 0 || counts[itemIndex] === 0) {
      itemIndex = counts.findIndex((c) => c > 0);
      index = 0;
    } else index = starts[itemIndex] + Math.min(at.n, counts[itemIndex] - 1);
  }
  const step = (by: 1 | -1) => {
    if (!needle || total === 0) return;
    const g =
      index < 0 ? (by > 0 ? 0 : total - 1) : (index + by + total) % total;
    const i = counts.findIndex((c, k) => c > 0 && g < starts[k] + c);
    if (i < 0) return;
    setAt({
      needle,
      key: fns.current.keyOf(o.shown[i]),
      n: g - starts[i],
      tick: (at?.tick ?? 0) + 1,
    });
    setActive(true);
  };
  usePaneKey("find_next", () => step(1));
  usePaneKey("find_prev", () => step(-1));
  // a selection (a click here, an arrow step, a jump from elsewhere) takes the list back
  const sel = o.props.selection;
  const lastSel = useRef(sel);
  useEffect(() => {
    if (lastSel.current === sel) return;
    lastSel.current = sel;
    setActive(false);
  }, [sel]);
  const { setFound } = o.props;
  useEffect(() => {
    setFound(needle ? { index, total } : null);
  }, [needle, index, total, setFound]);
  useEffect(() => () => setFound(null), [setFound]);
  // the match stepped to: the n-th mark of its entry's element, once that is drawn
  const root = useRef<HTMLDivElement>(null);
  const placed = useRef(0);
  const opened = useRef(new Set<string>());
  const key = itemIndex >= 0 ? fns.current.keyOf(o.shown[itemIndex]) : null;
  const n = itemIndex >= 0 ? index - starts[itemIndex] : -1;
  const tick = at?.tick ?? 0;
  useEffect(() => {
    const el = root.current;
    if (!el) return;
    el.querySelectorAll("mark.match.current").forEach((m) =>
      m.classList.remove("current"),
    );
    if (key == null || n < 0) return;
    const moving = active && placed.current !== tick;
    let frames = 0;
    let raf = 0;
    const place = () => {
      const row = el.querySelector(fns.current.rowOf(key));
      if (!row) {
        // a virtual list draws the row after it scrolled to it
        if (moving && frames++ < 30) raf = requestAnimationFrame(place);
        return;
      }
      const marks = row.querySelectorAll("mark.match");
      const expand = fns.current.expand;
      const item = itemIndex >= 0 ? fns.current.shown[itemIndex] : undefined;
      if (
        moving &&
        marks.length <= n &&
        expand &&
        item &&
        !opened.current.has(key)
      ) {
        opened.current.add(key);
        expand(item); // drawn again open, and this runs again; if it already was, retry
        raf = requestAnimationFrame(place);
        return;
      }
      const m = marks[Math.min(n, marks.length - 1)];
      if (!m) return;
      m.classList.add("current");
      if (moving) {
        placed.current = tick;
        m.scrollIntoView?.({ block: "nearest" });
      }
    };
    place();
    return () => cancelAnimationFrame(raf);
  });
  useEffect(() => {
    opened.current = new Set(); // a new search opens entries again as needed
  }, [needle]);
  // a row that draws itself again without the pane (VirtualList's rows on a scroll, a
  // row's own state) loses the class: put it back on the same mark (review BRD-9). Only
  // added and removed nodes are watched, so setting the class does not call it again.
  const want = useRef({ key, n });
  want.current = { key, n };
  const watching = useRef<{ el: Element; mo: MutationObserver } | null>(null);
  useEffect(() => {
    const el = root.current;
    if (watching.current?.el === el) return;
    watching.current?.mo.disconnect();
    watching.current = null;
    if (!el || typeof MutationObserver === "undefined") return;
    const mo = new MutationObserver(() => {
      const { key: k, n: at } = want.current;
      if (k == null || at < 0) return;
      const marks = el
        .querySelector(fns.current.rowOf(k))
        ?.querySelectorAll("mark.match");
      const m = marks?.[Math.min(at, marks.length - 1)];
      if (!m || m.classList.contains("current")) return;
      el.querySelectorAll("mark.match.current").forEach((x) =>
        x.classList.remove("current"),
      );
      m.classList.add("current");
    });
    mo.observe(el, { childList: true, subtree: true });
    watching.current = { el, mo };
  });
  useEffect(() => () => watching.current?.mo.disconnect(), []);
  return {
    root,
    reveal: active && itemIndex >= 0 ? itemIndex : null,
    item: active && itemIndex >= 0 ? o.shown[itemIndex] : null,
  };
}
