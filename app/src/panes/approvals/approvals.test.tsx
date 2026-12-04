import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import { Shell } from "../../shell/Shell";
import { BoardContext } from "../../shell/context";
import { useBoard } from "../../store/store";
import type { ClientFrame } from "../../store/types";
import { useUi } from "../../store/ui";
import { FULL, reset } from "../../test/board";
import "..";
import { allowBlock } from ".";

afterEach(reset);

const ROWS = [
  {
    rule: "Bash(npm test:*)",
    example: "npm test -- --watch=false",
    count: 7,
    last: 1_764_000_000,
  },
  { rule: "Bash(git status:*)", example: "git status", count: 2, last: 0 },
];

function board() {
  const sent: ClientFrame[] = [];
  const copied: string[] = [];
  useBoard.setState({ connection: "open" });
  useUi.setState({ tree: { view: "approvals" }, focused: "" });
  render(
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f),
        copy: (t) => void copied.push(t),
        history: async () => [],
      }}
    >
      <Shell sizes={{ "": FULL }} />
    </BoardContext.Provider>,
  );
  return { sent, copied };
}

test("asks the server, shows the rules most often first; y copies a rule, Y the block", () => {
  const { sent, copied } = board();
  expect(sent.filter((f) => f.type === "approvals")).toEqual([
    { type: "approvals", sub: "main", days: 30 },
  ]);
  act(() => useBoard.setState({ approvals: ROWS }));
  const rows = document.querySelectorAll("[data-rule]");
  expect(Array.from(rows).map((r) => r.getAttribute("data-rule"))).toEqual([
    "Bash(npm test:*)",
    "Bash(git status:*)",
  ]);
  expect(rows[0].textContent).toContain("7×");
  expect(screen.getByText(/Only sessions ccboard was watching/)).toBeTruthy();
  act(() => void fireEvent.keyDown(window, { key: "y" }));
  expect(copied.pop()).toBe("Bash(npm test:*)");
  fireEvent.click(rows[1]);
  act(() => void fireEvent.keyDown(window, { key: "y" }));
  expect(copied.pop()).toBe("Bash(git status:*)");
  act(() => void fireEvent.keyDown(window, { key: "Y" }));
  expect(copied.pop()).toBe(allowBlock(ROWS));
  expect(JSON.parse(`{${allowBlock(ROWS)}}`)).toEqual({
    permissions: { allow: ["Bash(npm test:*)", "Bash(git status:*)"] },
  });
});

test("asks again at most once every 5 s when an answer comes", async () => {
  const { sent } = board();
  const asks = () => sent.filter((f) => f.type === "approvals").length;
  expect(asks()).toBe(1);
  act(() =>
    useBoard.setState((s) => ({
      slices: { ...s.slices, questions: { open: [], answered: [] } },
    })),
  );
  expect(asks()).toBe(1); // not before 5 s
});

test("a re-ask waiting when the connection drops is not sent; the note names the keys (PAN-18)", () => {
  vi.useFakeTimers();
  try {
    // a rebound key, as the settings bring it (the Shell applies them on mount)
    useBoard.setState({ settings: { keys: { copy: "u" } } });
    const { sent } = board();
    const asks = () => sent.filter((f) => f.type === "approvals").length;
    expect(asks()).toBe(1);
    // an answer changes the questions: a re-ask waits its 5 s
    act(() =>
      useBoard.setState((s) => ({
        slices: { ...s.slices, questions: { open: [], answered: [] } },
      })),
    );
    act(() => useBoard.setState({ connection: "closed" }));
    act(() => void vi.advanceTimersByTime(6000));
    expect(asks()).toBe(1); // the waiting one went with the connection
    expect(document.querySelector(".approvals-note")?.textContent).toContain(
      "u copies the rule",
    );
  } finally {
    vi.useRealTimers();
  }
});
