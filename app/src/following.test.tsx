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
  act(() => paneAction("follow", ""));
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

test("entries that arrive while the window is in the background go under the divider", () => {
  const t = commands();
  act(() => useUi.setState({ windowVisible: false }));
  act(() => t.push(late("late1", 900)));
  expect(document.querySelector(".new-divider")).toBeTruthy();
  act(() => useUi.setState({ windowVisible: true }));
  // back in front, the divider stays while its row is on screen (additions 4; BRD-11)
  expect(document.querySelector(".new-divider")).not.toBeNull();
});
