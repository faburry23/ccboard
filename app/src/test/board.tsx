// Shared by pane tests: the recorded frames in a fake transport, one pane on the board.
import { act, cleanup, render } from "@testing-library/react";

import frames from "../../../tests/fixtures/frames/mixed.json";
import { foundText } from "../lib/find";
import { useNotice } from "../lib/notice";
import { Shell } from "../shell/Shell";
import { resetBoard } from "../store/store";
import type { ServerFrame } from "../store/types";
import { resetUi, useUi } from "../store/ui";
import { attach } from "../transport/connect";
import { FakeTransport } from "../transport/fake";
import "../panes";

export const TILE = { w: 300, h: 150 };
export const FULL = { w: 1000, h: 700 };

/** One pane filling the board, fed with the recorded frames of mixed.jsonl and `more`. */
export function showPane(
  view: string,
  size: { w: number; h: number },
  more: ServerFrame[] = [],
): FakeTransport {
  const t = new FakeTransport([...(frames as ServerFrame[]), ...more]);
  attach(t);
  t.connect();
  useUi.setState({ tree: { view }, focused: "" });
  render(<Shell sizes={{ "": size }} />);
  return t;
}

export function reset(): void {
  cleanup();
  useNotice.setState(null, true);
  resetBoard();
  resetUi();
}

/** The text of every element matching a selector. */
export const texts = (selector: string): string[] =>
  Array.from(document.querySelectorAll(selector)).map(
    (e) => e.textContent ?? "",
  );

/** With `needle` as the pane's filter: what the filter box counts, and the words it
 * would say for the marks drawn (9.9b "the counter agrees with what is visible"). */
export function counted(needle: string): { box: string; marks: string } {
  act(() => useUi.setState({ filters: { "": needle }, filterOpen: "" }));
  const marks = document.querySelectorAll(".pane mark.match").length;
  return {
    box:
      document.querySelector('[aria-label="matches"]')?.textContent ?? "none",
    marks: foundText({ index: -1, total: marks }),
  };
}
