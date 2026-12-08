// The pane menu (ctrl+p) and close pane (ctrl+w), as the reference has them
// (additions.md 6): add a pane on a side, change a pane's view, move it, close it, zoom,
// save, load and reset layouts.
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import frames from "../../../tests/fixtures/frames/mixed.json";
import { PRESETS, leaves } from "../layout/tree";
import { useNotice } from "../lib/notice";
import { useBoard } from "../store/store";
import type { ClientFrame, ServerFrame } from "../store/types";
import { useUi } from "../store/ui";
import { reset } from "../test/board";
import { attach } from "../transport/connect";
import { FakeTransport } from "../transport/fake";
import { BoardContext } from "./context";
import { Shell } from "./Shell";

afterEach(reset);

function board() {
  const sent: ClientFrame[] = [];
  const t = new FakeTransport(frames as ServerFrame[]);
  attach(t);
  t.connect();
  useUi.setState({ tree: PRESETS.two, focused: "f" }); // commands | diffs
  render(
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f),
        copy: () => {},
        history: async () => [],
      }}
    >
      <Shell />
    </BoardContext.Provider>,
  );
  return { t, sent };
}
const key = (k: string, extra: object = {}) =>
  act(() => void fireEvent.keyDown(window, { key: k, ...extra }));
const menu = () => screen.queryByRole("dialog", { name: "Pane menu" });
const views = () => leaves(useUi.getState().tree).map((l) => l.leaf.view);
// inside the menu (a pane's own title can have the same text)
const pick = (label: string) =>
  act(() => void fireEvent.click(within(menu()!).getByText(label)));
const typed = (text: string) =>
  fireEvent.change(screen.getByLabelText("menu filter"), {
    target: { value: text },
  });
const enter = () =>
  act(
    () =>
      void fireEvent.keyDown(document.activeElement ?? window, {
        key: "Enter",
      }),
  );

test("ctrl+p opens the menu; add a pane on a side, then change its view", () => {
  board();
  key("p", { ctrlKey: true });
  expect(menu()).toBeTruthy();
  // the first step lists the actions with their keys
  expect(screen.getByText("Close pane").nextSibling?.textContent).toBe(
    "remove the focused pane (Ctrl+w)",
  );
  typed("add");
  enter(); // the highlighted action
  pick("down");
  // the second step starts with an empty filter; Enter takes the highlighted item
  expect(screen.getAllByRole("option").length).toBeGreaterThan(5);
  typed("tod");
  expect(screen.getByRole("option").textContent).toContain("To-dos");
  enter();
  expect(menu()).toBeNull();
  expect(views()).toEqual(["commands", "todos", "diffs"]);
  expect(useUi.getState().focused).toBe("fs"); // the new pane has the focus
  key("p", { ctrlKey: true });
  pick("Change pane to…");
  expect(within(menu()!).queryByText("To-dos")).toBeNull(); // not the view it shows
  pick("Messages");
  expect(views()).toEqual(["commands", "messages", "diffs"]);
  expect(useUi.getState().focused).toBe("fs");
});

test("move swaps with the neighbour, or says there is none", () => {
  board();
  key("p", { ctrlKey: true });
  pick("Move pane…");
  pick("left");
  expect(useNotice.getState()?.text).toBe("no pane left of this one");
  expect(menu()).toBeTruthy(); // still open: pick another direction
  pick("right");
  expect(views()).toEqual(["diffs", "commands"]);
  expect(useUi.getState().focused).toBe("s"); // the pane went right
});

test("ctrl+w closes the focused pane; the last pane stays; Escape closes the menu", () => {
  board();
  key("w", { ctrlKey: true });
  expect(views()).toEqual(["diffs"]);
  key("w", { ctrlKey: true });
  expect(views()).toEqual(["diffs"]);
  expect(useNotice.getState()?.text).toContain("the last pane stays");
  key("p", { ctrlKey: true });
  pick("Add pane…");
  // Escape in the filter box goes back one step; from the first step it closes
  const esc = () =>
    act(
      () => void fireEvent.keyDown(document.activeElement!, { key: "Escape" }),
    );
  esc();
  expect(screen.getByText("Add pane…")).toBeTruthy();
  esc();
  expect(menu()).toBeNull();
  // Escape anywhere else closes it too
  key("p", { ctrlKey: true });
  key("Escape");
  expect(menu()).toBeNull();
});

