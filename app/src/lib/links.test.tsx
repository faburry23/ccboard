// Links in the desktop app go to the system browser through the server (`shell` frame);
// in a browser tab they open a new tab as usual.
import { fireEvent, render } from "@testing-library/react";
import { afterEach, expect, test } from "vitest";

import type { ClientFrame } from "../store/types";
import { inApp } from "../transport/live";
import { linkProps } from "./links";

afterEach(() => window.history.replaceState(null, "", "/"));

function link() {
  const sent: ClientFrame[] = [];
  const api = {
    send: (f: ClientFrame) => void sent.push(f),
    copy: () => {},
    history: async () => [],
  };
  const { container } = render(
    <a
      href="https://example.com/a"
      {...linkProps(api, "https://example.com/a")}
    >
      a
    </a>,
  );
  const a = container.querySelector("a")!;
  return { a, sent };
}

test("in a browser tab a link opens a new tab", () => {
  const { a, sent } = link();
  expect(inApp()).toBe(false);
  expect(a.getAttribute("target")).toBe("_blank");
  expect(fireEvent.click(a)).toBe(true); // not prevented
  expect(sent).toEqual([]);
});

test("in the app a click asks the server to open the system browser", () => {
  window.history.replaceState(null, "", "/?app=1&follow=any");
  const { a, sent } = link();
  expect(fireEvent.click(a)).toBe(false); // prevented
  expect(sent).toEqual([
    {
      type: "shell",
      action: "open_url",
      args: { url: "https://example.com/a" },
    },
  ]);
});
