import { expect, test } from "vitest";

import { EDITORS, editorUrl, firstChanged } from "./editor";

test("each editor's URL, with a path holding spaces (phase 9.4b)", () => {
  const path = "/Users/dev/my demo/src/a b.py";
  expect(editorUrl(EDITORS["VS Code"], path, 12)).toBe(
    "vscode://file/Users/dev/my%20demo/src/a%20b.py:12",
  );
  expect(editorUrl(EDITORS.Cursor, path, 3)).toBe(
    "cursor://file/Users/dev/my%20demo/src/a%20b.py:3",
  );
  expect(editorUrl(EDITORS.Zed, path, 1)).toBe(
    "zed://file/Users/dev/my%20demo/src/a%20b.py:1",
  );
  expect(editorUrl(EDITORS.JetBrains, path, 7, "my demo")).toBe(
    "jetbrains://idea/navigate/reference?project=my%20demo&path=/Users/dev/my%20demo/src/a%20b.py:7",
  );
  expect(editorUrl("vscode-insiders://file/{path}:{line}", "/a/#b.py", 0)).toBe(
    "vscode-insiders://file/a/%23b.py:1",
  );
});

test("off, and anything that is not an editor, opens nothing", () => {
  expect(editorUrl("", "/a.py", 1)).toBeNull();
  expect(editorUrl("file://{path}", "/a.py", 1)).toBeNull();
  expect(editorUrl("javascript:alert('{path}')", "/a.py", 1)).toBeNull();
  expect(editorUrl("https://example.com/{path}", "/a.py", 1)).toBeNull();
});

test("a diff opens at its first changed line", () => {
  expect(firstChanged({ new_start: 10, lines: [" a", " b", "-c", "+d"] })).toBe(
    12,
  );
  expect(firstChanged({ new_start: 1, lines: ["+x"] })).toBe(1);
});
