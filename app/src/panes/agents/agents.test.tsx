import { fireEvent } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import agents from "../../../../tests/fixtures/frames/agents.json";
import { useBoard } from "../../store/store";
import type { ServerFrame } from "../../store/types";
import { FULL, reset, showPane } from "../../test/board";
import type { Call } from "../commands/data";
import { agentsOf } from ".";

afterEach(reset);

test("both agent calls, one running; the counters; first and last lines; click selects (phase 9.4a)", () => {
  showPane("agents", FULL, agents as ServerFrame[]);
  const blocks = document.querySelectorAll("[data-agent]");
  expect(blocks.length).toBe(2);
  expect(blocks[0].textContent).toContain("✓ done Review the parser");
  expect(blocks[0].textContent).toContain("The parser has two bugs:");
  expect(blocks[0].textContent).toContain("Nothing else found.");
  expect(blocks[0].textContent).not.toContain("it drops the last token");
  expect(blocks[1].textContent).toContain("◐ running Check the tests");
  expect(document.querySelector(".pane-counters")?.textContent).toBe(
    "1 running · 1 done",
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
