import { act } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import { paneAction } from "../../shell/Shell";
import type { BoardEvent, ServerFrame } from "../../store/types";
import { FULL, TILE, counted, reset, showPane, texts } from "../../test/board";
import { rows } from ".";

afterEach(reset);

test("at tile size: the full view; n toggles notes (additions 9.1)", () => {
  showPane("messages", TILE);
  expect(document.querySelector(".pane")?.getAttribute("data-mode")).toBe(
    "full",
  );
  expect(texts(".message.you .who")[0].split(" turn")[0]).toBe("You");
  expect(texts(".message.note .md")).toEqual([]);
  act(() => paneAction("notes_toggle", ""));
  expect(texts(".message.note .md")).toContain("Let me fix the greeting.");
});

test("full: prompts and answers as Markdown, notes on n, no raw HTML", () => {
  const t = showPane("messages", FULL);
  expect(
    texts(".message.you .who, .message.claude .who").map(
      (w) => w.split(" turn")[0],
    ),
  ).toEqual([
    "You",
    "Claude",
    "You",
    "Claude",
    "You (sent while Claude was working)",
  ]);
  // slash commands with their output, notices, the compaction; no turn durations
  expect(texts(".message.slash")).toEqual(["› /model opusSet model to Opus"]);
  expect(texts(".message.notice")).toContain("Request interrupted by user");
  expect(
    texts(".message.notice").some((t) =>
      t.startsWith("background task: Background command"),
    ),
  ).toBe(true);
  expect(texts(".message.notice")).toContain("compaction summary written");
  expect(texts(".message.notice")).not.toContain("10500");
  expect(texts(".message.compaction")).toEqual([
    "── conversation compacted (auto) ──",
  ]);
  expect(document.querySelector('[data-seq="31"]')?.textContent).toContain(
    "[1 image(s)]",
  );
  act(() => paneAction("notes_toggle", ""));
  expect(texts(".message.note .md")).toContain("Let me fix the greeting.");
  act(() =>
    t.push({
      type: "events",
      sub: "main",
      replay: false,
      history: false,
      events: [
        {
          kind: "AssistantText",
          turn: 3,
          seq: 501,
          text: "**bold** <script>alert(1)</script>",
          final: true,
        },
      ],
    }),
  );
  const last = document.querySelector('[data-seq="501"] .md');
  expect(last?.querySelector("strong")?.textContent).toBe("bold");
  expect(last?.querySelector("script")).toBeNull();
});

test("full: a long prompt collapses to 12 lines; Enter expands it", () => {
  const long = Array.from({ length: 20 }, (_, i) => `line ${i + 1}`).join(
    "\n\n",
  );
  showPane("messages", FULL, [
    {
      type: "events",
      sub: "main",
      replay: false,
      history: false,
      events: [
        {
          kind: "UserPrompt",
          turn: 4,
          seq: 600,
          text: long,
          queued: false,
          images: 0,
        },
      ],
    },
  ]);
  const prompt = () => document.querySelector('[data-seq="600"]')!.textContent!;
  expect(prompt()).toContain("line 6");
  expect(prompt()).not.toContain("line 7");
  expect(prompt()).toContain("more lines · Enter to expand");
  act(() => paneAction("expand", ""));
  expect(prompt()).toContain("line 20");
});

test("a first page that left older events out says so (9.7b)", () => {
  const t = showPane("messages", FULL);
  expect(document.body.textContent).not.toContain("older entries not shown");
  act(() =>
    t.push({
      type: "snapshot",
      sub: "main",
      events: [],
      more: false,
      tail_seq: 45,
      before: 120,
    }),
  );
  expect(document.body.textContent).toContain("older entries not shown");
});

test("the counter counts the marks: the text Markdown draws, not its syntax (PAN-6)", () => {
  showPane("messages", FULL, [
    {
      type: "events",
      sub: "main",
      replay: false,
      history: false,
      events: [
        {
          kind: "AssistantText",
          turn: 9,
          seq: 901,
          // a link's address is not drawn; "zo**rk**" draws "zork" in two text nodes
          text: "**zork** and [a link](https://zork.example) and zo**rk**",
          final: true,
        },
      ],
    } as ServerFrame,
  ]);
  const c = counted("zork");
  expect(c.box).toBe("1 match");
  expect(c.box).toBe(c.marks);
});

test("only http and https links are drawn as links; others are their text (PAN-28)", () => {
  // react-markdown drops `javascript:` already; mailto: and a relative address got through,
  // and a browser tab would follow them (the web pane draws http(s) only, PAN-12)
  showPane("messages", FULL, [
    {
      type: "events",
      sub: "main",
      replay: false,
      history: false,
      events: [
        {
          kind: "AssistantText",
          turn: 9,
          seq: 901,
          text: "[web](https://zork.example) [mail](mailto:a@zork.example) [here](/api/x) [js](javascript:alert(1))",
          final: true,
        },
      ],
    } as ServerFrame,
  ]);
  const row = document.querySelector('[data-seq="901"]')!;
  expect(
    Array.from(row.querySelectorAll("a")).map((a) => a.getAttribute("href")),
  ).toEqual(["https://zork.example"]);
  expect(row.textContent).toContain("web mail here js");
});

test("two text blocks of one log line are two rows with their own keys (PAN-19)", () => {
  const block = (text: string) =>
    ({
      kind: "AssistantText",
      turn: 2,
      seq: 50,
      text,
      final: true,
    }) as BoardEvent;
  const r = rows([block("first"), block("second")], false);
  expect(r.map((x) => x.key)).toEqual(["answer:50", "answer:50:1"]);
});

test("a server tool is a notice with its name (owner's note 5)", () => {
  const notice = {
    kind: "Notice",
    turn: 1,
    seq: 7,
    notice_kind: "server_tool",
    text: "advisor",
  } as BoardEvent;
  expect(rows([notice], false).map((r) => r.text)).toEqual([
    "used advisor (runs on the API's side)",
  ]);
});
