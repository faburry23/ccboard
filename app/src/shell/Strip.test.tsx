import { act, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import frames from "../../../tests/fixtures/frames/mixed.json";
import { BoardContext } from "./context";
import { type Hit, openHit } from "./Search";
import { Shell } from "./Shell";
import type { ClientFrame, ServerFrame } from "../store/types";
import { useBoard } from "../store/store";
import { useUi } from "../store/ui";
import { attach } from "../transport/connect";
import { FakeTransport } from "../transport/fake";
import { reset } from "../test/board";
import "../panes/index";

afterEach(() => {
  reset();
  vi.useRealTimers();
});

/** A fixed "now": a test never reads the clock. */
const NOW = 1_800_000_000_000;

function board() {
  const t = new FakeTransport(frames as ServerFrame[]);
  attach(t);
  t.connect();
  useUi.setState({ tree: { view: "commands" }, focused: "" });
  const sent: ClientFrame[] = [];
  render(
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f),
        copy: () => {},
        history: async () => [],
      }}
    >
      <Shell sizes={{ "": { w: 900, h: 600 } }} />
    </BoardContext.Provider>,
  );
  return { t, sent };
}

const live = (sessions: unknown[]): ServerFrame =>
  ({ type: "live", sessions }) as ServerFrame;

test("one running session: no rows; several: one row each, a click follows it (3.2)", () => {
  vi.useFakeTimers({
    now: NOW,
    toFake: ["Date", "setInterval", "clearInterval"],
  });
  const { t, sent } = board();
  act(() =>
    t.push(live([{ id: "mixed", cwd: "/Users/dev/demo", state: "your_turn" }])),
  );
  expect(screen.queryByLabelText("running sessions")).toBeNull();
  act(() =>
    t.push(
      live([
        {
          id: "other",
          cwd: "/Users/dev/api",
          state: "working",
          since: NOW - 65_000,
        },
        { id: "mixed", cwd: "/Users/dev/demo", state: "your_turn" },
      ]),
    ),
  );
  const rows = Array.from(document.querySelectorAll(".strip-row"));
  expect(rows.map((r) => r.getAttribute("data-session"))).toEqual([
    "other",
    "mixed",
  ]);
  expect(rows[0].textContent).toBe("◐ WORKING · 1m05s · api");
  expect(rows[1].textContent).toBe("✓ YOUR TURN · demo · on the board");
  expect(rows[1].className).toContain("current");
  // the one on the board: nothing; another: the board follows it
  fireEvent.click(rows[1]);
  expect(sent.filter((f) => f.type === "subscribe")).toEqual([]);
  fireEvent.click(rows[0]);
  expect(sent.filter((f) => f.type === "subscribe")).toEqual([
    {
      type: "subscribe",
      sub: "main",
      project: null,
      session: "other",
      history: "all",
    },
  ]);
  // a pick does not lock (owner, 2026-12-09); the sessions end: their tabs stay, ended
  // (owner's note 24), and the window stays
  expect(useBoard.getState().pinned).toBeNull();
  act(() => t.push(live([])));
  expect(
    Array.from(document.querySelectorAll(".strip-row.ended")).map((r) =>
      r.getAttribute("data-session"),
    ),
  ).toEqual(["other", "mixed"]);
  expect(sent.filter((f) => f.type === "subscribe").length).toBe(1);
});

test("a row for one running session that is not the one on the board (FLW-4)", () => {
  const { t } = board();
  act(() =>
    t.push(live([{ id: "other", cwd: "/Users/dev/api", state: "working" }])),
  );
  const rows = Array.from(document.querySelectorAll(".strip-row"));
  expect(rows.map((r) => r.getAttribute("data-session"))).toEqual(["other"]);
});

const settings = (values: Record<string, unknown>): ServerFrame =>
  ({ type: "settings", values }) as ServerFrame;
const puts = (sent: ClientFrame[]) =>
  sent.filter((f) => f.type === "settings_put").map((f) => f.values);
const subs = (sent: ClientFrame[]) =>
  sent.filter((f) => f.type === "subscribe");

test("📌 pins and unpins in place: saved, kept when its session ends, never a move (owner, 2026-12-09)", () => {
  const { t, sent } = board();
  act(() => t.push(two));
  const pin = () => document.querySelector(".strip-lock")!;
  expect(pin().getAttribute("aria-pressed")).toBe("false");
  fireEvent.click(pin());
  expect(useBoard.getState().pinned).toBe("mixed");
  expect(pin().getAttribute("aria-pressed")).toBe("true");
  expect(puts(sent)).toEqual([{ "follow.pin": "mixed" }]);
  // its session ends: the pin stays, and so does the window
  act(() =>
    t.push(live([{ id: "other", cwd: "/Users/dev/api", state: "working" }])),
  );
  expect(useBoard.getState().pinned).toBe("mixed");
  fireEvent.click(pin());
  expect(useBoard.getState().pinned).toBeNull();
  expect(puts(sent)).toEqual([
    { "follow.pin": "mixed" },
    { "follow.pin": null },
  ]);
  expect(subs(sent)).toEqual([]);
});

