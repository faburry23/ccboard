import { expect, test } from "vitest";

import { liveSubscribe } from "./live";

test("a browser tab follows the server's folder; the desktop window the newest session", () => {
  const at = (href: string) => ({ href }) as Location;
  expect(liveSubscribe(null, at("http://127.0.0.1:5/"))).toEqual({
    type: "subscribe",
    sub: "main",
    project: null,
    history: "all",
  });
  expect(
    liveSubscribe(null, at("http://127.0.0.1:5/?follow=any")),
  ).toMatchObject({
    any: true,
  });
});

test("a locked window goes back to its session, wherever it follows (FLW-4d)", () => {
  const at = (href: string) => ({ href }) as Location;
  for (const href of ["http://127.0.0.1:5/", "http://127.0.0.1:5/?follow=any"])
    expect(liveSubscribe("s1", at(href))).toEqual({
      type: "subscribe",
      sub: "main",
      project: null,
      session: "s1",
      history: "all",
    });
});
