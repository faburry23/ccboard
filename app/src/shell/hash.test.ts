import { afterEach, expect, test } from "vitest";

import { PRESETS } from "../layout/tree";
import { useBoard } from "../store/store";
import type { ClientFrame } from "../store/types";
import { resetUi, useUi } from "../store/ui";
import list from "./menu-actions.json";
import { parseHash } from "./hash";
import { runHashAction } from "./Shell";

afterEach(() => resetUi());

test("every hash the menu bar sends is one the board accepts (PLAN 9.1)", () => {
  // the same list is checked by app/src-tauri/src/menu.rs: every menu item is in it
  for (const h of list.hashes) expect(parseHash(h), h).not.toBeNull();
});

test("the grammar: screens, keys, layouts, theme, density; anything else is ignored", () => {
  expect(parseHash("#sessions")).toEqual({
    kind: "screen",
    screen: "sessions",
  });
  expect(parseHash("#screen/help/keys")).toEqual({
    kind: "screen",
    screen: "help",
    section: "keys",
  });
  expect(parseHash("#key/zoom")).toEqual({ kind: "key", id: "zoom" });
  expect(parseHash("#menu/save_layout")).toEqual({
    kind: "menu",
    step: "name",
  });
  expect(parseHash("#menu/load_layout")).toEqual({
    kind: "menu",
    step: "layout",
  });
  expect(parseHash("#layout/four")).toEqual({ kind: "layout", preset: "four" });
  for (const bad of [
    "",
    "#",
    "#nope",
    "#screen/nope",
    "#screen/settings/x",
    "#key/expand", // an entries key, not the board's
    "#key/nope",
    "#layout/nope",
    // an object's own keys only: these broke the board (review BRD-14)
    "#layout/constructor",
    "#layout/toString",
    "#layout/__proto__",
    "#theme/pink",
    "#density/huge",
    "#key/zoom/x",
    "#menu/nope",
    "#menu/save_layout/x",
  ])
    expect(parseHash(bad), bad).toBeNull();
});

test("the actions do what their keys do", () => {
  const sent: ClientFrame[] = [];
  const send = (f: ClientFrame) => void sent.push(f);
  runHashAction({ kind: "screen", screen: "export" }, send);
  expect(useUi.getState().screen).toBe("export");
  runHashAction({ kind: "key", id: "pane_menu" }, send);
  expect(useUi.getState().menu).toBe(true);
  runHashAction({ kind: "layout", preset: "four" }, send);
  expect(useUi.getState().tree).toEqual(PRESETS.four);
  runHashAction({ kind: "theme", value: "dark" }, send);
  expect(useUi.getState().theme).toBe("dark");
  expect(useBoard.getState().settings.theme).toBe("dark");
  expect(sent).toContainEqual({
    type: "settings_put",
    values: { theme: "dark" },
  });
});
