import { expect, test } from "vitest";

import { liveSubscribe } from "./live";

test("a browser tab follows the server's folder; the desktop window the newest session", () => {
  const at = (href: string) => ({ href }) as Location;
  expect(liveSubscribe(at("http://127.0.0.1:5/"))).toEqual({
    type: "subscribe",
    sub: "main",
    project: null,
    history: "all",
  });
  expect(liveSubscribe(at("http://127.0.0.1:5/?follow=any"))).toMatchObject({
    any: true,
  });
});
