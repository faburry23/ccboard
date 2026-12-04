import { act, fireEvent, render } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import frames from "../../../../tests/fixtures/frames/mixed.json";
import { BoardContext } from "../../shell/context";
import { Shell, paneAction } from "../../shell/Shell";
import { useBoard } from "../../store/store";
import type { ClientFrame, ServerFrame } from "../../store/types";
import { useUi } from "../../store/ui";
import { FULL, TILE, counted, reset, texts } from "../../test/board";
import { attach } from "../../transport/connect";
import { FakeTransport } from "../../transport/fake";

afterEach(reset);

const D = "/Users/dev/demo";
// the server's replies (crates/core/src/protocol/frames.rs: ProjectFiles, File)
const project: ServerFrame = {
  type: "project_files",
  sub: "main",
  root: D,
  paths: [
    `${D}/README.md`,
    `${D}/hello.py`,
    `${D}/src/app/main.py`,
    `${D}/test_hello.py`,
  ],
  truncated: false,
};
const file = (
  path: string,
  content: string | null,
  note = "",
): ServerFrame => ({
  type: "file",
  sub: "main",
  path,
  content,
  note,
});

function board(size = FULL) {
  const sent: ClientFrame[] = [];
  const copied: string[] = [];
  const t = new FakeTransport(frames as ServerFrame[]);
  attach(t);
  t.connect();
  useUi.setState({ tree: { view: "files" }, focused: "" });
  render(
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f),
        copy: (text) => void copied.push(text),
        history: async () => [],
      }}
    >
      <Shell sizes={{ "": size }} />
    </BoardContext.Provider>,
  );
  return { t, sent, copied };
}

test("at tile size: the full view asks for the project tree", () => {
  const { sent } = board(TILE);
  expect(document.querySelector(".pane")?.getAttribute("data-mode")).toBe(
    "full",
  );
  expect(sent.map((f) => f.type)).toContain("project_files");
});

test("full: the project tree with marks; t shows touched files only", () => {
  const { t, sent } = board();
  expect(sent.map((f) => f.type)).toContain("project_files");
  act(() => t.push(project));
  expect(texts(".files-tree .files-dir, .files-tree .files-file")).toEqual([
    "hello.py ✎1 $1",
    "README.md",
    "src/",
    "app/",
    "main.py",
    "test_hello.py ✎1 +",
  ]);
  act(() => paneAction("files_touched", ""));
  expect(texts(".files-file")).toEqual([
    "hello.py ✎1 $1",
    "test_hello.py ✎1 +",
  ]);
});

test("full: a preview read by the server; v for changes, h for versions", () => {
  const { t, sent } = board();
  act(() => t.push(project));
  // the newest touched file is selected and asked for
  expect(sent.filter((f) => f.type === "file_read").pop()).toEqual({
    type: "file_read",
    sub: "main",
    path: `${D}/hello.py`,
  });
  act(() => t.push(file(`${D}/hello.py`, "import sys\nprint('hi')\n")));
  expect(document.querySelector(".file-preview")?.textContent).toBe(
    "import sys\nprint('hi')\n",
  );
  act(() => paneAction("files_view", ""));
  expect(texts(".file-change > .dim")).toEqual([
    "turn 1 · edit +1 −1",
    "turn 3 · bash +1 −1",
  ]);
  act(() => paneAction("files_history", ""));
  expect(texts(".file-version")).toEqual([
    "1. turn 1 · edit +1 −1",
    "2. turn 3 · bash +1 −1",
  ]);
  act(() => paneAction("files_history", ""));
  // an untouched file: its preview, no selection of a turn
  const before = useBoard.getState().selection;
  fireEvent.click(document.querySelector(`[data-path="${D}/README.md"]`)!);
  expect(useBoard.getState().selection).toBe(before);
  expect(sent.filter((f) => f.type === "file_read").pop()?.path).toBe(
    `${D}/README.md`,
  );
  act(() => t.push(file(`${D}/README.md`, null, "binary file")));
  expect(document.querySelector(".files-detail")?.textContent).toContain(
    "binary file",
  );
});

test("a click shows the file's last change in the other panes; double-click copies the path", () => {
  const { t, copied } = board();
  act(() => t.push(project));
  fireEvent.click(document.querySelector(`[data-path="${D}/hello.py"]`)!);
  // its last change is the sed in turn 3
  expect(useBoard.getState().selection).toMatchObject({
    turn: 3,
    file: `${D}/hello.py`,
    call: "toolu_sed",
  });
  fireEvent.doubleClick(document.querySelector(`[data-path="${D}/hello.py"]`)!);
  expect(copied).toEqual([`${D}/hello.py`]);
  expect(document.querySelector(".files-detail")?.textContent).toContain(
    "path copied",
  );
  act(() => paneAction("copy", ""));
  expect(copied.pop()).toBe("@hello.py");
});

test("the counter counts the marks: the tree's names, not the folder above (PAN-6)", () => {
  const { t } = board();
  const R = "/Users/zork/demo";
  act(() =>
    t.push({
      type: "project_files",
      sub: "main",
      root: R,
      paths: [`${R}/zork/a.py`, `${R}/b.py`],
      truncated: false,
    } as ServerFrame),
  );
  const c = counted("zork");
  // only the folder "zork/" is drawn with the word; the root holds it too, unseen
  expect(c.box).toBe("1 match");
  expect(c.box).toBe(c.marks);
});

test("g on the file the pane is on shows its last change, as a click does (PAN-20)", () => {
  const { t } = board();
  act(() => t.push(project));
  // the pane is on the newest touched file without a click: hello.py
  expect(useBoard.getState().selection).toBeNull();
  act(() => paneAction("sync", ""));
  expect(useBoard.getState().selection).toMatchObject({
    turn: 3,
    file: `${D}/hello.py`,
    call: "toolu_sed",
  });
});
