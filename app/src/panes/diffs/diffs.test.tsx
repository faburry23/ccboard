import { act, fireEvent, screen } from "@testing-library/react";

import { paneAction } from "../../shell/Shell";
import { useBoard } from "../../store/store";
import { afterEach, expect, test } from "vitest";

import { FULL, TILE, counted, reset, showPane, texts } from "../../test/board";
import type { ServerFrame } from "../../store/types";

afterEach(reset);

const running = (lines: number): ServerFrame => ({
  type: "state",
  sub: "main",
  slice: "diffs",
  delta: {
    op: "upsert",
    key: "toolu_live",
    value: {
      call_id: "toolu_live",
      tool: "Write",
      turn: 4,
      seq: 700,
      running: true,
      failed: false,
      user_modified: true,
      more_files: 0,
      files: [
        {
          path: "/Users/dev/demo/src/app/big.py",
          kind: "create",
          hunks: [],
          content: Array.from({ length: lines }, (_, i) => `x = ${i}`).join(
            "\n",
          ),
          approximate: false,
          added: lines,
          removed: 0,
        },
      ],
    },
  },
});

test("at tile size: the full view, diffs under turn bars (additions 9.1)", () => {
  showPane("diffs", TILE);
  expect(document.querySelector(".pane")?.getAttribute("data-mode")).toBe(
    "full",
  );
  expect(texts(".turn-bar")).toEqual([
    "turn 1 Fix the greeting and run the tests",
    "turn 3 also update the README",
  ]);
  expect(document.querySelector(".pane-counters")?.textContent).toBe("2 files");
});

test("full: unified diffs by line under turn bars, expand, running and user marks", () => {
  const t = showPane("diffs", FULL);
  expect(texts(".turn-bar")).toEqual([
    "turn 1 Fix the greeting and run the tests",
    "turn 3 also update the README",
  ]);
  const edit = document.querySelector('[data-call="toolu_edit1"]')!;
  expect(edit.querySelector(".diff-head")?.textContent).toContain("✎ edit");
  expect(
    Array.from(edit.querySelectorAll(".dl")).map((e) => e.className),
  ).toEqual(["dl hunk", "dl ctx", "dl del", "dl add"]);
  expect(edit.querySelector(".dl.add")?.textContent).toBe(
    "        2 + print('hello')",
  );
  const sed = document.querySelector('[data-call="toolu_sed"]')!;
  expect(sed.textContent).toContain("$ via bash");
  expect(sed.textContent).toContain("$ sed -i '' 's/hello/hi/' hello.py");
  act(() => t.push(running(30)));
  const big = () => document.querySelector('[data-call="toolu_live"]')!;
  expect(big().textContent).toContain("◐ running");
  expect(big().textContent).toContain(
    "you changed this file after Claude's edit",
  );
  expect(big().querySelectorAll(".dl").length).toBe(24);
  expect(big().textContent).toContain("… 6 more lines · Enter to expand");
  fireEvent.doubleClick(big());
  expect(big().querySelectorAll(".dl").length).toBe(30);
  // the button opens and closes every block
  fireEvent.doubleClick(big());
  expect(big().querySelectorAll(".dl").length).toBe(24);
  fireEvent.click(screen.getByText("expand all"));
  expect(big().querySelectorAll(".dl").length).toBe(30);
  fireEvent.click(screen.getByText("collapse all"));
  expect(big().querySelectorAll(".dl").length).toBe(24);
});

test("a file selected elsewhere highlights every change of that file", () => {
  showPane("diffs", FULL);
  act(() =>
    useBoard.setState({
      selection: {
        turn: 3,
        file: "/Users/dev/demo/hello.py",
        call: "toolu_sed",
        origin: "leaf:x",
      },
    }),
  );
  const selected = Array.from(
    document.querySelectorAll(".diff-block.selected"),
  ).map((e) => e.getAttribute("data-call"));
  expect(selected).toEqual(["toolu_edit1", "toolu_sed"]);
});

test("v shows the changes side by side and back; the choice is kept with the leaf (phase 9.4c)", async () => {
  const { useUi } = await import("../../store/ui");
  showPane("diffs", FULL);
  expect(document.querySelector(".diff-lines.side")).toBeNull();
  act(() => void fireEvent.keyDown(window, { key: "v" }));
  expect(document.querySelector(".diff-lines.side")).toBeTruthy();
  expect(
    document.querySelector(".sd-row.change, .sd-row.add, .sd-row.del"),
  ).toBeTruthy();
  expect(document.querySelector(".pane-counters")?.textContent).toContain(
    "side by side",
  );
  expect(useUi.getState().tree).toMatchObject({ args: { side: true } });
  act(() => void fireEvent.keyDown(window, { key: "v" }));
  expect(document.querySelector(".diff-lines.side")).toBeNull();
  expect(document.querySelector(".pane-counters")?.textContent).not.toContain(
    "side by side",
  );
});

test("the counter counts the marks: short path, lines without their sign, both sides (PAN-6)", () => {
  showPane("diffs", FULL, [
    {
      type: "state",
      sub: "main",
      slice: "diffs",
      delta: {
        op: "upsert",
        key: "toolu_dz",
        value: {
          call_id: "toolu_dz",
          tool: "Edit",
          turn: 9,
          seq: 900,
          running: false,
          failed: false,
          user_modified: false,
          more_files: 0,
          files: [
            {
              // drawn as "…/demo/src/app/zork.py": the first "zork" is cut off
              path: "/Users/zork/demo/src/app/zork.py",
              kind: "edit",
              hunks: [
                {
                  old_start: 1,
                  new_start: 1,
                  lines: [" zork context", "-old zork", "+new zork"],
                },
              ],
              content: null,
              approximate: false,
              added: 1,
              removed: 1,
            },
          ],
        },
      },
    } as ServerFrame,
  ]);
  let c = counted("zork");
  expect(c.box).toBe("4 matches");
  expect(c.box).toBe(c.marks);
  // side by side, the context line is drawn on both sides
  act(() => paneAction("diff_side", ""));
  c = counted("zork");
  expect(c.box).toBe("5 matches");
  expect(c.box).toBe(c.marks);
});