test("a tab shows its session; the pin stays where it is (owner, 2026-12-09)", () => {
  const { t, sent } = board();
  act(() => t.push(two));
  fireEvent.click(document.querySelector(".strip-lock")!); // pin "mixed"
  fireEvent.click(document.querySelector('.strip-row[data-session="other"]')!);
  expect(subs(sent).pop()).toMatchObject({ session: "other" });
  expect(useBoard.getState().pinned).toBe("mixed");
  expect(puts(sent)).toEqual([
    { "follow.pin": "mixed" },
    { "follow.last": "other" },
  ]);
});

for (const order of ["settings first", "the running sessions first"] as const)
  test(`at start, the pinned session is followed while it runs, pinned (${order}, owner 2026-12-09)`, () => {
    const { t, sent } = board();
    const frames = [
      settings({ "follow.last": "mixed", "follow.pin": "other" }),
      two,
    ];
    if (order !== "settings first") frames.reverse();
    for (const f of frames) act(() => t.push(f));
    expect(subs(sent)).toEqual([
      {
        type: "subscribe",
        sub: "main",
        project: null,
        session: "other",
        history: "all",
      },
    ]);
    expect(useBoard.getState().pinned).toBe("other");
  });

test("at start, the session last shown is followed when nothing is pinned (owner, 2026-12-09)", () => {
  const { t, sent } = board();
  act(() => t.push(settings({ "follow.last": "other" })));
  act(() => t.push(two));
  expect(subs(sent).pop()).toMatchObject({ session: "other" });
  expect(useBoard.getState().pinned).toBeNull();
});

test("at start, a pin whose session does not run is forgotten (owner, 2026-12-09)", () => {
  const { t, sent } = board();
  act(() => t.push(settings({ "follow.pin": "gone" })));
  // nothing listed yet: kept until a list says it does not run
  expect(puts(sent)).toEqual([]);
  act(() => t.push(two));
  // forgotten; the board follows the hub's pick by its id (owner's note 33)
  expect(puts(sent)).toEqual([
    { "follow.pin": null },
    { "follow.last": "mixed" },
  ]);
  expect(useBoard.getState().settings).toEqual({ "follow.last": "mixed" });
  expect(subs(sent)).toEqual([
    {
      type: "subscribe",
      sub: "main",
      project: null,
      session: "mixed",
      history: "all",
    },
  ]);
  expect(useBoard.getState().pinned).toBeNull();
});

test("a saved pin does not end a replay (owner, 2026-12-09)", () => {
  const { t, sent } = board();
  act(() =>
    useBoard.setState({ replaying: { session: "archived1", speed: 1 } }),
  );
  act(() => t.push(settings({ "follow.pin": "other" })));
  act(() => t.push(two));
  expect(subs(sent)).toEqual([]);
  expect(useBoard.getState().replaying).not.toBeNull();
});

test("follow newest (F, the menu's item) follows the running session started last and unpins, never the hub's pick (owner, 2026-12-09)", () => {
  const { t, sent } = board();
  act(() =>
    t.push(
      live([
        { ...api1, started: NOW - 100 },
        { ...demo, started: NOW - 5000 },
        { ...web1, started: NOW - 10 },
      ]),
    ),
  );
  fireEvent.click(document.querySelector(".strip-lock")!); // pinned on "mixed"
  act(() => void fireEvent.keyDown(window, { key: "F" }));
  expect(useBoard.getState().pinned).toBeNull();
  expect(subs(sent)).toEqual([
    {
      type: "subscribe",
      sub: "main",
      project: null,
      session: "web1",
      history: "all",
    },
  ]);
  expect(puts(sent).pop()).toEqual({ "follow.last": "web1" });
});

const two = live([
  { id: "other", cwd: "/Users/dev/api", state: "working" },
  { id: "mixed", cwd: "/Users/dev/demo", state: "your_turn" },
]);

test("a reconnect forgets the running sessions until the server lists them (BRD-12)", () => {
  const { t } = board();
  act(() => t.push(two));
  expect(document.querySelectorAll(".strip-row").length).toBe(2);
  // the server comes back with nothing running: it sends no `live` at all
  // through the transport, as the app reconnects: closed, then open
  act(() => t.close());
  act(() => t.connect());
  expect(useBoard.getState().live).toEqual([]);
  expect(document.querySelectorAll(".strip-row").length).toBe(0);
});

const archived = {
  id: "archived1",
  started: "2026-11-24T10:00:01Z",
  last_update: null,
  project: "/Users/dev/old",
  title: "An old session",
  turns: 2,
  cost: 0,
  size: 1024,
};