test("save, load and reset layouts through the server", () => {
  const { t, sent } = board();
  key("p", { ctrlKey: true });
  expect(sent.filter((f) => f.type === "layouts_list")).toHaveLength(1);
  pick("Save layout as…");
  fireEvent.change(screen.getByLabelText("layout name"), {
    target: { value: "my work/day" },
  });
  enter();
  expect(sent.pop()).toEqual({
    type: "layout_put",
    name: "my-work-day",
    tree: PRESETS.two,
  });
  expect(useUi.getState().layoutName).toBe("my-work-day");
  expect(useNotice.getState()?.text).toBe("layout saved as my-work-day");
  // loading lists the saved names first, then the presets
  act(() => t.push({ type: "layouts", names: ["my-work-day"] }));
  key("p", { ctrlKey: true });
  pick("Load layout…");
  expect(
    screen.getAllByRole("option").map((o) => o.firstChild?.textContent),
  ).toEqual([
    "my-work-day",
    "one",
    "two",
    "four",
    "eight",
    "twelve",
    "default",
  ]);
  pick("my-work-day");
  expect(sent.pop()).toEqual({ type: "layout_get", name: "my-work-day" });
  act(() =>
    t.push({ type: "layout", name: "my-work-day", tree: PRESETS.four }),
  );
  expect(views()).toEqual(["commands", "diffs", "messages", "todos"]);
  expect(useUi.getState().layoutName).toBe("my-work-day");
  // a preset needs no server
  key("p", { ctrlKey: true });
  pick("Load layout…");
  pick("one");
  expect(views()).toEqual(["commands"]);
  key("p", { ctrlKey: true });
  pick("Reset layout");
  expect(useUi.getState().tree).toEqual(PRESETS.default);
  expect(useBoard.getState().layouts).toEqual(["my-work-day"]);
});

test("a right-click on a pane's title opens the menu for that pane (additions 9.4)", () => {
  board();
  const title = document.querySelector('.leaf[data-path="s"] .pane-title')!;
  let ev!: MouseEvent;
  act(() => {
    ev = new MouseEvent("contextmenu", { bubbles: true, cancelable: true });
    title.dispatchEvent(ev);
  });
  expect(ev.defaultPrevented).toBe(true); // no browser menu
  expect(menu()).toBeTruthy();
  expect(useUi.getState().focused).toBe("s");
  pick("Change pane to…");
  pick("Messages");
  expect(views()).toEqual(["commands", "messages"]);
});

test("views are listed by their title, and every built-in one says what it is (review B.16)", async () => {
  const { PANES } = await import("../panes/registry");
  const { VIEW_HELP } = await import("./PaneMenu");
  const builtIn = Object.entries(PANES).filter(
    ([, p]) => !(p as { user?: boolean }).user,
  );
  expect(builtIn.length).toBeGreaterThan(20);
  for (const [id] of builtIn) expect(VIEW_HELP[id], id).toBeTruthy();
  board();
  key("p", { ctrlKey: true });
  pick("Change pane to…");
  typed("snake"); // the id finds it too
  const option = screen.getByRole("option");
  expect(option.textContent).toContain("Snake");
});

test("a pane turned off is not offered: the Web page pane (2026-12-08)", () => {
  board();
  key("p", { ctrlKey: true });
  pick("Change pane to…");
  typed("web page");
  expect(screen.queryAllByRole("option").map((o) => o.textContent)).not.toEqual(
    expect.arrayContaining([expect.stringContaining("Web page")]),
  );
});

test("saving over an existing layout asks twice (found 2026-12-01)", () => {
  const { t, sent } = board();
  act(() => t.push({ type: "layouts", names: ["New"] }));
  key("p", { ctrlKey: true });
  pick("Save layout as…");
  fireEvent.change(screen.getByLabelText("layout name"), {
    target: { value: "New" },
  });
  expect(screen.getByRole("alert").textContent).toContain(
    "a layout named New exists",
  );
  enter();
  expect(sent.some((f) => f.type === "layout_put")).toBe(false); // not yet
  expect(screen.getByRole("alert").textContent).toContain(
    "Enter again replaces",
  );
  enter();
  expect(sent.pop()).toMatchObject({ type: "layout_put", name: "New" });
  // a preset's name is taken too; a new name saves at once
  key("p", { ctrlKey: true });
  pick("Save layout as…");
  fireEvent.change(screen.getByLabelText("layout name"), {
    target: { value: "four" },
  });
  expect(screen.getByRole("alert")).toBeTruthy();
  fireEvent.change(screen.getByLabelText("layout name"), {
    target: { value: "fresh" },
  });
  expect(screen.queryByRole("alert")).toBeNull();
  enter();
  expect(sent.pop()).toMatchObject({ type: "layout_put", name: "fresh" });
});

test("the menu bar opens the pane menu at Save layout as… and at Load layout…", async () => {
  const { runHashAction } = await import("./Shell");
  board();
  act(() => runHashAction({ kind: "menu", step: "name" }, () => {}));
  expect(menu()).toBeTruthy();
  expect(screen.getByLabelText("layout name")).toBeTruthy();
  key("Escape");
  key("Escape");
  act(() => runHashAction({ kind: "menu", step: "layout" }, () => {}));
  expect(screen.getByPlaceholderText(/Load a layout/)).toBeTruthy();
});
