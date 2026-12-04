import {
  act,
  cleanup,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";

import frames from "../../../../tests/fixtures/frames/mixed.json";
import { leaves } from "../../layout/tree";
import { useNotice } from "../../lib/notice";
import { BoardContext } from "../../shell/context";
import { Shell, paneAction } from "../../shell/Shell";
import { entries } from "../../store/slices";
import { resetBoard, useBoard } from "../../store/store";
import type { ServerFrame } from "../../store/types";
import { resetUi, useUi } from "../../store/ui";
import { attach } from "../../transport/connect";
import { FakeTransport } from "../../transport/fake";
import "../index";
import { type Call, wholeOutput } from "./data";

let transport: FakeTransport;

beforeEach(() => {
  transport = new FakeTransport(frames as ServerFrame[]);
  attach(transport);
  transport.connect();
});

afterEach(() => {
  cleanup();
  resetBoard();
  resetUi();
  vi.useRealTimers();
});

const one = () => useUi.setState({ tree: { view: "commands" }, focused: "" });

test("at tile size: the full list, failures only works; the title's counter", () => {
  one();
  render(<Shell sizes={{ "": { w: 300, h: 150 } }} />);
  expect(document.querySelector(".pane")?.getAttribute("data-mode")).toBe(
    "full",
  );
  expect(document.querySelectorAll("[data-call]").length).toBeGreaterThan(3);
  act(() => paneAction("failures_only", ""));
  expect(
    Array.from(document.querySelectorAll("[data-call]")).every((e) =>
      /status-(error|denied|interrupted)/.test(e.className + e.innerHTML),
    ),
  ).toBe(true);
  expect(document.querySelector(".pane-counters")?.textContent).toBe("2 ✗");
});

test("the full view: every call, failures only, filter, expand, copy", () => {
  one();
  const copied: string[] = [];
  render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
  const calls = () =>
    Array.from(document.querySelectorAll("[data-call]")).map((e) =>
      e.getAttribute("data-call"),
    );
  expect(calls()).toContain("toolu_bash_ok");
  expect(calls().length).toBe(10);
  // a rule between turns: the turn number and the prompt's first words
  expect(
    Array.from(document.querySelectorAll(".turn-bar")).map(
      (e) => e.textContent,
    ),
  ).toEqual([
    "turn 1 Fix the greeting and run the tests",
    "turn 2 What does this screenshot show?",
    "turn 3 also update the README",
  ]);
  // a click on a turn bar selects the start of that turn
  fireEvent.click(document.querySelector('.turn-bar[data-turn="3"]')!);
  expect(useBoard.getState().selection).toMatchObject({
    turn: 3,
    src: "turns",
  });
  expect(useBoard.getState().selection?.seq).toBeUndefined();
  // other tools read "✓ Edit …/demo/hello.py", the label once
  const heads = Array.from(document.querySelectorAll(".call-head")).map(
    (e) => e.textContent ?? "",
  );
  expect(heads.some((h) => /^✓ Edit …\/\S+\/hello\.py/.test(h))).toBe(true);
  expect(heads.some((h) => /Edit Edit|Read Read|Write Write/.test(h))).toBe(
    false,
  );
  expect(
    document.querySelector('[data-call="toolu_bash_fail"]')?.textContent,
  ).toContain("exit 2");
  expect(
    document.querySelector('[data-call="toolu_grep"]')?.textContent,
  ).toContain("No matches found");
  act(() => paneAction("failures_only", ""));
  expect(calls()).toEqual(["toolu_bash_fail", "toolu_denied"]);
  act(() => paneAction("failures_only", ""));
  act(() => useUi.setState({ filters: { "": "pytest" } }));
  expect(calls()).toEqual(["toolu_bash_ok"]);
  act(() => useUi.setState({ filters: { "": "" } }));
  const big = document.querySelector('[data-call="toolu_big"]')!;
  fireEvent.doubleClick(big);
  expect(
    document.querySelector('[data-call="toolu_big"] .call-output')?.textContent,
  ).toContain("line 1");
  void copied;
  // the progress note before the edit is in messages only (review B.18)
  expect(screen.queryByText(/Let me fix the greeting/)).toBeNull();
  // the button opens every block; Enter still closes one; the button closes all.
  // toolu_big's output is one line, shown whole when folded too (b0a0427), so these
  // checks use a twenty-line output: folded, its first lines are hidden
  fireEvent.doubleClick(big); // closed again
  act(() => transport.push(longCall()));
  const long = document.querySelector('[data-call="toolu_find"]')!;
  const longOut = () =>
    document.querySelector('[data-call="toolu_find"] .call-output')
      ?.textContent ?? "";
  expect(longOut()).not.toContain("building alpha");
  fireEvent.click(screen.getByText("expand all"));
  expect(longOut()).toContain("building alpha");
  fireEvent.doubleClick(long);
  expect(longOut()).not.toContain("building alpha");
  fireEvent.click(screen.getByText("collapse all"));
  expect(screen.getByText("expand all")).toBeTruthy();
  expect(longOut()).not.toContain("building alpha");
});

test("following pauses on a click and resumes on f; new entries go under the divider", () => {
  vi.useFakeTimers();
  one();
  render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
  fireEvent.click(document.querySelector('[data-call="toolu_grep"]')!);
  expect(screen.getByText(/paused · following again in 20 s/)).toBeTruthy();
  act(() =>
    transport.push({
      type: "state",
      sub: "main",
      slice: "calls",
      delta: {
        op: "upsert",
        key: "late",
        value: {
          id: "late",
          turn: 3,
          seq: 999,
          name: "Bash",
          summary: "$ make",
          command: "make",
          status: "running",
          output_head: [],
          output_tail: [],
          output_lines: 0,
          output_bytes: 0,
          sidechain: false,
        },
      },
    }),
  );
  expect(
    document
      .querySelector(".new-divider")
      ?.nextElementSibling?.getAttribute("data-call"),
  ).toBe("late");
  act(() => void fireEvent.keyDown(window, { key: "f" }));
  expect(screen.queryByText(/paused/)).toBeNull();
  // following again, the divider stays while the row it marks is on screen (additions 4;
  // BRD-11): it goes once scrolled off the top (lib/follow.test.tsx)
  expect(document.querySelector(".new-divider")).not.toBeNull();
});

test("following comes back by itself after 20 s without interaction", () => {
  vi.useFakeTimers();
  one();
  render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
  fireEvent.click(document.querySelector('[data-call="toolu_grep"]')!);
  act(() => void vi.advanceTimersByTime(19_000));
  expect(screen.getByText(/following again in 1 s/)).toBeTruthy();
  act(() => void vi.advanceTimersByTime(1_000));
  expect(screen.queryByText(/paused/)).toBeNull();
});

test("the filter box opens with / and Escape clears it", () => {
  one();
  render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
  act(() => void fireEvent.keyDown(window, { key: "/" }));
  const box = screen.getByLabelText("filter") as HTMLInputElement;
  fireEvent.change(box, { target: { value: "rm -rf" } });
  expect(
    Array.from(document.querySelectorAll("[data-call]")).map((e) =>
      e.getAttribute("data-call"),
    ),
  ).toEqual(["toolu_denied"]);
  fireEvent.keyDown(box, { key: "Escape" });
  expect(screen.queryByLabelText("filter")).toBeNull();
  expect(document.querySelectorAll("[data-call]").length).toBe(10);
  expect(leaves(useUi.getState().tree).length).toBe(1);
});

test("a selection with a call highlights that command only", () => {
  one();
  render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
  act(() =>
    useBoard.setState({
      selection: { turn: 3, call: "toolu_sed", origin: "leaf:x" },
    }),
  );
  expect(
    Array.from(document.querySelectorAll(".call.selected")).map((e) =>
      e.getAttribute("data-call"),
    ),
  ).toEqual(["toolu_sed"]);
});

test("dropped calls: a line at the top; a jump to an older turn says so (additions 9.2)", () => {
  one();
  render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
  expect(document.querySelector(".older-note")).toBeNull(); // nothing dropped
  const kept = (frames as ServerFrame[]).flatMap((f) =>
    f.type === "state" && f.slice === "calls" && "snapshot" in f
      ? (f.snapshot as { calls: { turn: number; id: string }[] }).calls.filter(
          (c) => c.turn >= 2,
        )
      : [],
  );
  act(() =>
    transport.push({
      type: "state",
      sub: "main",
      slice: "calls",
      snapshot: { calls: kept, dropped: 3 },
    } as ServerFrame),
  );
  expect(document.querySelector(".older-note")?.textContent).toBe(
    "3 older entries not shown (the export has everything)",
  );
  act(() =>
    transport.push({
      type: "state",
      sub: "main",
      slice: "calls",
      delta: { op: "remove", key: kept[0].id, dropped: 4 },
    } as ServerFrame),
  );
  expect(document.querySelector(".older-note")?.textContent).toContain(
    "4 older entries",
  );
  act(() => useBoard.setState({ selection: { turn: 1, origin: "leaf:x" } }));
  expect(useNotice.getState()?.text).toBe(
    "turn 1 is older than this pane keeps (the export has everything)",
  );
});

test("commands only: no progress notes in this pane (review B.18)", () => {
  one();
  render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
  const kept = entries(useBoard.getState().slices.calls ?? null).length;
  expect(
    useBoard
      .getState()
      .events.some((e) => e.kind === "AssistantText" && e.final === false),
  ).toBe(true); // the fixture has notes
  expect(document.querySelector(".pane .note")).toBeNull();
  expect(document.querySelectorAll("[data-call]").length).toBe(kept);
});

test("g acts on the entry the pane landed on, not the newest (found 2026-12-01)", () => {
  one();
  render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
  // a click in another pane selected turn 1: this pane landed on turn 1's first call
  act(() =>
    useBoard.setState({
      selection: { turn: 1, src: "turns", origin: "leaf:other" },
    }),
  );
  act(() => void fireEvent.keyDown(window, { key: "g" }));
  const sel = useBoard.getState().selection!;
  expect(sel.turn).toBe(1);
  expect(sel.call).toBe("toolu_edit1");
  expect(sel.origin).toBe("leaf:");
});

test("↓ and ↑ select the next and previous entry, like a click (found 2026-12-01)", () => {
  one();
  render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
  act(() =>
    useBoard.setState({
      selection: { turn: 1, src: "turns", origin: "leaf:other" },
    }),
  );
  act(() => void fireEvent.keyDown(window, { key: "ArrowDown" }));
  const first = useBoard.getState().selection!;
  expect(first.call).toBe("toolu_write1"); // after turn 1's first call
  expect(first.origin).toBe("leaf:");
  act(() => void fireEvent.keyDown(window, { key: "ArrowUp" }));
  expect(useBoard.getState().selection?.call).toBe("toolu_edit1");
  act(() => void fireEvent.keyDown(window, { key: "ArrowUp" }));
  expect(useBoard.getState().selection?.call).toBe("toolu_edit1"); // the first stays
});

/** A finished command with a 20-line output: three head lines kept, five tail lines. */
const longCall = (extra: Record<string, unknown> = {}): ServerFrame =>
  ({
    type: "state",
    sub: "main",
    slice: "calls",
    delta: {
      op: "upsert",
      key: extra.id ?? "toolu_find",
      value: {
        id: "toolu_find",
        turn: 3,
        seq: 9_000,
        name: "Bash",
        summary: "$ make check",
        command: "make check",
        status: "ok",
        output_head: ["building alpha", "building beta", "building gamma"],
        output_tail: [
          "test one ok",
          "test two ok",
          "error: alpha failed",
          "test four ok",
          "done",
        ],
        output_lines: 20,
        output_bytes: 300,
        sidechain: false,
        ...extra,
      },
    },
  }) as ServerFrame;

test("a filter marks the word in a command and in its output (9.9a)", () => {
  one();
  render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
  act(() => transport.push(longCall()));
  const block = () => document.querySelector('[data-call="toolu_find"]')!;
  const marks = (sel: string) =>
    Array.from(block().querySelectorAll(`${sel} mark.match`)).map(
      (m) => m.textContent,
    );
  act(() => useUi.setState({ filters: { "": "MAKE" } }));
  expect(marks("code")).toEqual(["make"]);
  expect(block().querySelector("code")?.textContent).toBe("make check");
  // the match is in the preview (the output's last lines): marked there, nothing swapped
  act(() => useUi.setState({ filters: { "": "alpha" } }));
  expect(marks(".call-output")).toEqual(["alpha"]);
  expect(block().querySelector(".call-output")?.textContent).toContain("done");
  expect(block().querySelector(".match-count")).toBeNull();
  // no filter: no mark anywhere in the pane
  act(() => useUi.setState({ filters: { "": "" } }));
  expect(document.querySelector(".pane mark")).toBeNull();
});

test("collapsed, with no match in its preview: the matching line and the count (9.9a)", () => {
  one();
  render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
  act(() => transport.push(longCall()));
  const block = () => document.querySelector('[data-call="toolu_find"]')!;
  const output = () => block().querySelector(".call-output")?.textContent ?? "";
  // "building" is only in the first lines, which the collapsed entry does not show
  act(() => useUi.setState({ filters: { "": "building" } }));
  expect(output()).toContain("… building alpha");
  expect(output()).not.toContain("done"); // the last preview line gave its place
  expect(output()).toContain("test four ok");
  expect(
    Array.from(block().querySelectorAll(".call-output mark.match")).map(
      (m) => m.textContent,
    ),
  ).toEqual(["building"]);
  expect(block().querySelector(".match-count")?.textContent).toBe(
    " · 3 matches",
  );
  // one match: singular; expanded, the entry shows its own lines and no count
  act(() => useUi.setState({ filters: { "": "gamma" } }));
  expect(output()).toContain("… building gamma");
  expect(block().querySelector(".match-count")?.textContent).toBe(" · 1 match");
  fireEvent.doubleClick(block());
  expect(output()).not.toContain("… building gamma");
  expect(output()).toContain("building gamma");
  expect(block().querySelector(".match-count")).toBeNull();
});

test("Enter and Shift+Enter in the filter box step through the matches (9.9b)", () => {
  one();
  const copied: string[] = [];
  render(
    <BoardContext.Provider
      value={{
        send: () => {},
        copy: (t) => void copied.push(t),
        history: async () => [],
      }}
    >
      <Shell sizes={{ "": { w: 900, h: 600 } }} />
    </BoardContext.Provider>,
  );
  act(() => transport.push(longCall()));
  act(() => void fireEvent.keyDown(window, { key: "/" }));
  const box = screen.getByLabelText("filter") as HTMLInputElement;
  fireEvent.change(box, { target: { value: "building" } });
  const count = () => screen.queryByLabelText("matches")?.textContent;
  expect(count()).toBe("3 matches");
  const block = () => document.querySelector('[data-call="toolu_find"]')!;
  const current = () => {
    const m = block().querySelector("mark.match.current");
    return m
      ? Array.from(block().querySelectorAll("mark.match")).indexOf(m)
      : null;
  };
  fireEvent.keyDown(box, { key: "Enter" });
  expect(count()).toBe("1 of 3");
  expect(current()).toBe(0); // the swapped line of the collapsed entry
  // the second one is in the hidden part: the entry opens on it
  fireEvent.keyDown(box, { key: "Enter" });
  expect(count()).toBe("2 of 3");
  expect(block().querySelector(".call-output")?.textContent).toContain(
    "building beta",
  );
  expect(current()).toBe(1);
  fireEvent.keyDown(box, { key: "Enter", shiftKey: true });
  expect(count()).toBe("1 of 3");
  expect(current()).toBe(0);
  // the buttons do the same
  fireEvent.click(screen.getByLabelText("previous match"));
  expect(count()).toBe("3 of 3");
  fireEvent.click(screen.getByLabelText("next match"));
  expect(count()).toBe("1 of 3");
  // y copies the entry stepped to
  act(() => paneAction("copy", ""));
  expect(copied).toEqual(["make check"]);
  // Escape: no filter, no marks, no counter
  fireEvent.keyDown(box, { key: "Escape" });
  expect(document.querySelector(".pane mark")).toBeNull();
  expect(screen.queryByLabelText("matches")).toBeNull();
});

test("the counter counts what is drawn: a command once, a hidden output not (PAN-5)", () => {
  one();
  render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
  // the summary repeats a Bash command's first line; the row draws the command only
  act(() =>
    transport.push(
      longCall({ command: "frobnicate --all", summary: "$ frobnicate --all" }),
    ),
  );
  // another tool draws its summary only: its output passes the filter, uncounted
  act(() =>
    transport.push(
      longCall({
        id: "toolu_read",
        name: "Read",
        summary: "Read …/notes.txt",
        command: null,
        output_head: ["frobnicate later"],
        output_tail: [],
        output_lines: 1,
      }),
    ),
  );
  act(() => useUi.setState({ filters: { "": "frobnicate" }, filterOpen: "" }));
  const count = () => screen.getByLabelText("matches").textContent;
  const marks = () => document.querySelectorAll(".pane mark.match").length;
  expect(document.querySelector('[data-call="toolu_read"]')).not.toBeNull();
  expect(count()).toBe("1 match");
  expect(marks()).toBe(1);
  act(() => void fireEvent.keyDown(window, { key: "g", ctrlKey: true }));
  expect(count()).toBe("1 of 1");
  act(() => void fireEvent.keyDown(window, { key: "g", ctrlKey: true }));
  expect(count()).toBe("1 of 1"); // one match: the step stays on it
  // and opens nothing: the entry still shows its folded output
  expect(
    document.querySelector('[data-call="toolu_find"] .call-output')
      ?.textContent,
  ).toContain("… 15 lines above");
});

test("Ctrl+g steps from the pane; without a filter it does nothing (9.9b)", () => {
  one();
  render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
  act(() => transport.push(longCall()));
  act(() => void fireEvent.keyDown(window, { key: "g", ctrlKey: true }));
  expect(document.querySelector("mark.match.current")).toBeNull();
  act(() => useUi.setState({ filters: { "": "alpha" }, filterOpen: "" }));
  expect(screen.getByLabelText("matches").textContent).toBe("2 matches");
  act(() => void fireEvent.keyDown(window, { key: "g", ctrlKey: true }));
  expect(screen.getByLabelText("matches").textContent).toBe("1 of 2");
  act(
    () =>
      void fireEvent.keyDown(window, {
        key: "G",
        ctrlKey: true,
        shiftKey: true,
      }),
  );
  expect(screen.getByLabelText("matches").textContent).toBe("2 of 2");
});

test("folded, a short output shows whole; a long one its last lines (bug, 2026-12-02)", () => {
  one();
  render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
  const output = (id: string) =>
    document.querySelector(`[data-call="${id}"] .call-output`)?.textContent ??
    null;
  // one line of output, kept in the head: it was not shown at all when folded
  expect(output("toolu_bash_ok")).toBe("1 passed in 0.01s");
  expect(output("toolu_bash_fail")).toContain("can't open file 'missing.py'");
  // six lines: three in the head, three in the tail; all six, nothing "above"
  act(() =>
    transport.push(
      longCall({
        id: "toolu_six",
        seq: 9_001,
        output_head: ["l1", "l2", "l3"],
        output_tail: ["l4", "l5", "l6"],
        output_lines: 6,
      }),
    ),
  );
  expect(output("toolu_six")).toBe("l1\nl2\nl3\nl4\nl5\nl6");
  // twenty lines: the last five, and how many are above
  act(() => transport.push(longCall()));
  expect(output("toolu_find")).toBe(
    "… 15 lines above · Enter to expand\ntest one ok\ntest two ok\nerror: alpha failed\ntest four ok\ndone",
  );
});

test("a cut output line is not the whole output: the fold says so and expanding fetches it (9.7)", () => {
  one();
  render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
  const output = (id: string) =>
    document.querySelector(`[data-call="${id}"] .call-output`)?.textContent ??
    null;
  act(() =>
    transport.push(
      longCall({
        id: "toolu_cut",
        seq: 9_002,
        output_head: ["x".repeat(1000) + "…"],
        output_tail: [],
        output_lines: 1,
        output_bytes: 11_000,
        output_cut: true,
      }),
    ),
  );
  expect(output("toolu_cut")).toContain("… long lines cut · Enter to expand");
  const c: Call = {
    id: "toolu_cut",
    turn: 3,
    seq: 9_002,
    name: "Bash",
    summary: "$ cat big",
    status: "ok",
    output_head: ["x…"],
    output_tail: [],
    output_lines: 1,
    output_bytes: 11_000,
    sidechain: false,
  };
  expect(wholeOutput(c)).toBe(true);
  expect(wholeOutput({ ...c, output_cut: true })).toBe(false);
});

test("expanding a call older than the board's events reads its output from the log (9.7b)", async () => {
  one();
  const asked: number[] = [];
  const full = Array.from({ length: 20 }, (_, i) => `full line ${i + 1}`).join(
    "\n",
  );
  render(
    <BoardContext.Provider
      value={{
        send: () => {},
        copy: () => {},
        history: async (turn) => {
          asked.push(turn);
          return [
            {
              kind: "ToolResult",
              turn: 3,
              seq: 9_001,
              tool_use_id: "toolu_find",
              content: full,
            },
          ];
        },
      }}
    >
      <Shell sizes={{ "": { w: 900, h: 600 } }} />
    </BoardContext.Provider>,
  );
  act(() => transport.push(longCall()));
  const output = () =>
    document.querySelector('[data-call="toolu_find"] .call-output')
      ?.textContent ?? "";
  expect(output()).toContain("… 15 lines above");
  fireEvent.doubleClick(document.querySelector('[data-call="toolu_find"]')!);
  // opened before the answer: the lines it has
  expect(output()).toContain("building alpha");
  await waitFor(() => expect(output()).toContain("full line 20"));
  expect(asked).toEqual([3]);
  // folded and opened again: no second request
  const block = document.querySelector('[data-call="toolu_find"]')!;
  fireEvent.doubleClick(block);
  fireEvent.doubleClick(block);
  expect(asked).toEqual([3]);
  expect(output()).toContain("full line 1");
  // a short output asks nothing: the board has all of it
  fireEvent.doubleClick(document.querySelector('[data-call="toolu_bash_ok"]')!);
  expect(asked).toEqual([3]);
});

test("expand all reads an old call's output too, and says what is not loaded yet (PAN-8)", async () => {
  one();
  const asked: number[] = [];
  let answer: (v: unknown[]) => void = () => {};
  render(
    <BoardContext.Provider
      value={{
        send: () => {},
        copy: () => {},
        history: (turn) => {
          asked.push(turn);
          return new Promise((r) => (answer = r as (v: unknown[]) => void));
        },
      }}
    >
      <Shell sizes={{ "": { w: 900, h: 600 } }} />
    </BoardContext.Provider>,
  );
  act(() => transport.push(longCall()));
  const output = () =>
    document.querySelector('[data-call="toolu_find"] .call-output')
      ?.textContent ?? "";
  fireEvent.click(screen.getByRole("button", { name: "expand all" }));
  expect(asked).toEqual([3]); // asked by opening, not only by Enter
  // until it comes: the kept lines, and the gap said, not 8 lines that look whole
  expect(output()).toContain(
    "building gamma\n… 12 lines not loaded …\ntest one ok",
  );
  await act(async () =>
    answer([
      {
        kind: "ToolResult",
        turn: 3,
        seq: 9_001,
        tool_use_id: "toolu_find",
        content: "all 20 lines",
      },
    ]),
  );
  expect(output()).toContain("all 20 lines");
  expect(output()).not.toContain("not loaded");
});

test("a session switch starts the pane afresh: no entry stays open (PAN-7)", () => {
  one();
  render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
  act(() => transport.push(longCall()));
  const output = () =>
    document.querySelector('[data-call="toolu_find"] .call-output')
      ?.textContent ?? "";
  fireEvent.doubleClick(document.querySelector('[data-call="toolu_find"]')!);
  expect(output()).not.toContain("lines above"); // open
  // another session, whose call has the same log line
  act(() =>
    transport.push({
      type: "session",
      sub: "main",
      switched: true,
      session: { id: "other", path: "other.jsonl", cwd: "/Users/dev/api" },
      meta: {},
    } as unknown as ServerFrame),
  );
  act(() => transport.push(longCall()));
  expect(output()).toContain("… 15 lines above"); // folded, as a new entry is
});
