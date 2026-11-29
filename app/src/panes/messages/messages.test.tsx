import { act } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import { paneAction } from "../../shell/Shell";
import { useUi } from "../../store/ui";
import { FULL, TILE, reset, showPane, texts } from "../../test/board";

afterEach(reset);

test("tile: the last prompt, the last answer and the unread count", () => {
  const t = showPane("messages", TILE);
  expect(document.querySelector(".prompt-line")?.textContent).toBe(
    "› also update the README",
  );
  expect(document.querySelector(".answer-lines")?.textContent).toBe(
    "Login expired · Please run /login",
  );
  expect(document.querySelector(".unread")).toBeNull(); // a focused pane is being looked at
  act(() => useUi.setState({ focused: "elsewhere" }));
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
          seq: 500,
          text: "README **updated**.\nline 2\nline 3\nline 4",
          final: true,
        },
      ],
    }),
  );
  expect(document.querySelector(".answer-lines")?.textContent).toBe(
    "README **updated**.\nline 2\nline 3",
  );
  expect(document.querySelector(".unread")?.textContent).toBe("● 1 unread");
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
