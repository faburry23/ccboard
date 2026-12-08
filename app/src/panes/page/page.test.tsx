import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterAll, afterEach, beforeAll, expect, test, vi } from "vitest";

import { BoardContext } from "../../shell/context";
import { Shell } from "../../shell/Shell";
import { useBoard } from "../../store/store";
import type { ClientFrame } from "../../store/types";
import { useUi } from "../../store/ui";
import { FULL, TILE, reset } from "../../test/board";
import "..";
import { register } from "../registry";
import registered, { PAGE_PANE, pageUrl, pagePane } from ".";

// the pane is turned off (2026-12-08): its own tests run on the real one, so it does not
// rot while off; the stand-in is tested at the end of the file
beforeAll(() => register(pagePane));
afterAll(() => register(registered));

afterEach(() => {
  reset();
  vi.useRealTimers();
  window.history.replaceState(null, "", "/");
});

function board(size = FULL, args: Record<string, unknown> = {}) {
  const sent: ClientFrame[] = [];
  useBoard.setState({ connection: "open" });
  useUi.setState({ tree: { view: "page", args }, focused: "" });
  render(
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f),
        copy: () => {},
        history: async () => [],
      }}
    >
      <Shell sizes={{ "": size }} />
    </BoardContext.Provider>,
  );
  return sent;
}
const pages = (sent: ClientFrame[]) =>
  sent
    .filter((f) => f.type === "shell" && f.action === "page")
    .map((f) => (f.args as { op: string }).op);
const type = (text: string) => {
  const box = screen.getByLabelText("address");
  fireEvent.change(box, { target: { value: text } });
  fireEvent.submit(box.closest("form")!);
};

test("addresses: https added, only http and https, never the board itself", () => {
  expect(pageUrl("example.com/docs", "http://127.0.0.1:5")).toBe(
    "https://example.com/docs",
  );
  expect(pageUrl("http://localhost:3000/", "http://127.0.0.1:5")).toBe(
    "http://localhost:3000/",
  );
  expect(pageUrl("javascript:alert(1)", "http://127.0.0.1:5")).toBeNull();
  expect(pageUrl("file:///etc/passwd", "http://127.0.0.1:5")).toBeNull();
  expect(
    pageUrl("http://127.0.0.1:5/?token=x", "http://127.0.0.1:5"),
  ).toBeNull();
  expect(pageUrl("  ", "http://127.0.0.1:5")).toBeNull();
});

test("a YouTube embed address becomes its watch page (review B.15d)", () => {
  const o = "http://127.0.0.1:5";
  expect(pageUrl("https://www.youtube.com/embed/dQw4w9WgXcQ", o)).toBe(
    "https://www.youtube.com/watch?v=dQw4w9WgXcQ",
  );
  expect(pageUrl("youtube.com/embed/a_b-1?start=42", o)).toBe(
    "https://www.youtube.com/watch?v=a_b-1&t=42s",
  );
  expect(pageUrl("https://www.youtube-nocookie.com/embed/x1", o)).toBe(
    "https://www.youtube.com/watch?v=x1",
  );
  // others are left alone
  expect(pageUrl("https://www.youtube.com/watch?v=x1", o)).toBe(
    "https://www.youtube.com/watch?v=x1",
  );
  expect(pageUrl("https://example.com/embed/x1", o)).toBe(
    "https://example.com/embed/x1",
  );
});

test("browser tab: a sandboxed iframe, kept in the layout; back; unloaded when hidden", () => {
  board();
  type("www.youtube.com/embed/abc");
  const frame = () => document.querySelector(".page-slot iframe");
  expect(frame()?.getAttribute("src")).toBe(
    "https://www.youtube.com/watch?v=abc",
  );
  expect(frame()?.getAttribute("sandbox")).not.toContain("top-navigation");
  expect(useUi.getState().tree).toEqual({
    view: "page",
    args: { url: "https://www.youtube.com/watch?v=abc" },
  });
  type("example.com");
  expect(frame()?.getAttribute("src")).toBe("https://example.com/");
  act(() => void fireEvent.click(screen.getByLabelText("back")));
  expect(frame()?.getAttribute("src")).toBe(
    "https://www.youtube.com/watch?v=abc",
  );
  type("javascript:alert(1)");
  expect(screen.getByText(/not an http or https address/)).toBeTruthy();
  act(() => useUi.setState({ windowVisible: false }));
  expect(frame()).toBeNull(); // hidden: the page is gone, its memory with it
});

test("a small pane shows the address and loads nothing", () => {
  board(TILE, { url: "https://example.com/" });
  expect(document.querySelector(".page-tile")?.textContent).toContain(
    "example.com",
  );
  expect(document.querySelector("iframe")).toBeNull();
});