for (const from of ["search", "sessions"] as const) {
  test(`a replay opened from ${from} is not ended when a session pinned before it ends (BRD-28)`, () => {
    const { t, sent } = board();
    act(() => t.push(two));
    fireEvent.click(
      document.querySelector('.strip-row[data-session="other"]')!,
    );
    if (from === "search") {
      const hit: Hit = {
        started: archived.started,
        session_id: archived.id,
        project: archived.project,
        turn: 1,
        kind: "prompt",
        line: "x",
      };
      act(() => openHit(hit, (f) => void sent.push(f)));
    } else {
      act(() => void fireEvent.keyDown(window, { key: "s" }));
      act(() => t.push({ type: "sessions", rows: [archived] } as ServerFrame));
      fireEvent.click(document.querySelector('[data-session="archived1"]')!);
    }
    // back to live returns to the session shown when the replay opened (owner,
    // 2026-12-09); here "mixed", "other"'s session frame not having come
    expect(useBoard.getState().returnTo).toBe("mixed");
    const before = sent.length;
    // the session pinned before the replay ends: nothing to do with the replay
    act(() =>
      t.push(
        live([{ id: "mixed", cwd: "/Users/dev/demo", state: "your_turn" }]),
      ),
    );
    expect(useBoard.getState().replaying).toMatchObject({
      session: "archived1",
    });
    expect(sent.slice(before).filter((f) => f.type === "subscribe")).toEqual(
      [],
    );
  });
}

const sessionFrame = (id: string, cwd: string): ServerFrame =>
  ({
    type: "session",
    sub: "main",
    session: { id, path: `${id}.jsonl`, cwd, project: cwd, title: id },
    meta: { turns: 1 },
    switched: true,
  }) as ServerFrame;

test("back to live returns to the session shown before the replay, the pin kept (owner, 2026-12-09)", () => {
  const { t, sent } = board();
  act(() => t.push(two));
  act(() =>
    useBoard.setState({
      pinned: "other",
      returnTo: "other",
      replaying: { session: "archived1", speed: 1 },
    }),
  );
  fireEvent.click(screen.getByText("back to live"));
  expect(useBoard.getState()).toMatchObject({
    pinned: "other",
    replaying: null,
    returnTo: null,
  });
  expect(subs(sent).pop()).toEqual({
    type: "subscribe",
    sub: "main",
    project: null,
    session: "other",
    history: "all",
  });
});

test("back to live with nothing to return to follows the newest running session, not the hub's pick (owner, 2026-12-09)", () => {
  const { t, sent } = board();
  act(() =>
    t.push(
      live([
        { ...demo, started: NOW - 5000 },
        { ...api1, started: NOW - 10 },
      ]),
    ),
  );
  act(() =>
    useBoard.setState({ replaying: { session: "archived1", speed: 1 } }),
  );
  fireEvent.click(screen.getByText("back to live"));
  expect(subs(sent)).toEqual([
    {
      type: "subscribe",
      sub: "main",
      project: null,
      session: "api1",
      history: "all",
    },
  ]);
});

test("note 13: a session picked in Sessions, it ends during a replay, back to live stays on it (FLW-4)", () => {
  const { t, sent } = board();
  act(() => t.push(two));
  // picked in Sessions: followed live
  act(() => void fireEvent.keyDown(window, { key: "s" }));
  act(() =>
    t.push({
      type: "sessions",
      rows: [{ ...archived, id: "other" }, archived],
    } as ServerFrame),
  );
  fireEvent.click(screen.getByText("Follow"));
  act(() => t.push(sessionFrame("other", "/Users/dev/api")));
  // a replay of another, and meanwhile that session ends
  act(() => void fireEvent.keyDown(window, { key: "s" }));
  act(() => t.push({ type: "sessions", rows: [archived] } as ServerFrame));
  fireEvent.click(document.querySelector('tr[data-session="archived1"]')!);
  act(() => t.push(sessionFrame("archived1", "/Users/dev/old")));
  act(() =>
    t.push(live([{ id: "mixed", cwd: "/Users/dev/demo", state: "your_turn" }])),
  );
  fireEvent.click(screen.getByText("back to live"));
  expect(subs(sent).pop()).toMatchObject({ session: "other" });
  act(() => t.push(sessionFrame("other", "/Users/dev/api")));
  expect(useBoard.getState().session?.id).toBe("other");
  // the banner says it ended and offers the one running
  expect(banner()?.textContent).toBe("This session ended · go to demo · stay");
});

test("a row clicked during a replay ends the replay (BRD-12)", () => {
  const { t, sent } = board();
  act(() => t.push(two));
  act(() => useBoard.setState({ replaying: { session: "mixed", speed: 1 } }));
  fireEvent.click(document.querySelector('.strip-row[data-session="other"]')!);
  expect(useBoard.getState().replaying).toBeNull();
  expect(subs(sent).pop()).toMatchObject({ session: "other" });
});

const banner = () => document.querySelector(".strip-ended");

test("the pinned session on the board ends: the pin stays and the banner asks (FLW-4b, owner 2026-12-09)", () => {
  const { t, sent } = board();
  act(() => t.push(two));
  act(() => useBoard.setState({ pinned: "mixed" }));
  act(() =>
    t.push(
      live([
        {
          id: "old",
          cwd: "/Users/dev/old",
          state: "your_turn",
          since: NOW - 9000,
        },
        {
          id: "other",
          cwd: "/Users/dev/api",
          state: "working",
          since: NOW - 10,
        },
      ]),
    ),
  );
  expect(useBoard.getState().pinned).toBe("mixed");
  // the one most recently active is offered
  expect(banner()?.textContent).toBe("This session ended · go to api · stay");
  fireEvent.click(screen.getByText("go to api"));
  expect(subs(sent).pop()).toEqual({
    type: "subscribe",
    sub: "main",
    project: null,
    session: "other",
    history: "all",
  });
  // the pin stays on the ended session: the window will come back to it
  expect(useBoard.getState().pinned).toBe("mixed");
  expect(banner()).toBeNull();
});

