import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import panesPage from "../../../docs/help/20-panes.md?raw";
import { DEFAULT_KEYS } from "../lib/keys";
import { PANES } from "../panes/registry";
import { useUi } from "../store/ui";
import { reset } from "../test/board";
import "../panes";
import { sections } from "./Help";
import { Shell } from "./Shell";

afterEach(() => {
  reset();
  window.history.replaceState(null, "", "/");
});

const key = (k: string, extra: object = {}) =>
  act(() => void fireEvent.keyDown(window, { key: k, ...extra }));
const help = () => screen.queryByRole("dialog", { name: "Help" });

test("? opens the help screen, Escape closes it", () => {
  render(<Shell />);
  key("?");
  expect(help()).toBeTruthy();
  expect(screen.getByRole("heading", { name: "Getting started" })).toBeTruthy();
  key("Escape");
  expect(help()).toBeNull();
});

test("#screen/help opens it too (the desktop app's Help menu)", () => {
  window.history.replaceState(null, "", "/#screen/help");
  render(<Shell />);
  expect(help()).toBeTruthy();
  expect(window.location.hash).toBe(""); // cleared after
});

test("every pane in the registry has its section in the panes page", () => {
  const headings = panesPage
    .split("\n")
    .filter((l: string) => l.startsWith("## "));
  const ids = Object.keys(PANES);
  expect(ids.length).toBeGreaterThan(20);
  for (const id of ids)
    expect(
      headings.some((h: string) => h.includes(`(\`${id}\`)`)),
      id,
    ).toBe(true);
});

test("the keys table lists every key with its current binding", () => {
  useUi.setState({ screen: "help" });
  render(<Shell />);
  const rows = Array.from(document.querySelectorAll("[data-key]")).map((r) =>
    r.getAttribute("data-key"),
  );
  for (const d of DEFAULT_KEYS) expect(rows, d.id).toContain(d.id);
  const zoomRow = () =>
    document.querySelector('[data-key="zoom"] kbd')?.textContent;
  expect(zoomRow()).toBe("z");
  act(() => useUi.setState({ keys: { zoom: "m" } }));
  expect(zoomRow()).toBe("m");
});

test("{key:zoom} in the text shows the key as it is now", () => {
  useUi.setState({ screen: "help" });
  render(<Shell />);
  const zoomSection = () =>
    document.querySelector('[data-section="zoom"]')?.querySelector("kbd")
      ?.textContent;
  expect(zoomSection()).toBe("z");
  act(() => useUi.setState({ keys: { zoom: "m" } }));
  expect(zoomSection()).toBe("m");
});

test("the filter hides the sections without the text", () => {
  useUi.setState({ screen: "help" });
  render(<Shell />);
  const shown = () =>
    Array.from(document.querySelectorAll("[data-section]")).map((s) =>
      s.getAttribute("data-section"),
    );
  const all = shown().length;
  expect(all).toBe(sections().length);
  fireEvent.change(screen.getByLabelText("help filter"), {
    target: { value: "webhook" },
  });
  expect(shown().length).toBeGreaterThan(0);
  expect(shown().length).toBeLessThan(all);
  expect(shown()).toContain("a-webhook");
  expect(shown()).not.toContain("zoom");
});

test("pages come in the order of their numbers", () => {
  const pages = [...new Set(sections().map((s) => s.page))];
  expect(pages[0]).toBe("10-start.md");
  expect(pages[pages.length - 1]).toBe("90-troubleshooting.md");
});
