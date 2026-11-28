import { render, screen } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import App from "./App";
import frames from "../../tests/fixtures/frames/mixed.json";
import { resetBoard } from "./store/store";
import type { ServerFrame } from "./store/types";
import { attach } from "./transport/connect";
import { FakeTransport } from "./transport/fake";

afterEach(resetBoard);

test("the page shows the status and the event count from the frames", async () => {
  const t = new FakeTransport(frames as ServerFrame[]);
  attach(t);
  t.connect();
  t.push({
    type: "status",
    sub: "main",
    state: "working",
    detail: null,
    since: null,
    doing: "$ make",
  });
  render(<App />);
  expect(screen.getByTestId("status").textContent).toBe("working · $ make");
  expect(screen.getByTestId("events").textContent).toMatch(/^\d+ events$/);
  expect(screen.getByTestId("session").textContent).toBe("Fix greeting");
});
