import { act, fireEvent, screen } from "@testing-library/react";

import { useBoard } from "../../store/store";
import { afterEach, expect, test } from "vitest";

import { FULL, TILE, reset, showPane, texts } from "../../test/board";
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

test("tile: the files changed in the newest turn with +/−, a running edit marked", () => {
  const t = showPane("diffs", TILE);
  expect(texts(".diffs-tile > div")).toEqual([
    "turn 3",
    "…/demo/hello.py +1 −1",
  ]);
  expect(document.querySelector(".pane-counters")?.textContent).toBe("2 files");
  act(() => t.push(running(3)));
  expect(texts(".diffs-tile > div")).toEqual([
    "turn 4",
    "◐ …/app/big.py +3 −0",
  ]);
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