test("stay keeps the board on the ended session (FLW-4b)", () => {
  const { t, sent } = board();
  act(() => t.push(two));
  act(() =>
    t.push(live([{ id: "other", cwd: "/Users/dev/api", state: "working" }])),
  );
  fireEvent.click(screen.getByText("stay"));
  expect(banner()).toBeNull();
  expect(subs(sent)).toEqual([]);
  expect(useBoard.getState().session?.id).toBe("mixed");
});

test("nothing else running: the words alone (FLW-4b)", () => {
  const { t } = board();
  act(() =>
    t.push(live([{ id: "mixed", cwd: "/Users/dev/demo", state: "your_turn" }])),
  );
  act(() => t.push(live([])));
  expect(banner()?.textContent).toBe("This session ended");
  expect(banner()?.querySelector("button")).toBeNull();
});

test("a reconnect or a replay is not a session ending (FLW-4b)", () => {
  const { t } = board();
  act(() => t.push(two));
  // through the transport, as the app reconnects: closed, then open
  act(() => t.close());
  act(() => t.connect());
  act(() =>
    t.push(live([{ id: "other", cwd: "/Users/dev/api", state: "working" }])),
  );
  expect(banner()).toBeNull();
  act(() => t.push(two));
  act(() => useBoard.setState({ replaying: { session: "mixed", speed: 1 } }));
  act(() =>
    t.push(live([{ id: "other", cwd: "/Users/dev/api", state: "working" }])),
  );
  expect(banner()).toBeNull();
});

// ---- FLW-5b: continuations ----------------------------------------------------------

const mixedAt = (pid: number) => ({
  id: "mixed",
  cwd: "/Users/dev/demo",
  state: "your_turn",
  pid,
});

for (const locked of [false, true])
  test(`a /clear (same process, new id) is followed under stay${locked ? ", the pin moving" : ""} (FLW-5b)`, () => {
    const { t, sent } = board();
    act(() =>
      t.push(
        settings({
          "follow.on_new_session": "stay",
          "follow.on_session_end": "stay",
          ...(locked ? { "follow.pin": "mixed" } : {}),
        }),
      ),
    );
    act(() => t.push(live([mixedAt(7)])));
    const before = subs(sent).length; // the start's own subscribe
    act(() =>
      t.push(
        live([
          { id: "next", cwd: "/Users/dev/demo", state: "your_turn", pid: 7 },
        ]),
      ),
    );
    expect(subs(sent).slice(before)).toEqual([
      {
        type: "subscribe",
        sub: "main",
        project: null,
        session: "next",
        history: "all",
      },
    ]);
    expect(useBoard.getState().pinned).toBe(locked ? "next" : null);
    if (locked) expect(puts(sent)).toContainEqual({ "follow.pin": "next" });
    // not an end: no banner
    expect(banner()).toBeNull();
  });

test("claude again in the folder of the ended session is followed (FLW-5b)", () => {
  const { t, sent } = board();
  act(() => t.push(settings({ "follow.on_new_session": "stay" })));
  act(() =>
    t.push(
      live([
        mixedAt(7),
        { id: "other", cwd: "/Users/dev/api", state: "working" },
      ]),
    ),
  );
  // /exit: the banner asks; then a new session in demo carries on
  act(() =>
    t.push(live([{ id: "other", cwd: "/Users/dev/api", state: "working" }])),
  );
  expect(banner()).not.toBeNull();
  act(() =>
    t.push(
      live([
        { id: "other", cwd: "/Users/dev/api", state: "working" },
        { id: "again", cwd: "/Users/dev/demo", state: "your_turn", pid: 9 },
      ]),
    ),
  );
  expect(subs(sent).pop()).toMatchObject({ session: "again" });
});

test("a new session elsewhere, or the first list after a reconnect, is no continuation (FLW-5b)", () => {
  const { t, sent } = board();
  act(() => t.push(settings({ "follow.on_new_session": "stay" })));
  act(() => t.push(live([mixedAt(7)])));
  sent.splice(0); // the start's own subscribe by id
  act(() =>
    t.push(
      live([
        mixedAt(7),
        { id: "else", cwd: "/Users/dev/api", state: "working", pid: 7 },
      ]),
    ),
  );
  expect(subs(sent)).toEqual([]);
  // a reconnect: the first list is what runs, whatever it holds
  // through the transport, as the app reconnects: closed, then open
  act(() => t.close());
  act(() => t.connect());
  act(() =>
    t.push(
      live([
        { id: "next", cwd: "/Users/dev/demo", state: "your_turn", pid: 7 },
      ]),
    ),
  );
  expect(subs(sent)).toEqual([]);
});

// ---- FLW-5c: a new session ----------------------------------------------------------

const demo = { id: "mixed", cwd: "/Users/dev/demo", state: "your_turn" };
const api1 = { id: "api1", cwd: "/Users/dev/api", state: "working" };
const web1 = { id: "web1", cwd: "/Users/dev/web", state: "working" };
const question = () => document.querySelector(".strip-question");

