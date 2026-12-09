import { describe, expect, test } from "vitest";

import {
  DEFAULT_KEYS,
  actionFor,
  changesToStore,
  clash,
  current,
  hint,
  isFixedKey,
  keyName,
  migrateKeys,
  type KeyDef,
} from "./keys";

const defs: KeyDef[] = [
  ...DEFAULT_KEYS,
  { id: "pane_a", key: "q", what: "a", scope: "pane", panes: ["files"] },
  { id: "pane_b", key: "q", what: "b", scope: "pane", panes: ["files"] },
  { id: "entries_a", key: "w", what: "c", scope: "entries" },
];

describe("clash rules", () => {
  test("1: the same scope may not share a key", () => {
    expect(clash("catch_up", "z", {})).toMatch(/already zoom/);
    expect(clash("files_view", "t", {})).toMatch(/already files_touched/);
    expect(clash("toggle_done", "t", {})).toBeNull(); // other panes: they never have focus together
  });

  test("2: a board key may not equal a pane or entries key", () => {
    expect(clash("catch_up", "d", {})).toMatch(/would hide/);
    expect(clash("files_touched", "e", {})).toMatch(/would hide/);
    expect(clash("catch_up", "Enter", {})).toMatch(/would hide/);
  });

  test("3: an entries key may not equal a pane key", () => {
    expect(clash("expand", "n", {})).toMatch(/would hide/);
  });

  test("4: two actions both at their defaults may overlap", () => {
    expect(clash("pane_a", "q", {}, defs)).toBeNull();
    expect(clash("pane_b", "q", {}, defs)).toBeNull();
    expect(clash("pane_a", "x", {}, defs)).toBeNull(); // x is commands' and tasks', not files'
    expect(clash("pane_a", "t", {}, defs)).toMatch(/already files_touched/);
  });

  test("5: fixed keys cannot be assigned, fixed actions cannot change", () => {
    for (const key of [
      "Escape",
      "Tab",
      "Home",
      "End",
      "PageUp",
      "PageDown",
      "Ctrl+c",
      "Ctrl+q",
      "Cmd+q",
      "Cmd+w",
      "Alt+ArrowLeft",
      "ArrowUp",
      "Shift+ArrowDown",
    ]) {
      expect(isFixedKey(key)).toBe(true);
      expect(clash("catch_up", key, {})).toMatch(/kept for the board/);
    }
    expect(clash("back", "q", {})).toMatch(/cannot be changed/);
    expect(isFixedKey("z")).toBe(false);
  });

  test("a changed key frees its old one", () => {
    const changes = { zoom: "Z" };
    expect(clash("catch_up", "z", changes)).toBeNull();
    expect(clash("catch_up", "Z", changes)).toMatch(/already zoom/);
  });
});

test("current keys, hints, what is stored", () => {
  expect(current("zoom", {})).toBe("z");
  expect(current("zoom", { zoom: "Z" })).toBe("Z");
  expect(hint("focus_left", {})).toBe("Alt+←");
  expect(
    changesToStore({ zoom: "z", catch_up: "j", back: "q", nope: "x" }),
  ).toEqual({ catch_up: "j" });
});

test("key names from keyboard events and the action they trigger", () => {
  expect(keyName({ key: "z" })).toBe("z");
  expect(keyName({ key: "Y", shiftKey: true })).toBe("Y");
  expect(keyName({ key: "n", ctrlKey: true })).toBe("Ctrl+n");
  expect(keyName({ key: "ArrowLeft", altKey: true })).toBe("Alt+ArrowLeft");
  // a Spanish Mac keyboard types [ as Option+` and ] as Option++: the character, not a chord
  expect(keyName({ key: "[", altKey: true })).toBe("[");
  expect(keyName({ key: "]", altKey: true, shiftKey: true })).toBe("]");
  expect(keyName({ key: "ArrowLeft", altKey: true, ctrlKey: true })).toBe(
    "Ctrl+Alt+ArrowLeft",
  );
  expect(keyName({ key: "[", altKey: true, ctrlKey: true })).toBe("Ctrl+Alt+[");
  expect(keyName({ key: "Enter" })).toBe("Enter");
  // Shift belongs to a letter's chord with Ctrl or Cmd (find_prev, 9.9b), not to a capital
  expect(keyName({ key: "G", ctrlKey: true, shiftKey: true })).toBe(
    "Ctrl+Shift+g",
  );
  expect(keyName({ key: "g", ctrlKey: true })).toBe("Ctrl+g");
  expect(keyName({ key: "+", metaKey: true, shiftKey: true })).toBe("Cmd++");
  expect(actionFor("Ctrl+g", {}, "commands")).toBe("find_next");
  expect(actionFor("Ctrl+Shift+g", {}, "messages")).toBe("find_prev");
  expect(actionFor("Ctrl+g", {}, "notes")).toBeNull();
  expect(actionFor("t", {}, "files")).toBe("files_touched");
  expect(actionFor("t", {}, "commands")).toBeNull();
  expect(actionFor("z", {}, "files")).toBe("zoom");
  expect(actionFor("Enter", {}, null)).toBe("expand");
});

test("a key change saved under the old id follow applies to catch_up (owner's note 25)", () => {
  expect(migrateKeys({ follow: "g", zoom: "x" })).toEqual({
    catch_up: "g",
    zoom: "x",
  });
  // one saved under the new id already wins
  expect(migrateKeys({ follow: "g", catch_up: "h" })).toEqual({
    catch_up: "h",
  });
  expect(migrateKeys({})).toEqual({});
});
