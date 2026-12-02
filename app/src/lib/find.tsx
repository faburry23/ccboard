// Find in a pane (PLAN 9.9a): every occurrence of the pane's filter text is marked in the
// rows on screen, and a collapsed entry whose preview holds none shows its first matching
// line. Case-insensitive, plain text (no regex), like the filter itself.
import { createContext, useContext, type ReactNode } from "react";

/** The filter text of the pane being drawn ("" when none); the leaf provides it. */
export const Needle = createContext("");

/** The pane's filter text, for code that marks or counts. */
export const useNeedle = (): string => useContext(Needle);

/** Lowercase with the same length as `text`, so offsets found in it fit `text` (a few
 * characters, "İ" for one, grow when lowercased; those stay as they are). */
function lower(text: string): string {
  const l = text.toLowerCase();
  if (l.length === text.length) return l;
  return Array.from(text, (c) => {
    const x = c.toLowerCase();
    return x.length === c.length ? x : c;
  }).join("");
}

/** The start offsets of every match of `needle` in `text`, overlapping ones included;
 * none for an empty needle. */
export function occurrences(text: string, needle: string): number[] {
  if (!needle) return [];
  const hay = lower(text);
  const n = lower(needle);
  const out: number[] = [];
  for (let i = hay.indexOf(n); i !== -1; i = hay.indexOf(n, i + 1)) out.push(i);
  return out;
}

/** True when `text` holds `needle` (case-insensitive). */
export const holds = (text: string, needle: string): boolean =>
  !!needle && lower(text).includes(lower(needle));

/** A text marks at most this many matches: one letter typed into the box on an expanded
 * 10,000-line output would otherwise build tens of thousands of elements per keystroke. */
export const MARK_CAP = 1000;

/** `text` with every match in `<mark className="match">`, the `current`-th one (0-based)
 * also "current". The needle comes from the pane's filter unless given. A match that
 * starts inside the previous one is part of it. */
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
