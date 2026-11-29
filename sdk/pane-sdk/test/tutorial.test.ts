// The tutorial in docs/USER_PANES.md: its files are these, word for word, and they run.
import { readFileSync } from "node:fs";
import { fileURLToPath } from "node:url";
import { expect, test } from "vitest";

import { fakeBoard, tick } from "./fake";
// @ts-expect-error the tutorial is plain JavaScript
import { perTurn, start } from "./tutorial/main.js";

const here = (p: string) => fileURLToPath(new URL(p, import.meta.url));

test("the tutorial in docs/USER_PANES.md is these files", () => {
  const doc = readFileSync(here("../../../docs/USER_PANES.md"), "utf8");
  for (const f of ["manifest.json", "index.html", "main.js"]) {
    const text = readFileSync(here(`./tutorial/${f}`), "utf8").trim();
    expect(doc.includes(text), `${f} is in the tutorial as it is here`).toBe(true);
  }
  const lines = ["manifest.json", "index.html", "main.js"]
    .map((f) => readFileSync(here(`./tutorial/${f}`), "utf8").split("\n").length)
    .reduce((a, b) => a + b, 0);
  expect(lines).toBeLessThan(100);
});

test("the letter counter counts, draws both sizes, and a click selects a turn", async () => {
  const board = fakeBoard();
  const root = document.createElement("div");
  const started = start(root, board.channel);
  board.init({
    events: [
      { kind: "AssistantText", turn: 1, seq: 1, text: "A banana" },
      { kind: "UserPrompt", turn: 2, seq: 2, text: "aaaa" },
      { kind: "AssistantText", turn: 2, seq: 3, text: "ok" },
    ],
  });
  await started;
  expect(perTurn([{ kind: "AssistantText", turn: 5, text: "aa" }])).toEqual([[5, 2]]);
  expect(Array.from(root.querySelectorAll(".row")).map((r) => r.textContent)).toEqual([
    "turn 14",
    "turn 20",
  ]);
  (root.querySelector(".row") as HTMLElement).click();
  expect(board.sent.at(-1)).toEqual({ ccboard: 1, type: "select", sel: { turn: 1 } });
  board.say({ type: "events", events: [{ kind: "AssistantText", turn: 3, seq: 4, text: "a" }] });
  board.say({ type: "props", props: { mode: "tile" } });
  await tick();
  expect(root.textContent).toBe('5 × "a"');
});
