import { act } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import frames from "../../../tests/fixtures/frames/mixed.json";
import { useBoard } from "../store/store";
import type { ClientFrame, ServerFrame } from "../store/types";
import { FULL, reset, showPane } from "../test/board";
import { openHit } from "./Search";

afterEach(reset);

const session = (frames as ServerFrame[]).find((f) => f.type === "session")!;

test("a hit in the session on the board lands on its turn after the replay starts (BRD-6)", () => {
  const t = showPane("turns", FULL);
  expect(useBoard.getState().session?.id).toBe("mixed");
  const sent: ClientFrame[] = [];
  act(() =>
    openHit(
      {
        started: null,
        session_id: "mixed",
        project: null,
        turn: 2,
        kind: "prompt",
        line: "",
      },
      (f) => void sent.push(f),
    ),
  );
  expect(sent.map((f) => f.type)).toEqual(["replay"]);
  // nothing selected yet: the replay's own session frame has not come
  expect(useBoard.getState().selection).toBeNull();
  // it comes switched (the sub followed the live session), which clears the selection
  act(() => t.push({ ...session, switched: true } as ServerFrame));
  expect(useBoard.getState().selection?.turn).toBe(2);
});
