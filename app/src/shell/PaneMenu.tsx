// The pane menu (the reference's command palette, ctrl+p; additions.md 6): a first step
// picks the action, a second one the side, the view, the direction or the layout, each
// a short list filtered by typing. Arrows move, Enter runs, Escape goes back then closes.
import { useEffect, useMemo, useRef, useState } from "react";

import {
  PRESETS,
  changeView,
  isPreset,
  leaves,
  neighbour,
  splitLeaf,
  swapLeaves,
  type Side,
} from "../layout/tree";
import { hint } from "../lib/keys";
import { notify } from "../lib/notice";
import { PANES } from "../panes/registry";
import { useBoard } from "../store/store";
import { closePane, setLayout, toggleZoom, useUi } from "../store/ui";
import { useBoardApi } from "./context";

/** One line per view, shown under its name (the reference's VIEW_HELP). */
export const VIEW_HELP: Record<string, string> = {
  commands: "every command with its output, other tools as one-liners",
  messages: "your prompts and Claude's answers",
  turns: "one line per turn",
  diffs: "every file change as a diff",
  todos: "Claude's to-do list",
  tasks: "background commands and monitors",
  files: "the project tree, marked with what Claude touched",
  cost: "what /cost shows, live",
  errors: "everything that needed you",
  web: "WebFetch and WebSearch calls",
  tests: "test runs found in commands",
  git: "branch, uncommitted files, commits this session",
  timeline: "time per turn: thinking, tools, waiting for you",
  context: "model, MCP servers, skills, memory files",
  system: "CPU, memory, and claude's own usage",
  notes: "your notes for the session",
  questions: "what Claude is waiting on you for",
  recap: "one card per turn: time, commands, files, tests, cost, flags",
  history: "earlier sessions that changed the file selected in files",
  page: "a web page, for docs or a video; unloaded while hidden",
  runner: "a game for while Claude works",
  snake: "a game for while Claude works",
  plot: "one series per turn: tokens, cost, duration, context",
  approvals: "commands you approved by hand, with the allow rules to paste",
  agents:
    "the subagents Claude started: what they were asked and what they said",
};

const SIDES: [Side, string][] = [
  ["left", "left of"],
  ["right", "right of"],
  ["up", "above"],
  ["down", "below"],
];

/** A layout name usable everywhere: letters, digits, - and _ (the reference's safe_name). */
export function safeName(name: string): string {
  return name
    .trim()
    .replace(/[^A-Za-z0-9_-]+/g, "-")
    .replace(/^-+|-+$/g, "")
    .slice(0, 60);
}

type Step =
  | { kind: "actions" }
  | { kind: "side" }
  | { kind: "view"; how: Side | "change" }
  | { kind: "move" }
  | { kind: "layout" }
  | { kind: "name" };

interface Item {
  label: string;
  help?: string;
  /** Also matched by the filter (a view's id). */
  also?: string;
  run(): void;
}

function List({
  items,
  placeholder,
  onBack,
}: {
  items: Item[];
  placeholder: string;
  onBack(): void;
}) {
  const [query, setQuery] = useState("");
  const [index, setIndex] = useState(0);
  const shown = useMemo(() => {
    const q = query.trim().toLowerCase();
    const hit = (i: Item) =>
      i.label.toLowerCase().includes(q) ||
      (i.also ?? "").toLowerCase().includes(q);
    return q ? items.filter(hit) : items;
  }, [items, query]);
  const at = Math.min(index, Math.max(0, shown.length - 1));
  const list = useRef<HTMLUListElement>(null);
  useEffect(() => {
    // the highlighted item stays in view while the arrows move it (the list scrolls)
    list.current
      ?.querySelector("li.selected")
      ?.scrollIntoView?.({ block: "nearest" });
  }, [at, shown]);
  return (
    <>
      <input
        className="menu-filter"
        autoFocus
        aria-label="menu filter"
        placeholder={placeholder}
        value={query}
        onChange={(e) => {
          setQuery(e.target.value);
          setIndex(0);
        }}
        onKeyDown={(e) => {
          if (e.key === "ArrowDown")
            setIndex(Math.min(at + 1, shown.length - 1));
          else if (e.key === "ArrowUp") setIndex(Math.max(at - 1, 0));
          else if (e.key === "Enter") shown[at]?.run();
          else if (e.key === "Escape") onBack();
          else return;
          e.preventDefault();
          e.stopPropagation();
        }}
      />
      <ul className="menu-items" role="listbox" ref={list}>
        {shown.map((item, i) => (
          <li
            key={item.label}
            role="option"
            aria-selected={i === at}
            className={i === at ? "selected" : undefined}
            onMouseEnter={() => setIndex(i)}
            onClick={item.run}
          >
            <span>{item.label}</span>
            {item.help ? <span className="dim">{item.help}</span> : null}
          </li>
        ))}
        {shown.length === 0 ? <li className="dim">nothing matches</li> : null}
      </ul>
    </>
  );
}