function started(values: Record<string, unknown>) {
  const b = board();
  act(() => b.t.push(settings(values)));
  act(() => b.t.push(live([demo])));
  // what the start sent (following the session by its id): not what these tests check
  b.sent.splice(0);
  act(() => b.t.push(live([demo, api1])));
  return b;
}

test("ask, the default: one question, Switch follows it (FLW-5c; no lock since 2026-12-09)", () => {
  const { sent } = started({});
  expect(question()?.textContent).toBe("New session in api · Switch · Stay");
  // "New window" waits for note 10
  expect(screen.queryByText("New window")).toBeNull();
  expect(subs(sent)).toEqual([]);
  fireEvent.click(screen.getByText("Switch"));
  expect(subs(sent)).toEqual([
    {
      type: "subscribe",
      sub: "main",
      project: null,
      session: "api1",
      history: "all",
    },
  ]);
  expect(useBoard.getState().pinned).toBeNull(); // a pick is not a lock (2026-12-09)
  expect(question()).toBeNull();
});

test("Stay clears the question; a later new session asks again, replacing it (FLW-5c)", () => {
  const { t, sent } = started({});
  fireEvent.click(screen.getByText("Stay"));
  expect(question()).toBeNull();
  expect(subs(sent)).toEqual([]);
  expect(useBoard.getState().session?.id).toBe("mixed");
  act(() => t.push(live([demo, api1, web1])));
  expect(question()?.textContent).toContain("New session in web");
  const third = { id: "x1", cwd: "/Users/dev/x", state: "working" };
  act(() => t.push(live([demo, api1, web1, third])));
  expect(question()?.textContent).toContain("New session in x ");
  // that session ends: the question goes
  act(() => t.push(live([demo, api1, web1])));
  expect(question()).toBeNull();
});

test("switch: the window follows it without a lock; stay: only its row (FLW-5c)", () => {
  const a = started({ "follow.on_new_session": "switch" });
  expect(subs(a.sent).pop()).toMatchObject({ session: "api1" });
  expect(useBoard.getState().pinned).toBeNull();
  expect(question()).toBeNull();
  reset();
  const b = started({ "follow.on_new_session": "stay" });
  expect(subs(b.sent)).toEqual([]);
  expect(question()).toBeNull();
  expect(
    document.querySelector('.strip-row[data-session="api1"]'),
  ).not.toBeNull();
});

test("a pin does not stop the settings: a new session asks or switches as they say, the pin stays (owner, 2026-12-09)", () => {
  for (const [choice, moves] of [
    ["ask", false],
    ["switch", true],
  ] as const) {
    const { t, sent } = board();
    act(() =>
      t.push(
        settings({ "follow.on_new_session": choice, "follow.pin": "mixed" }),
      ),
    );
    act(() => t.push(live([demo])));
    expect(useBoard.getState().pinned).toBe("mixed");
    const before = subs(sent).length;
    act(() => t.push(live([demo, api1])));
    expect(subs(sent).length > before, choice).toBe(moves);
    expect(question() != null, choice).toBe(!moves);
    expect(useBoard.getState().pinned).toBe("mixed");
    reset();
  }
});

test("rows run oldest on the left, a new session added on the right (owner, 2026-12-08)", () => {
  const { t } = board();
  // the hub lists the newest first
  act(() =>
    t.push(
      live([
        { ...api1, started: NOW - 10 },
        { ...demo, started: NOW - 5000 },
        { ...web1, started: NOW - 900 },
      ]),
    ),
  );
  const order = Array.from(document.querySelectorAll(".strip-row")).map((r) =>
    r.getAttribute("data-session"),
  );
  expect(order).toEqual(["mixed", "web1", "api1"]);
});

test("the pin shows 📌 on its tab; a click on the strip's 📌 unpins without moving (owner, 2026-12-09)", () => {
  const { t, sent } = board();
  act(() => t.push(settings({ "follow.pin": "mixed" })));
  act(() => t.push(live([demo, api1])));
  const pin = () => screen.queryByLabelText("pinned tab");
  expect(pin()).not.toBeNull();
  expect(
    document.querySelector('.strip-row[data-session="mixed"]')?.textContent,
  ).toContain("📌");
  const before = subs(sent).length;
  fireEvent.click(pin()!);
  expect(useBoard.getState().pinned).toBeNull();
  expect(puts(sent).pop()).toEqual({ "follow.pin": null });
  expect(subs(sent).length).toBe(before);
  expect(document.querySelector(".strip-row")?.textContent).not.toContain("📌");
});

// ---- FLW-5d: the session on the board ends ------------------------------------------

function ends(values: Record<string, unknown>, others = [api1]) {
  const b = board();
  act(() => b.t.push(settings(values)));
  act(() =>
    b.t.push(
      live([
        { ...demo, since: NOW - 1000 },
        ...others.map((o, i) => ({ ...o, since: NOW - 100 * (i + 1) })),
      ]),
    ),
  );
  // what the start sent (following the session by its id): not what these tests check
  b.sent.splice(0);
  act(() => b.t.push(live(others)));
  return b;
}

