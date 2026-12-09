// Following details (additions.md 4): a filter keeps its pane paused, f skips it; entries
// that arrive while the window is in the background get the divider; the strip counts
// paused panes and a click there follows them all.
import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import frames from "../../tests/fixtures/frames/mixed.json";
import "./panes";
import { Shell, paneAction } from "./shell/Shell";
import type { ServerFrame } from "./store/types";
import { useUi } from "./store/ui";
import { reset } from "./test/board";
import { attach } from "./transport/connect";
import { FakeTransport } from "./transport/fake";

afterEach(() => {
  vi.useRealTimers();
  reset();
});

function commands() {
  const t = new FakeTransport(frames as ServerFrame[]);
  attach(t);
  t.connect();
  useUi.setState({ tree: { view: "commands" }, focused: "" });
  render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
  return t;
}
const late = (id: string, seq: number): ServerFrame => ({
  type: "state",
  sub: "main",
  slice: "calls",
  delta: {
    op: "upsert",
    key: id,
    value: {
      id,
      turn: 3,
      seq,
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
});

test("a filter keeps the pane paused past the countdown; f leaves it; Escape clears it", () => {
  vi.useFakeTimers();
  commands();
  act(() => paneAction("filter", ""));
  fireEvent.change(screen.getByLabelText("filter"), {
    target: { value: "pytest" },
  });
  expect(screen.getByText("⏸ paused · filter active, Esc")).toBeTruthy();
  act(() => void vi.advanceTimersByTime(30_000));
  expect(screen.getByText("⏸ paused · filter active, Esc")).toBeTruthy();
  act(() => paneAction("catch_up", ""));
  expect(screen.getByText("⏸ paused · filter active, Esc")).toBeTruthy();
  fireEvent.keyDown(screen.getByLabelText("filter"), { key: "Escape" });
  expect(screen.queryByText(/paused/)).toBeNull();
});

test("the strip counts paused panes; a click there follows them", () => {
  commands();
  fireEvent.click(document.querySelector('[data-call="toolu_grep"]')!);
  const strip = screen.getByTestId("strip");
  expect(strip.textContent).toContain("⏸ 1 pane paused · f");
  act(() => void fireEvent.click(strip.querySelector(".strip-paused")!));
  expect(strip.textContent).not.toContain("paused");
});

type Snap = Record<string, unknown> & {
  entries: Record<string, unknown>[];
  turns: Record<string, Record<string, unknown>>;
  runs: Record<string, unknown>[];
};
/** A copy of the recorded snapshot of `slice`. */
const recorded = (slice: string): Snap =>
  JSON.parse(
    JSON.stringify(
      (frames as { type: string; slice?: string; snapshot?: unknown }[]).find(
        (f) => f.type === "state" && f.slice === slice && f.snapshot,
      )!.snapshot,
    ),
  );
const webEntry = (seq: number) => ({
  call_id: `w${seq}`,
  tool: "WebFetch",
  turn: 3,
  seq,
  target: `https://example.org/${seq}`,
  host: "example.org",
  status: "ok",
  duration_ms: 100,
  code: 200,
  bytes: 10,
  hits: [],
});
const oneMoreTurn = (slice: string) => () => {
  const s = recorded(slice);
  s.turns["9"] = { ...s.turns["1"], turn: 9 };
  return s;
};

/** Each list pane with the divider: its slice, as recorded (or `before`), then with one
 * entry more. */
const GROWS: Record<
  string,
  { slice: string; before?: unknown; after: () => unknown }
> = {
  errors: {
    slice: "errors",
    after: () => {
      const s = recorded("errors");
      s.entries.push({ ...s.entries[0], id: 99, seq: 999 });
      return s;
    },
  },
  turns: { slice: "turns", after: oneMoreTurn("turns") },
  timeline: { slice: "timing", after: oneMoreTurn("timing") },
  recap: { slice: "turns", after: oneMoreTurn("turns") },
  tests: {
    slice: "tests",
    after: () => {
      const s = recorded("tests");
      s.runs.push({ ...s.runs[0], call_id: "toolu_new", seq: 999 });
      return s;
    },
  },
  web: {
    slice: "web",
    before: { entries: [webEntry(900)] },
    after: () => ({ entries: [webEntry(900), webEntry(901)] }),
  },
};

for (const [view, grow] of Object.entries(GROWS)) {
  test(`${view}: back in front, the divider stays while its row is on screen (BRD-11)`, () => {
    const t = new FakeTransport(frames as ServerFrame[]);
    attach(t);
    t.connect();
    useUi.setState({ tree: { view }, focused: "" });
    render(<Shell sizes={{ "": { w: 900, h: 600 } }} />);
    const push = (snapshot: unknown) =>
      act(() =>
        t.push({
          type: "state",
          sub: "main",
          slice: grow.slice,
          snapshot,
        } as ServerFrame),
      );
    if (grow.before) push(grow.before);
    act(() => useUi.setState({ windowVisible: false }));
    push(grow.after());
    expect(document.querySelector(".new-divider")).not.toBeNull();
    // following again (additions 4): it goes once its row has scrolled off the top, which
    // a test DOM never does; before, these six dropped it at once
    act(() => useUi.setState({ windowVisible: true }));
    expect(document.querySelector(".new-divider")).not.toBeNull();
  });
}

test("entries that arrive while the window is in the background go under the divider", () => {
  const t = commands();
  act(() => useUi.setState({ windowVisible: false }));
  act(() => t.push(late("late1", 900)));
  expect(document.querySelector(".new-divider")).toBeTruthy();
  act(() => useUi.setState({ windowVisible: true }));
  // back in front, the divider stays while its row is on screen (additions 4; BRD-11)
  expect(document.querySelector(".new-divider")).not.toBeNull();
});
