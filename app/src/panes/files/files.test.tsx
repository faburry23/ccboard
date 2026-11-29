import { act, fireEvent } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import { paneAction } from "../../shell/Shell";
import { useBoard } from "../../store/store";
import { FULL, TILE, reset, showPane, texts } from "../../test/board";

afterEach(reset);

test("tile: changed and only-read counts, the last files touched with marks", () => {
  showPane("files", TILE);
  expect(texts(".files-tile > div")).toEqual([
    "2 changed · 0 only read",
    "✎1 $1 hello.py",
    "✎1 + test_hello.py",
  ]);
});

test("full: the tree with marks, the file's changes, versions on h, copy @path", () => {
  showPane("files", FULL);
  expect(texts(".files-file")).toEqual([
    "hello.py ✎1 $1",
    "test_hello.py ✎1 +",
  ]);
  // the newest touched file is shown: hello.py with its edit and its sed change
  expect(document.querySelector(".files-detail strong")?.textContent).toBe(
    "hello.py",
  );
  expect(texts(".file-change > .dim")).toEqual([
    "turn 1 · edit +1 −1",
    "turn 3 · bash +1 −1",
  ]);
  act(() => paneAction("files_history", ""));
  expect(texts(".file-version")).toEqual([
    "1. turn 1 · edit +1 −1",
    "2. turn 3 · bash +1 −1",
  ]);
  fireEvent.click(document.querySelector('[data-path$="test_hello.py"]')!);
  expect(useBoard.getState().selection).toMatchObject({ turn: 1 });
  expect(texts(".file-version")).toEqual(["1. turn 1 · create +2 −0"]);
});