function NamePrompt({
  initial,
  existing,
  onDone,
  onBack,
}: {
  initial: string;
  /** Names already taken (saved layouts and presets): saving over one asks twice. */
  existing: string[];
  onDone(name: string): void;
  onBack(): void;
}) {
  const [value, setValue] = useState(initial);
  const [confirmed, setConfirmed] = useState(false);
  const taken = existing.includes(safeName(value));
  return (
    <>
      <div className="menu-heading">Save layout as</div>
      <input
        className="menu-filter"
        autoFocus
        aria-label="layout name"
        placeholder="name (letters, digits, - and _)"
        value={value}
        onChange={(e) => {
          setValue(e.target.value);
          setConfirmed(false);
        }}
        onKeyDown={(e) => {
          if (e.key === "Enter") {
            if (taken && !confirmed) setConfirmed(true);
            else onDone(value);
          } else if (e.key === "Escape") onBack();
          else return;
          e.preventDefault();
          e.stopPropagation();
        }}
      />
      {taken ? (
        <div className="status-input" role="alert">
          {confirmed
            ? `Enter again replaces the layout ${safeName(value)}`
            : `a layout named ${safeName(value)} exists · Enter asks again before replacing it`}
        </div>
      ) : null}
      <div className="dim">enter saves · esc cancels</div>
    </>
  );
}

