import { fireEvent } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import web from "../../../../tests/fixtures/frames/web.json";
import { useBoard } from "../../store/store";
import type { ServerFrame } from "../../store/types";
import { FULL, TILE, reset, showPane, texts } from "../../test/board";

afterEach(reset);

test("at tile size: the full view, the fetch with its link; the count", () => {
  showPane("web", TILE, web as ServerFrame[]);
  expect(document.querySelector(".pane")?.getAttribute("data-mode")).toBe(
    "full",
  );
  expect(
    document
      .querySelector('[data-call="toolu_fetch1"] a')
      ?.getAttribute("href"),
  ).toBe("https://example.com/docs/start");
  expect(document.querySelector(".pane-counters")?.textContent).toBe("2");
});

test("full: fetches with links, searches with results; click selects", () => {
  showPane("web", FULL, web as ServerFrame[]);
  const fetch = document.querySelector('[data-call="toolu_fetch1"]')!;
  expect(fetch.querySelector("a")?.getAttribute("href")).toBe(
    "https://example.com/docs/start",
  );
  const search = document.querySelector('[data-call="toolu_search1"]')!;
  expect(search.textContent).toContain(
    "search “tauri multi webview” 2 results · 1.4s",
  );
  expect(texts('[data-call="toolu_search1"] .web-hit')).toEqual([
    "· Multiwebview guide",
    "· Issue 42",
  ]);
  fireEvent.click(search);
  expect(useBoard.getState().selection).toMatchObject({
    turn: 1,
    call: "toolu_search1",
  });
});
