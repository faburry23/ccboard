import { afterEach, expect, test } from "vitest";

import type { ServerFrame } from "../../store/types";
import { FULL, TILE, reset, showPane, texts } from "../../test/board";

afterEach(reset);

// the context slice's shape (crates/core/src/state/context.rs)
const loaded: ServerFrame = {
  type: "state",
  sub: "main",
  slice: "context",
  delta: {
    op: "set",
    value: {
      model: "Opus 5.5",
      model_id: "claude-opus-5-5",
      mode: "normal",
      permission: "auto",
      mcp: ["github", "linear"],
      skills: ["pdf", "docx"],
      skills_used: ["pdf"],
      instructions: [
        "/Users/dev/demo/CLAUDE.md",
        "/Users/dev/.claude/CLAUDE.md",
      ],
      agents: ["Explore"],
      environment: ["platform: darwin"],
      secrets: 2,
    },
  },
};

test("tile: mode from the recorded frames; model, MCP and skills when loaded", () => {
  showPane("context", TILE);
  expect(document.querySelector(".context-tile")?.textContent).toContain(
    "model ? · mode normal · permissions default",
  );
  reset();
  showPane("context", TILE, [loaded]);
  expect(texts(".context-tile > div")).toEqual([
    "model Opus 5.5 (claude-opus-5-5) · mode normal · permissions auto",
    "2 MCP servers · 2 skills",
    "used: pdf",
  ]);
});

test("full: every section, home as ~, secrets and unknown shapes", () => {
  showPane("context", FULL, [loaded]);
  const sections = Array.from(document.querySelectorAll(".ctx-section")).map(
    (s) => [
      s.querySelector("strong")?.textContent,
      Array.from(s.querySelectorAll(".ctx-row")).map((r) => r.textContent),
    ],
  );
  expect(sections).toEqual([
    ["MCP servers", ["github", "linear"]],
    [
      "instructions loaded (CLAUDE.md, memory)",
      ["~/demo/CLAUDE.md", "~/.claude/CLAUDE.md"],
    ],
    ["skills used", ["pdf"]],
    ["skills available (2)", ["pdf", "docx"]],
    ["agents", ["Explore"]],
    [
      "environment",
      [
        "platform: darwin",
        "secrets in this log: 2 (errors pane; export with redaction)",
        "parser: 3 unknown shapes (see the errors pane)",
      ],
    ],
  ]);
  expect(
    document.querySelector(".context-full .status-input")?.textContent,
  ).toBe("auto");
});