test("ask, the default: the banner asks and Stay keeps the ended session (FLW-5d)", () => {
  const { sent } = ends({ "follow.on_new_session": "stay" });
  expect(banner()?.textContent).toBe("This session ended · go to api · stay");
  fireEvent.click(screen.getByText("stay"));
  expect(subs(sent)).toEqual([]);
  expect(useBoard.getState().session?.id).toBe("mixed");
  // its conversation is still on the board
  expect(useBoard.getState().events.length).toBeGreaterThan(0);
});

test("switch: the window moves to the most recently active, saying so; a pin stays where it is (FLW-5d, owner 2026-12-09)", () => {
  vi.useFakeTimers({ now: NOW, toFake: ["Date"] });
  const a = ends({ "follow.on_session_end": "switch" }, [web1, api1]);
  expect(subs(a.sent)).toEqual([
    {
      type: "subscribe",
      sub: "main",
      project: null,
      session: "web1",
      history: "all",
    },
  ]);
  expect(useBoard.getState().pinned).toBeNull();
  expect(banner()).toBeNull();
  expect(document.querySelector(".strip-notice")?.textContent).toBe(
    "demo ended, now web",
  );
  // the new session in the same list is not asked about as well
  expect(question()).toBeNull();
  reset();
  // pinned: the setting still moves the window; the pin stays on the ended session
  const b = ends({
    "follow.on_session_end": "switch",
    "follow.pin": "mixed",
  });
  expect(subs(b.sent).pop()).toMatchObject({ session: "api1" });
  expect(useBoard.getState().pinned).toBe("mixed");
});

test("stay: a quiet 'This session ended', no question, the board stays (FLW-5d)", () => {
  const { sent } = ends({ "follow.on_session_end": "stay" });
  expect(banner()?.textContent).toBe("This session ended");
  expect(subs(sent)).toEqual([]);
});

test("nothing else running: every setting stays (FLW-5d)", () => {
  for (const choice of ["switch", "ask", "stay"]) {
    const { sent } = ends({ "follow.on_session_end": choice }, []);
    expect(banner()?.textContent).toBe("This session ended");
    expect(subs(sent)).toEqual([]);
    reset();
  }
});

// ---- note 22: the list that comes with the welcome ----------------------------------

test("the running sessions sent with the welcome are kept, so a session started after asks (note 22)", () => {
  const { t } = board();
  act(() => t.push(settings({})));
  // the app opens (or reconnects): the hub sends the list right after its welcome, before
  // the board's effects run; the board reset it afterwards and took the next list, the
  // one with the new session, as its baseline
  act(() => t.close());
  act(() => {
    t.connect();
    t.push(live([demo]));
  });
  expect(useBoard.getState().live.map((r) => r.id)).toEqual(["mixed"]);
  act(() => t.push(live([demo, api1])));
  expect(question()?.textContent).toBe("New session in api · Switch · Stay");
});

// ---- note 20: the following decisions in the debug log ------------------------------

test("each live change says what the board saw and did, with no folder in it (note 20)", () => {
  const { t, sent } = board();
  act(() => t.push(settings({})));
  act(() => t.push(live([demo])));
  act(() => t.push(live([demo, api1])));
  const logs = sent.filter((f) => f.type === "log");
  const change = logs.find((f) => f.what === "live change");
  expect(change?.data).toMatchObject({
    added: ["api1"],
    continued: null,
    board: "mixed",
    board_running: true,
    same_folder: false,
    pinned: null,
    on_new_session: "ask",
    outcome: "asked",
  });
  // ids and yes/no only: never a folder
  expect(JSON.stringify(logs)).not.toContain("/Users/dev");
  // a pin put back at start, and F, say so too
  reset();
  const b = board();
  act(() => b.t.push(settings({ "follow.pin": "mixed" })));
  act(() => b.t.push(live([demo])));
  act(() => void fireEvent.keyDown(window, { key: "F" }));
  expect(b.sent.filter((f) => f.type === "log").map((f) => f.what)).toEqual([
    // what it shows, the pin put back, the start following it by id; F unpins and
    // follows the newest
    "shows",
    "pin restored",
    "follow",
    "first list",
    "follow newest",
    "unpin",
    "follow",
  ]);
});

// ---- note 24: an ended session's tab stays until closed --------------------------------

const tab = (id: string) =>
  document.querySelector(`.strip-row[data-session="${id}"]`);

test("a session that ends in the background keeps its tab, marked ended, until × (note 24)", () => {
  const { t, sent } = board();
  act(() =>
    t.push(
      live([
        { ...demo, started: 1 },
        { ...api1, started: 2 },
      ]),
    ),
  );
  // api1 ends while the board shows mixed: no question, its tab stays
  act(() => t.push(live([{ ...demo, started: 1 }])));
  expect(tab("api1")?.className).toContain("ended");
  expect(tab("api1")?.textContent).toContain("○ ENDED");
  expect(subs(sent)).toEqual([]);
  // a click shows it, and the board says it ended
  fireEvent.click(tab("api1")!);
  expect(subs(sent).pop()).toMatchObject({ session: "api1" });
  act(() => t.push(sessionFrame("api1", "/Users/dev/api")));
  expect(banner()?.textContent).toContain("This session ended");
  // × closes it; it was on the board: the newest running one takes its place
  fireEvent.click(screen.getByLabelText("close api"));
  expect(tab("api1")).toBeNull();
  expect(subs(sent).pop()).toMatchObject({ session: "mixed" });
});