export function PaneMenu() {
  const api = useBoardApi();
  const open = useUi((s) => s.menu);
  const tree = useUi((s) => s.tree);
  const focused = useUi((s) => s.focused);
  const keys = useUi((s) => s.keys);
  const layoutName = useUi((s) => s.layoutName);
  const saved = useBoard((s) => s.layouts);
  const [step, setStep] = useState<Step>({ kind: "actions" });
  const openAt = useUi((s) => s.menuStep);
  useEffect(() => {
    if (open) setStep({ kind: "actions" });
  }, [open]);
  useEffect(() => {
    // the menu bar opens it at "Save layout as…" or "Load layout…" (#menu/…)
    if (open && openAt) {
      setStep({ kind: openAt });
      useUi.setState({ menuStep: null });
    }
  }, [open, openAt]);
  useEffect(() => {
    // the saved layouts' names, for "Load layout…"
    if (open) api.send({ type: "layouts_list" });
  }, [api, open]);
  if (!open) return null;
  const close = () => useUi.setState({ menu: false });
  const back = () =>
    step.kind === "actions" ? close() : setStep({ kind: "actions" });
  const current = leaves(tree).find((l) => l.path === focused)?.leaf.view;
  // a pane turned off is not offered (its saved leaves still show its notice)
  const views = Object.keys(PANES)
    .filter((v) => !PANES[v].manifest.off)
    .sort();

  const add = (side: Side, view: string) => {
    const next = splitLeaf(tree, focused, side, view);
    setLayout(next.tree, undefined, next.path);
    close();
  };
  const change = (view: string) => {
    setLayout(changeView(tree, focused, view), undefined, focused);
    close();
  };
  const move = (dir: Side) => {
    const other = neighbour(tree, focused, dir);
    if (other === focused) {
      notify(`no pane ${dir} of this one`);
      return;
    }
    setLayout(swapLeaves(tree, focused, other), undefined, other);
    close();
  };
  const load = (name: string) => {
    if (saved.includes(name)) {
      // the server has it; the shell applies the frame when it arrives
      useUi.setState({ pendingLayout: name });
      api.send({ type: "layout_get", name });
    } else if (isPreset(name)) {
      setLayout(PRESETS[name], name);
      notify(`layout: ${name}`);
    }
    close();
  };
  const save = (raw: string) => {
    const name = safeName(raw);
    if (!name) return;
    api.send({ type: "layout_put", name, tree });
    useUi.setState({ layoutName: name });
    notify(`layout saved as ${name}`);
    close();
  };

  let body;
  if (step.kind === "actions") {
    const items: Item[] = [
      {
        label: "Add pane…",
        help: "split the focused pane: left/right make a column; up/down split inside it",
        run: () => setStep({ kind: "side" }),
      },
      {
        label: "Change pane to…",
        help: `show another view instead of ${current ?? "this one"}`,
        run: () => setStep({ kind: "view", how: "change" }),
      },
      {
        label: "Move pane…",
        help: "swap with the pane left, right, above or below",
        run: () => setStep({ kind: "move" }),
      },
      {
        label: "Close pane",
        help: `remove the focused pane (${hint("close_pane", keys)})`,
        run: () => {
          closePane();
          close();
        },
      },
      {
        label: "Zoom pane",
        help: `the focused pane fills the board, or back (${hint("zoom", keys)})`,
        run: () => {
          toggleZoom();
          close();
        },
      },
      {
        label: "Save layout as…",
        help: "keep this arrangement under a name",
        run: () => setStep({ kind: "name" }),
      },
      {
        label: "Load layout…",
        help: "a saved layout or a preset",
        run: () => setStep({ kind: "layout" }),
      },
      {
        label: "Reset layout",
        help: "back to the default layout",
        run: () => load("default"),
      },
      {
        label: "Keys…",
        help: `change the keys (${hint("settings", keys)})`,
        run: () => {
          useUi.setState({ screen: "settings" });
          close();
        },
      },
    ];
    body = (
      <List
        items={items}
        placeholder="Pane menu (type to filter · Ctrl+p · right-click a title)"
        onBack={back}
      />
    );
  } else if (step.kind === "side") {
    const items: Item[] = SIDES.map(([side, where]) => ({
      label: side,
      help: `the new pane goes ${where} this one`,
      run: () => setStep({ kind: "view", how: side }),
    }));
    body = (
      <List items={items} placeholder="Add a pane: which side?" onBack={back} />
    );
  } else if (step.kind === "view") {
    const how = step.how;
    const items: Item[] = views
      .filter((v) => how !== "change" || v !== current)
      .map((v) => ({
        // by its title, as the frame shows it; typing also finds the id (review B.16)
        label: PANES[v]?.manifest.title ?? v,
        also: v,
        // a user pane is one you installed (step 8.1)
        help: VIEW_HELP[v] ?? `your pane (${v})`,
        run: () => (how === "change" ? change(v) : add(how, v)),
      }));
    const where =
      how === "change" ? `Change ${current} to…` : `Add a pane ${how}…`;
    body = (
      <List
        items={items}
        placeholder={`${where} (type to filter)`}
        onBack={back}
      />
    );
  } else if (step.kind === "move") {
    const items: Item[] = SIDES.map(([dir]) => ({
      label: dir,
      help: `swap with the pane ${dir} of it`,
      run: () => move(dir),
    }));
    body = <List items={items} placeholder="Move the pane…" onBack={back} />;
  } else if (step.kind === "layout") {
    const names = [
      ...saved,
      ...Object.keys(PRESETS).filter((p) => !saved.includes(p)),
    ];
    const items: Item[] = names.map((n) => ({
      label: n,
      help: saved.includes(n) ? "saved" : "preset",
      run: () => load(n),
    }));
    body = <List items={items} placeholder="Load a layout…" onBack={back} />;
  } else {
    body = (
      <NamePrompt
        existing={[...saved, ...Object.keys(PRESETS)]}
        initial={["last", "default"].includes(layoutName) ? "" : layoutName}
        onDone={save}
        onBack={back}
      />
    );
  }
  const stepKey = step.kind + ("how" in step ? step.how : "");
  return (
    <div className="menu-backdrop" onMouseDown={close}>
      <div
        className="menu"
        role="dialog"
        aria-label="Pane menu"
        onMouseDown={(e) => e.stopPropagation()}
      >
        {/* keyed by step: the filter text of one step never carries into the next */}
        <div key={stepKey} className="menu-step">
          {body}
        </div>
      </div>
    </div>
  );
}
