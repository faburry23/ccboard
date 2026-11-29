// A task's live output (additions.md 6): asked for once a second only while the task is
// open and the pane is on screen.
import { act, fireEvent, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import web from "../../../../tests/fixtures/frames/web.json";
import "..";
import { BoardContext } from "../../shell/context";
import { Shell } from "../../shell/Shell";
import type { ClientFrame, ServerFrame } from "../../store/types";
import { useUi } from "../../store/ui";
import { reset } from "../../test/board";
import { attach } from "../../transport/connect";
import { FakeTransport } from "../../transport/fake";

afterEach(() => {
  vi.useRealTimers();
  reset();
});

test("a double-click shows the task's output, read every second while open and visible", () => {
  vi.useFakeTimers();
  const sent: ClientFrame[] = [];
  const t = new FakeTransport(web as ServerFrame[]);
  attach(t);
  t.connect();
  useUi.setState({ tree: { view: "tasks" }, focused: "" });
  render(
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f),
        copy: () => {},
        history: async () => [],
      }}
    >
      <Shell sizes={{ "": { w: 900, h: 600 } }} />
    </BoardContext.Provider>,
  );
  const asks = () => sent.filter((f) => f.type === "task_output").length;
  fireEvent.doubleClick(document.querySelector('[data-task="mon1"]')!);
  expect(sent.filter((f) => f.type === "task_output").pop()).toEqual({
    type: "task_output",
    sub: "main",
    task_id: "mon1",
  });
  act(() =>
    t.push({
      type: "task_output",
      sub: "main",
      task_id: "mon1",
      lines: ["listening on 8080"],
      note: "",
    }),
  );
  expect(document.querySelector(".task-output")?.textContent).toContain(
    "listening on 8080",
  );
  act(() => void vi.advanceTimersByTime(3000));
  expect(asks()).toBe(4);
  // the window hidden: no more reads
  act(() => useUi.setState({ windowVisible: false }));
  act(() => void vi.advanceTimersByTime(3000));
  expect(asks()).toBe(4);
  // closed: none either
  act(() => useUi.setState({ windowVisible: true }));
  fireEvent.doubleClick(document.querySelector('[data-task="mon1"]')!);
  const n = asks();
  act(() => void vi.advanceTimersByTime(3000));
  expect(asks()).toBe(n);
});
