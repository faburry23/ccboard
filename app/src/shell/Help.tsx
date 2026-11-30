// The help screen (PLAN 9.1, 3.6): the user's documentation inside the board, from the
// Markdown in docs/help/ bundled at build time, so it works offline. A table of contents
// (the # and ## headings), a filter box that hides the sections without the text, and
// every key shown with its current binding: `{key:<id>}` is the key, `{keys-table}` the
// table of every key (so the keys page is never written by hand).
import { useEffect, useMemo, useRef, useState, type ReactNode } from "react";
import Markdown from "react-markdown";

import { linkProps } from "../lib/links";
import { DEFAULT_KEYS, current, hint, shown } from "../lib/keys";
import { useUi } from "../store/ui";
import { useBoardApi } from "./context";

const FILES = import.meta.glob("../../../docs/help/*.md", {
  query: "?raw",
  import: "default",
  eager: true,
}) as Record<string, string>;

/** One `#` or `##` heading and the text under it. */
export interface Section {
  id: string;
  level: 1 | 2;
  title: string;
  body: string;
  /** The file's name (`30-keys.md`), for links between pages. */
  page: string;
}

/** GitHub's heading anchors (scripts/check-links.mjs uses the same). */
export function slug(heading: string): string {
  return heading
    .trim()
    .toLowerCase()
    .replace(/[^\p{L}\p{N}\s_-]/gu, "")
    .replace(/\s/g, "-");
}

/** The help pages in order of their number, cut at their headings. */
export function sections(files: Record<string, string> = FILES): Section[] {
  const names = Object.keys(files).sort((a, b) =>
    a.split("/").pop()!.localeCompare(b.split("/").pop()!, "en", {
      numeric: true,
    }),
  );
  const out: Section[] = [];
  for (const path of names) {
    const page = path.split("/").pop()!;
    let fenced = false;
    for (const line of files[path].split("\n")) {
      if (line.trimStart().startsWith("```")) fenced = !fenced;
      const m = fenced ? null : /^(#{1,2})\s+(.*)$/.exec(line);
      if (m) {
        const title = m[2].trim();
        out.push({
          id: slug(title.replace(/`/g, "")),
          level: m[1].length as 1 | 2,
          title,
          body: "",
          page,
        });
      } else if (out.length > 0 && out[out.length - 1].page === page) {
        out[out.length - 1].body += line + "\n";
      }
    }
  }
  return out;
}

const KEY = /\{key:([a-z_]+)\}/g;

/** The text a section is filtered on: keys as they are now, not as written. */
function searchable(s: Section, keys: Record<string, string>): string {
  return `${s.title}\n${s.body}`
    .replace(KEY, (_, id: string) => hint(id, keys))
    .toLowerCase();
}

function KeysTable() {
  const keys = useUi((s) => s.keys);
  return (
    <table className="help-keys">
      <thead>
        <tr>
          <th>Key</th>
          <th>Action</th>
          <th>What it does</th>
          <th>Where</th>
        </tr>
      </thead>
      <tbody>
        {DEFAULT_KEYS.map((d) => (
          <tr key={d.id} data-key={d.id}>
            <td>
              <kbd>{shown(current(d.id, keys))}</kbd>
            </td>
            <td>
              <code>{d.id}</code>
            </td>
            <td>{d.what}</td>
            <td>
              {d.scope === "pane" ? (d.panes ?? []).join(", ") : d.scope}
              {d.fixed ? " · fixed" : ""}
            </td>
          </tr>
        ))}
      </tbody>
    </table>
  );
}

/** A section's text as Markdown, `{key:id}` as the key now, `{keys-table}` as the table. */
function Body({
  text,
  go,
}: {
  text: string;
  go(page: string, id: string | null): void;
}) {
  const api = useBoardApi();
  const keys = useUi((s) => s.keys);
  const components = useMemo(
    () => ({
      // {key:id} arrives as inline code holding "⌨id"
      code({ children }: { children?: ReactNode }) {
        const t = String(children ?? "");
        return t.startsWith("⌨") ? (
          <kbd>{hint(t.slice(1), keys)}</kbd>
        ) : (
          <code>{children}</code>
        );
      },
      a({ href, children }: { href?: string; children?: ReactNode }) {
        const to = href ?? "";
        if (/^https?:/i.test(to))
          return (
            <a href={to} {...linkProps(api, to)}>
              {children}
            </a>
          );
        const [page, id] = to.split("#");
        return (
          <a
            href={`#help-${id ?? page}`}
            onClick={(e) => {
              e.preventDefault();
              go(page, id ?? null);
            }}
          >
            {children}
          </a>
        );
      },
    }),
    [api, keys, go],
  );
  const parts = text.replace(KEY, "`⌨$1`").split("{keys-table}");
  return (
    <>
      {parts.map((p, i) => (
        <div key={i}>
          <Markdown skipHtml components={components}>
            {p}
          </Markdown>
          {i < parts.length - 1 ? <KeysTable /> : null}
        </div>
      ))}
    </>
  );
}

export function Help() {
  const all = useMemo(() => sections(), []);
  const keys = useUi((s) => s.keys);
  const at = useUi((s) => s.helpAt);
  const [query, setQuery] = useState("");
  const body = useRef<HTMLDivElement>(null);
  const q = query.trim().toLowerCase();
  const shownSections = q
    ? all.filter((s) => searchable(s, keys).includes(q))
    : all;
  const go = useMemo(
    () => (page: string, id: string | null) => {
      const target =
        (id && all.find((s) => s.id === id)) ||
        all.find((s) => s.page === page || s.id === page);
      if (!target) return;
      setQuery("");
      // after the filter is cleared and the section is back on screen
      window.setTimeout(() =>
        body.current
          ?.querySelector(`[data-section="${target.id}"]`)
          ?.scrollIntoView?.({ block: "start" }),
      );
    },
    [all],
  );
  useEffect(() => {
    if (at) go(at, at);
  }, [at, go]);
  return (
    <div className="screen-body help">
      <nav className="help-toc" aria-label="contents">
        <input
          aria-label="help filter"
          placeholder="filter"
          autoFocus
          value={query}
          onChange={(e) => setQuery(e.target.value)}
          onKeyDown={(e) => {
            if (e.key !== "Escape") e.stopPropagation();
          }}
        />
        <ul>
          {shownSections.map((s) => (
            <li key={`${s.page}-${s.id}`} className={`toc-${s.level}`}>
              <a
                href={`#help-${s.id}`}
                onClick={(e) => {
                  e.preventDefault();
                  go(s.page, s.id);
                }}
              >
                {s.title.replace(/`/g, "")}
              </a>
            </li>
          ))}
        </ul>
      </nav>
      <div className="help-text" ref={body}>
        {shownSections.length === 0 ? (
          <p className="dim">Nothing in the help matches “{query}”.</p>
        ) : null}
        {shownSections.map((s) => (
          <section key={`${s.page}-${s.id}`} data-section={s.id}>
            {s.level === 1 ? (
              <h1>{s.title.replace(/`/g, "")}</h1>
            ) : (
              <h2>{s.title.replace(/`/g, "")}</h2>
            )}
            <Body text={s.body} go={go} />
          </section>
        ))}
      </div>
    </div>
  );
}
