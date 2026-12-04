import { fireEvent } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import web from "../../../../tests/fixtures/frames/web.json";
import { useBoard } from "../../store/store";
import type { ServerFrame } from "../../store/types";
import { FULL, TILE, counted, reset, showPane, texts } from "../../test/board";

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

test("the counter counts the marks: the query and the results listed (PAN-6)", () => {
  const hit = (i: number): [string, string] => [
    i === 0 || i === 6 ? `zork result ${i}` : `result ${i}`,
    `https://zork.example/${i}`,
  ];
  showPane("web", FULL, [
    {
      type: "state",
      sub: "main",
      slice: "web",
      delta: {
        op: "upsert",
        key: "toolu_zork",
        value: {
          call_id: "toolu_zork",
          tool: "WebSearch",
          turn: 9,
          seq: 900,
          target: "zork query",
          host: null,
          status: "ok",
          duration_ms: 10,
          code: null,
          bytes: null,
          // seven results: five listed until the entry opens
          hits: Array.from({ length: 7 }, (_, i) => hit(i)),
        },
      },
    } as ServerFrame,
  ]);
  let c = counted("zork");
  expect(c.box).toBe("2 matches");
  expect(c.box).toBe(c.marks);
  fireEvent.doubleClick(document.querySelector('[data-call="toolu_zork"]')!);
  c = counted("zork");
  expect(c.box).toBe("3 matches");
  expect(c.box).toBe(c.marks);
});

test("only http(s) addresses from the log are links; others are plain text (PAN-12)", () => {
  const entry = (id: string, extra: Record<string, unknown>): ServerFrame =>
    ({
      type: "state",
      sub: "main",
      slice: "web",
      delta: {
        op: "upsert",
        key: id,
        value: {
          call_id: id,
          turn: 9,
          seq: 900,
          host: null,
          status: "ok",
          duration_ms: 10,
          code: null,
          bytes: null,
          hits: [],
          ...extra,
        },
      },
    }) as ServerFrame;
  showPane("web", FULL, [
    entry("toolu_f", { tool: "WebFetch", target: "javascript:alert(1)" }),
    entry("toolu_s", {
      tool: "WebSearch",
      target: "a query",
      hits: [
        ["bad result", "javascript:alert(2)"],
        ["good result", "https://example.com/a"],
      ],
    }),
  ]);
  const hrefs = Array.from(document.querySelectorAll(".pane a")).map((a) =>
    a.getAttribute("href"),
  );
  expect(hrefs).toEqual(["https://example.com/a"]);
  expect(
    document.querySelector('[data-call="toolu_f"]')?.textContent,
  ).toContain("javascript:alert(1)");
  expect(
    document.querySelector('[data-call="toolu_s"]')?.textContent,
  ).toContain("bad result");
});
