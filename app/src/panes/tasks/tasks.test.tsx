import { act, fireEvent } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import web from "../../../../tests/fixtures/frames/web.json";
import { paneAction } from "../../shell/Shell";
import type { ServerFrame } from "../../store/types";
import { FULL, TILE, counted, reset, showPane, texts } from "../../test/board";

afterEach(reset);

test("at tile size: the full view, the running task; the title's counter", () => {
  showPane("tasks", TILE, web as ServerFrame[]);
  expect(document.querySelector(".pane")?.getAttribute("data-mode")).toBe(
    "full",
  );
  expect(document.querySelector('[data-task="mon1"]')?.textContent).toContain(
    "- server listening on 8080",
  );
  expect(document.querySelector(".pane-counters")?.textContent).toBe("1 ◐ 1 ✗");
});

test("full: running by default, failed on x, the event and the summary", () => {
  showPane("tasks", FULL, web as ServerFrame[]);
  expect(texts(".task-block").length).toBe(1);
  expect(document.querySelector('[data-task="mon1"]')?.textContent).toContain(
    "- server listening on 8080",
  );
  expect(document.querySelector(".tasks-summary")?.textContent).toBe(
    "1 running · 0 finished, d shows · 1 failed, x shows",
  );
  act(() => paneAction("failures_only", ""));
  const bg = document.querySelector('[data-task="bg1"]')!;
  expect(bg.textContent).toContain(
    "✗ failed (exit 2) turn 1 · 13.0s Build everything",
  );
  expect(bg.textContent).toContain("$ make build");
  expect(bg.textContent).toContain(
    'Background command "make build" failed with exit code 2',
  );
});

test("a task says the turn it started in (the owner, 2026-12-01)", () => {
  showPane("tasks", FULL, web as ServerFrame[]);
  const heads = texts(".task-block").map((t) => /turn (\d+)/.exec(t)?.[1]);
  expect(heads.length).toBeGreaterThan(0);
  expect(heads.every((h) => h != null)).toBe(true);
});

test("c clears the failed task from the screen; the running one stays (2026-12-01)", () => {
  showPane("tasks", FULL, web as ServerFrame[]);
  act(() => void fireEvent.keyDown(window, { key: "x" })); // failed shown
  expect(document.querySelector('[data-task="bg1"]')).toBeTruthy();
  expect(document.querySelector(".pane-counters")?.textContent).toContain(
    "1 ✗",
  );
  act(() => void fireEvent.keyDown(window, { key: "c" }));
  expect(document.querySelector('[data-task="bg1"]')).toBeNull();
  expect(document.querySelector('[data-task="mon1"]')).toBeTruthy();
  expect(document.querySelector(".pane-counters")?.textContent).not.toContain(
    "✗",
  );
  expect(document.querySelector(".tasks-summary")?.textContent).toContain(
    "1 cleared",
  );
  act(() => void fireEvent.keyDown(window, { key: "d" }));
  expect(document.querySelector('[data-task="bg1"]')).toBeTruthy();
});

test("the counter counts the marks: name, the command's first line, the last event (PAN-6)", () => {
  showPane("tasks", FULL, [
    {
      type: "state",
      sub: "main",
      slice: "background",
      delta: {
        op: "upsert",
        key: "bzork",
        value: {
          task_id: "bzork",
          kind: "Bash",
          label: "zork server",
          // the second line is never drawn
          command: "zork serve\nzork --again",
          output_path: null,
          moved: false,
          started: null,
          turn: 9,
          seq: 900,
          end_seq: null,
          end_turn: null,
          status: "running",
          ended: null,
          summary: "",
          exit_code: null,
          events: 1,
          last_event: "zork is up",
        },
      },
    } as ServerFrame,
  ]);
  const c = counted("zork");
  expect(c.box).toBe("3 matches");
  expect(c.box).toBe(c.marks);
});
