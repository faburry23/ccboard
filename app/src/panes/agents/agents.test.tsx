import { act, fireEvent, render, waitFor } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import agents from "../../../../tests/fixtures/frames/agents.json";
import { BoardContext } from "../../shell/context";
import { Shell, paneAction } from "../../shell/Shell";
import { entries } from "../../store/slices";
import { useBoard } from "../../store/store";
import type { ServerFrame } from "../../store/types";
import { useUi } from "../../store/ui";
import { attach } from "../../transport/connect";
import { FakeTransport } from "../../transport/fake";
import { FULL, reset, showPane } from "../../test/board";
import type { Call } from "../commands/data";
import type { Task } from "../tasks";
import { agentsOf } from ".";

afterEach(reset);

test("the agent calls, two running; the counters; first and last lines; click selects (phase 9.4a)", () => {
  showPane("agents", FULL, agents as ServerFrame[]);
  const blocks = document.querySelectorAll("[data-agent]");
  expect(blocks.length).toBe(5);
  expect(blocks[0].textContent).toContain("✓ done Review the parser");
  expect(blocks[0].textContent).toContain("The parser has two bugs:");
  expect(blocks[0].textContent).toContain("Nothing else found.");
  expect(blocks[0].textContent).not.toContain("it drops the last token");
  expect(blocks[1].textContent).toContain("◐ running Check the tests");
  expect(document.querySelector(".pane-counters")?.textContent).toBe(
    "2 running · 2 done",
  );
  fireEvent.click(blocks[1]);
  expect(useBoard.getState().selection).toMatchObject({
    turn: 1,
    call: "toolu_agent2",
  });
});

test("subagent calls are counted under the agent that was running", () => {
  const call = (id: string, seq: number, extra: Partial<Call>): Call => ({
    id,
    turn: 1,
    seq,
    name: "Bash",
    summary: "",
    status: "ok",
    output_head: [],
    output_tail: [],
    output_lines: 0,
    output_bytes: 0,
    sidechain: false,
    ...extra,
  });
  const list = agentsOf([
    call("a1", 2, { name: "Agent", result_seq: 10 }),
    call("s1", 3, { sidechain: true }),
    call("s2", 5, { sidechain: true }),
    call("a2", 11, { name: "Task", status: "error", result_seq: 12 }),
    call("s3", 20, { sidechain: true }),
  ]);
  expect(list.map((a) => [a.call.id, a.state, a.inside])).toEqual([
    ["a1", "done", 2],
    ["a2", "failed", 0],
  ]);
});

test("a background agent runs until its notification, and fails when it says so (review LEAD-1)", () => {
  // the fixture's two background agents: launched (the call's result came at once), then
  // one notification says completed, the other failed
  showPane("agents", FULL, agents as ServerFrame[]);
  const blocks = document.querySelectorAll("[data-agent]");
  expect(blocks[2].textContent).toContain("✓ done Survey the docs");
  expect(blocks[3].textContent).toContain("✗ failed Benchmark the build");
  // launched in the background without run_in_background, no notification yet: still
  // running though its call has a result (owner's note 4)
  expect(blocks[4].textContent).toContain("◐ running Scan the logs");
  // before the notifications: both running, though their calls have results
  const launched = entries<Call>(useBoard.getState().slices.calls ?? null);
  const task = (id: string): Task => ({
    task_id: id,
    kind: "Agent",
    label: "",
    command: "",
    output_path: null,
    moved: false,
    started: null,
    turn: 1,
    seq: 1,
    end_seq: null,
    end_turn: null,
    status: "running",
    ended: null,
    summary: "",
    exit_code: null,
    events: 0,
    last_event: "",
  });
  const list = agentsOf(launched, [
    task("toolu_agent3"),
    task("toolu_agent4"),
    task("toolu_agent5"),
  ]);
  expect(list.map((a) => [a.call.id, a.call.status, a.state])).toEqual([
    ["toolu_agent1", "ok", "done"],
    ["toolu_agent2", "running", "running"],
    ["toolu_agent3", "ok", "running"],
    ["toolu_agent4", "ok", "running"],
    ["toolu_agent5", "ok", "running"],
  ]);
});

test("Enter on an agent shows its whole report, read from the log when old (PAN-10)", async () => {
  const asked: number[] = [];
  const report = Array.from({ length: 60 }, (_, i) => `finding ${i + 1}`).join(
    "\n",
  );
  const t = new FakeTransport(agents as ServerFrame[]);
  attach(t);
  t.connect();
  useUi.setState({ tree: { view: "agents" }, focused: "" });
  render(
    <BoardContext.Provider
      value={{
        send: () => {},
        copy: () => {},
        history: async (turn) => {
          asked.push(turn);
          return [
            {
              kind: "ToolResult",
              turn: 7,
              seq: 701,
              tool_use_id: "toolu_long",
              content: report,
            },
          ];
        },
      }}
    >
      <Shell sizes={{ "": FULL }} />
    </BoardContext.Provider>,
  );
  // the newest agent, with a 60-line report the board keeps 8 lines of
  act(() =>
    t.push({
      type: "state",
      sub: "main",
      slice: "calls",
      delta: {
        op: "upsert",
        key: "toolu_long",
        value: {
          id: "toolu_long",
          turn: 7,
          seq: 700,
          name: "Agent",
          summary: "Agent · Audit everything",
          status: "ok",
          output_head: ["finding 1", "finding 2", "finding 3"],
          output_tail: [56, 57, 58, 59, 60].map((n) => `finding ${n}`),
          output_lines: 60,
          output_bytes: 600,
          sidechain: false,
          result_seq: 701,
        },
      },
    } as ServerFrame),
  );
  act(() => paneAction("expand", ""));
  const block = () => document.querySelector('[data-agent="toolu_long"]')!;
  expect(block().textContent).toContain("52 lines not loaded");
  await waitFor(() => expect(block().textContent).toContain("finding 30"));
  expect(asked).toEqual([7]);
});