test("desktop app: the app's webview is shown over the pane, hidden under the menu, closed when hidden", () => {
  window.history.replaceState(null, "", "/?app=1");
  const sent = board(FULL, { url: "https://example.com/" });
  expect(document.querySelector("iframe")).toBeNull();
  const show = sent.find(
    (f) => f.action === "page" && (f.args as { op: string }).op === "show",
  );
  expect(show?.args).toMatchObject({ url: "https://example.com/" });
  act(() => useUi.setState({ menu: true }));
  expect(pages(sent).slice(-1)[0]).toBe("hide");
  act(() => useUi.setState({ menu: false }));
  expect(pages(sent).slice(-1)[0]).toBe("show");
  act(() => void fireEvent.click(screen.getByLabelText("reload")));
  expect(pages(sent).slice(-1)[0]).toBe("reload");
  act(() => useUi.setState({ windowVisible: false }));
  expect(pages(sent).slice(-1)[0]).toBe("close");
});

test("the bar's zoom button zooms and focuses the leaf, and goes back (review B.15a)", () => {
  board(FULL, { url: "https://example.com/" });
  act(() => useUi.setState({ focused: "elsewhere" }));
  const zoom = screen.getByLabelText("zoom");
  act(() => {
    fireEvent.mouseDown(zoom);
    fireEvent.click(zoom);
  });
  expect(useUi.getState().zoomed).toBe("");
  expect(useUi.getState().focused).toBe("");
  act(() => void fireEvent.click(screen.getByLabelText("every pane")));
  expect(useUi.getState().zoomed).toBeNull();
});

test("✕ closes the page and empties the address (review B.15b)", () => {
  window.history.replaceState(null, "", "/?app=1");
  const sent = board(FULL, { url: "https://example.com/" });
  expect(pages(sent).slice(-1)[0]).toBe("show");
  act(() => void fireEvent.click(screen.getByLabelText("close page")));
  expect(pages(sent).slice(-1)[0]).toBe("close");
  const box = screen.getByLabelText("address") as HTMLInputElement;
  expect(box.value).toBe("");
  expect(document.activeElement).toBe(box);
  const args = (useUi.getState().tree as { args: Record<string, unknown> })
    .args;
  expect(args.url).toBeUndefined();
});

test("in the app, a switch to the tile and back keeps the page loaded (review B.15c)", () => {
  window.history.replaceState(null, "", "/?app=1");
  // the deferred close (a 0 ms timer) and the per-frame show: fake timers run them
  // on demand, no waiting on the clock
  vi.useFakeTimers({
    toFake: [
      "setTimeout",
      "clearTimeout",
      "requestAnimationFrame",
      "cancelAnimationFrame",
    ],
  });
  const settle = () => act(() => void vi.runAllTimers());
  const sent: ClientFrame[] = [];
  useBoard.setState({ connection: "open" });
  useUi.setState({
    tree: { view: "page", args: { url: "https://example.com/" } },
    focused: "",
  });
  const at = (size: { w: number; h: number }) => (
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f),
        copy: () => {},
        history: async () => [],
      }}
    >
      <Shell sizes={{ "": size }} />
    </BoardContext.Provider>
  );
  const { rerender } = render(at(FULL));
  const ids = () =>
    new Set(
      sent
        .filter((f) => f.type === "shell" && f.action === "page")
        .map((f) => (f.args as { id: string }).id),
    );
  expect(pages(sent)).toContain("show");
  rerender(at(TILE));
  rerender(at(FULL));
  rerender(at(TILE));
  settle();
  expect(pages(sent)).not.toContain("close");
  expect(pages(sent).slice(-1)[0]).toBe("hide");
  expect(ids().size).toBe(1); // one webview all along
  // resize callbacks in a burst: no new show when nothing moved
  const shows = pages(sent).filter((o) => o === "show").length;
  rerender(at(FULL));
  const after = pages(sent).filter((o) => o === "show").length;
  for (let i = 0; i < 10; i++) window.dispatchEvent(new Event("resize"));
  settle();
  expect(pages(sent).filter((o) => o === "show").length).toBe(after);
  expect(after).toBe(shows + 1);
  // gone from the board: closed
  act(() => useUi.setState({ tree: { view: "cost", args: {} } }));
  settle();
  expect(pages(sent).slice(-1)[0]).toBe("close");
});

test("turned off: a saved leaf shows the notice, loads no page and asks for no webview (2026-12-08)", () => {
  expect(PAGE_PANE).toBe(false);
  register(registered);
  try {
    window.history.replaceState(null, "", "/?app=1");
    const sent = board(FULL, { url: "https://example.com", page: "p1" });
    expect(screen.getByText(/The Web page pane is turned off/)).toBeTruthy();
    expect(document.querySelector("iframe")).toBeNull();
    expect(pages(sent)).toEqual([]);
  } finally {
    register(pagePane);
  }
});