test("an ended tab running again (a resume) is a live tab; a continuation leaves none (note 24)", () => {
  const { t } = board();
  act(() =>
    t.push(
      live([
        { ...demo, pid: 7 },
        { ...api1, started: 2 },
      ]),
    ),
  );
  act(() => t.push(live([{ ...demo, pid: 7 }])));
  expect(tab("api1")?.className).toContain("ended");
  act(() =>
    t.push(
      live([
        { ...demo, pid: 7 },
        { ...api1, started: 2 },
      ]),
    ),
  );
  expect(tab("api1")?.className).not.toContain("ended");
  // /clear in the session on the board: its old id is carried on, not kept as a tab
  act(() =>
    t.push(
      live([
        { id: "next", cwd: "/Users/dev/demo", state: "your_turn", pid: 7 },
        { ...api1, started: 2 },
      ]),
    ),
  );
  expect(useBoard.getState().endedTabs.map((r) => r.id)).toEqual([]);
});

// ---- the owner's test of PR #25: stay is remembered ----------------------------------

test("stay on an ended session is not asked again when its tab is shown again (owner, 2026-12-09)", () => {
  const { t } = board();
  act(() =>
    t.push(
      live([
        { ...demo, started: 1 },
        { ...api1, started: 2 },
      ]),
    ),
  );
  // the session on the board ends, and the owner stays
  act(() => t.push(live([{ ...api1, started: 2 }])));
  expect(banner()?.textContent).toContain("This session ended");
  fireEvent.click(screen.getByText("stay"));
  expect(banner()).toBeNull();
  // to the running one, and back to the ended tab: its conversation, no question
  fireEvent.click(tab("api1")!);
  act(() => t.push(sessionFrame("api1", "/Users/dev/api")));
  fireEvent.click(tab("mixed")!);
  act(() => t.push(sessionFrame("mixed", "/Users/dev/demo")));
  expect(useBoard.getState().session?.id).toBe("mixed");
  expect(banner()).toBeNull();
});

// ---- note 34: no conversation, no tab ---------------------------------------------------

test("claude --resume's picker (a session with no log) is not asked about, gets no tab, leaves no ENDED tab (note 34)", () => {
  const { t, sent } = board();
  act(() => t.push(live([{ ...demo, started: 1 }])));
  const picker = {
    id: "picker1",
    cwd: "/Users/dev/api",
    state: "your_turn",
    started: 5,
    pid: 41,
    has_log: false,
  };
  act(() => t.push(live([{ ...demo, started: 1 }, picker])));
  expect(question()).toBeNull();
  expect(tab("picker1")).toBeNull();
  // it goes (the resumed session is listed under another process): nothing is left
  act(() => t.push(live([{ ...demo, started: 1 }])));
  expect(tab("picker1")).toBeNull();
  expect(useBoard.getState().endedTabs).toEqual([]);
  expect(subs(sent)).toEqual([]);
});

test("a fresh session is asked about once it has a log (note 34)", () => {
  const { t } = board();
  act(() => t.push(live([{ ...demo, started: 1 }])));
  const fresh = { ...api1, started: 5, has_log: false };
  act(() => t.push(live([{ ...demo, started: 1 }, fresh])));
  expect(question()).toBeNull();
  act(() =>
    t.push(
      live([
        { ...demo, started: 1 },
        { ...fresh, has_log: true },
      ]),
    ),
  );
  expect(question()?.textContent).toContain("New session in api");
  expect(tab("api1")).not.toBeNull();
});

test("the picker in the ended session's folder does not carry it on; the resumed log does (note 34)", () => {
  const { t, sent } = board();
  act(() => t.push(live([{ ...demo, started: 1, pid: 7 }])));
  act(() => t.push(live([]))); // the session on the board ends
  const picker = { ...demo, id: "picker2", pid: 8, has_log: false };
  act(() => t.push(live([picker])));
  expect(subs(sent)).toEqual([]);
  // the same folder with a conversation: that one carries it on
  act(() => t.push(live([{ ...demo, id: "again", pid: 9, started: 9 }])));
  expect(subs(sent).pop()).toMatchObject({ session: "again" });
});

test("a tab whose process goes on under another id leaves no ENDED tab (note 34)", () => {
  const { t } = board();
  act(() =>
    t.push(
      live([
        { ...demo, started: 1 },
        { ...api1, started: 2, pid: 5 },
      ]),
    ),
  );
  // api1's process carries on under a new id (/clear there): not an end
  act(() =>
    t.push(
      live([
        { ...demo, started: 1 },
        { ...api1, id: "api2", started: 3, pid: 5 },
      ]),
    ),
  );
  expect(useBoard.getState().endedTabs).toEqual([]);
});

// ---- the pin's return (owner, 2026-12-09) -----------------------------------------------

