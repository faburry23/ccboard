import { act } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { FULL, TILE, reset, showPane } from "../../test/board";
import type { ServerFrame } from "../../store/types";

afterEach(reset);

const open: ServerFrame = {
  type: "state",
  sub: "main",
  slice: "questions",
  snapshot: {
    open: [
      {
        call_id: "q1",
        turn: 3,
        questions: [
          {
            question: "Which runner?",
            header: "Runner",
            options: [
              { label: "pytest", description: "the usual" },
              { label: "unittest" },
            ],
          },
        ],
      },
    ],
    answered: [["Which shell?", "zsh"]],
    risks: {},
  },
};

test("tile: nothing waiting, then the first question and its option count", () => {
  const t = showPane("questions", TILE);
  expect(document.querySelector(".pane-body")?.textContent).toBe(
    "Nothing waiting",
  );
  act(() => t.push(open));
  expect(document.querySelector(".pane-body")?.textContent).toBe(
    "Which runner?2 options",
  );
});

test("full: the options, the last answers, and the permission prompt with its risk", () => {
  const t = showPane("questions", FULL, [open]);
  const body = document.querySelector(".pane-body")?.textContent ?? "";
  expect(body).toContain("Runner Which runner?");
  expect(body).toContain("pytest — the usual");
  expect(body).toContain("Which shell? → zsh");
  act(() => {
    t.push({
      type: "status",
      sub: "main",
      state: "needs_approval",
      detail: "permission prompt",
      since: null,
      doing: "$ git push --force",
    });
    t.push({
      type: "state",
      sub: "main",
      slice: "questions",
      delta: {
        op: "set",
        value: {
          open: [],
          answered: [],
          risks: {
            c: {
              text: "force-push rewrites the remote's history",
              detail: "git-push-force",
              level: "danger",
            },
          },
        },
      },
    });
  });
  const now = document.querySelector(".pane-body")?.textContent ?? "";
  expect(now).toContain("Claude needs your approval · permission prompt");
  expect(now).toContain("$ git push --force");
  expect(now).toContain("☠ DANGER · force-push");
});

test("a question answered twice is listed twice, with no repeated key (PAN-19)", () => {
  const warned = vi.spyOn(console, "error").mockImplementation(() => {});
  showPane("questions", FULL, [
    {
      type: "state",
      sub: "main",
      slice: "questions",
      delta: {
        op: "set",
        value: {
          open: [],
          answered: [
            ["Which shell?", "zsh"],
            ["Which shell?", "fish"],
          ],
          risks: {},
        },
      },
    } as ServerFrame,
  ]);
  expect(
    document.querySelector('[data-block="answers"]')?.textContent,
  ).toContain("fish");
  const repeated = warned.mock.calls.some((c) =>
    String(c[0]).includes("same key"),
  );
  warned.mockRestore();
  expect(repeated).toBe(false);
});