function pinnedOnMixed(values: Record<string, unknown> = {}) {
  vi.useFakeTimers({
    toFake: ["setTimeout", "clearTimeout", "setInterval", "clearInterval"],
  });
  const b = board();
  act(() => b.t.push(settings({ "follow.pin": "mixed", ...values })));
  act(() => b.t.push(live([demo, api1])));
  // to another tab; its session frame arrives
  fireEvent.click(tab("api1")!);
  act(() => b.t.push(sessionFrame("api1", "/Users/dev/api")));
  b.sent.splice(0);
  return b;
}

test("after 60 s on another tab with no click, key or scroll, the window goes back to the pinned one", () => {
  const { sent } = pinnedOnMixed();
  act(() => void vi.advanceTimersByTime(59_000));
  expect(subs(sent)).toEqual([]);
  act(() => void vi.advanceTimersByTime(1_000));
  expect(subs(sent)).toEqual([
    {
      type: "subscribe",
      sub: "main",
      project: null,
      session: "mixed",
      history: "all",
    },
  ]);
  expect(
    sent.find((f) => f.type === "log" && f.what === "follow")?.data,
  ).toMatchObject({ id: "mixed", why: "return" });
});

test("a click, a key or a scroll on the board starts the wait again; the setting changes it", () => {
  const { sent } = pinnedOnMixed({ "follow.return_seconds": 90 });
  act(() => void vi.advanceTimersByTime(80_000));
  act(() => void fireEvent.keyDown(window, { key: "Shift" }));
  act(() => void vi.advanceTimersByTime(80_000));
  expect(subs(sent)).toEqual([]);
  act(() => void fireEvent.wheel(window));
  act(() => void vi.advanceTimersByTime(89_000));
  expect(subs(sent)).toEqual([]);
  act(() => void vi.advanceTimersByTime(1_000));
  expect(subs(sent).pop()).toMatchObject({ session: "mixed" });
});

test("no return during a replay or while a screen is open", () => {
  const { sent } = pinnedOnMixed();
  act(() => useUi.setState({ screen: "settings" }));
  act(() => void vi.advanceTimersByTime(120_000));
  expect(subs(sent)).toEqual([]);
  act(() => useUi.setState({ screen: null }));
  act(() =>
    useBoard.setState({ replaying: { session: "archived1", speed: 1 } }),
  );
  act(() => void vi.advanceTimersByTime(120_000));
  expect(subs(sent)).toEqual([]);
});

test("× on the pinned tab, once ended, unpins: no return (owner, 2026-12-09)", () => {
  const { t, sent } = pinnedOnMixed();
  act(() => t.push(live([api1]))); // the pinned session ends
  fireEvent.click(screen.getByLabelText("close demo"));
  expect(useBoard.getState().pinned).toBeNull();
  act(() => void vi.advanceTimersByTime(120_000));
  expect(subs(sent)).toEqual([]);
});

// ---- the countdown and its pop-up (owner, 2026-12-09) -------------------------------------

const countdown = () => screen.queryByLabelText("back to the pinned tab");

test("the countdown shows the seconds the return fires on, and starts again on a key", () => {
  pinnedOnMixed();
  expect(countdown()?.textContent).toBe("📌 back to demo in 60 s");
  act(() => void vi.advanceTimersByTime(1_000));
  expect(countdown()?.textContent).toBe("📌 back to demo in 59 s");
  act(() => void fireEvent.keyDown(window, { key: "Shift" }));
  expect(countdown()?.textContent).toBe("📌 back to demo in 60 s");
  act(() => useUi.setState({ screen: "settings" }));
  expect(countdown()).toBeNull();
});

test("the pop-up: unticking stops the return; the seconds change the wait; Go back now; Escape closes", () => {
  const { sent } = pinnedOnMixed();
  fireEvent.click(countdown()!);
  expect(screen.getByRole("dialog", { name: "the pinned tab" })).toBeTruthy();
  // while it is open the count waits
  act(() => void vi.advanceTimersByTime(120_000));
  expect(subs(sent)).toEqual([]);
  // the seconds, saved when the field is left
  const field = screen.getByLabelText("seconds") as HTMLInputElement;
  fireEvent.change(field, { target: { value: "90" } });
  fireEvent.blur(field);
  expect(puts(sent)).toContainEqual({ "follow.return_seconds": 90 });
  act(() => void fireEvent.keyDown(window, { key: "Escape" }));
  expect(screen.queryByRole("dialog", { name: "the pinned tab" })).toBeNull();
  expect(countdown()?.textContent).toBe("📌 back to demo in 90 s");
  // Go back now
  fireEvent.click(countdown()!);
  fireEvent.click(screen.getByText("Go back now"));
  expect(subs(sent).pop()).toMatchObject({ session: "mixed" });
});

test("the return turned off in the pop-up: no countdown, no return; the pin stays", () => {
  const { sent } = pinnedOnMixed();
  fireEvent.click(countdown()!);
  fireEvent.click(screen.getByLabelText("Come back to the pinned tab"));
  expect(puts(sent)).toContainEqual({ "follow.return": false });
  expect(countdown()).toBeNull();
  act(() => void vi.advanceTimersByTime(120_000));
  expect(subs(sent)).toEqual([]);
  expect(useBoard.getState().pinned).toBe("mixed");
});
