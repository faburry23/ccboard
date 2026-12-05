import { afterEach, expect, test } from "vitest";

import type { ServerFrame } from "../store/types";
import { BACKOFF, WsTransport, takeToken } from "./ws";

// the token test changes the address and the session's storage
afterEach(() => {
  window.history.replaceState(null, "", "/");
  window.sessionStorage.clear();
});

/** A WebSocket stand-in the test drives by hand. */
class FakeSocket {
  static made: FakeSocket[] = [];
  readyState = 0;
  sent: string[] = [];
  onopen: (() => void) | null = null;
  onmessage: ((m: { data: string }) => void) | null = null;
  onclose: ((e: { code: number }) => void) | null = null;
  onerror: (() => void) | null = null;
  constructor(public url: string) {
    FakeSocket.made.push(this);
  }
  open() {
    this.readyState = 1;
    this.onopen?.();
  }
  send(text: string) {
    this.sent.push(text);
  }
  close(code = 1006) {
    this.readyState = 3;
    this.onclose?.({ code });
  }
}

function setup() {
  FakeSocket.made = [];
  const timers: { fn: () => void; ms: number }[] = [];
  const t = new WsTransport({
    url: "ws://127.0.0.1:1/ws",
    token: "tok",
    subscribe: {
      type: "subscribe",
      sub: "main",
      project: null,
      history: "all",
    },
    socket: FakeSocket as unknown as typeof WebSocket,
    setTimer: (fn, ms) => timers.push({ fn, ms }),
    clearTimer: () => {},
  });
  return { t, timers };
}

test("hello and subscribe go first; frames come through", () => {
  const { t } = setup();
  const got: ServerFrame[] = [];
  t.onFrame((f) => got.push(f));
  t.connect();
  const ws = FakeSocket.made[0];
  ws.open();
  expect(ws.sent.map((s) => JSON.parse(s).type)).toEqual([
    "hello",
    "subscribe",
  ]);
  expect(JSON.parse(ws.sent[0])).toEqual({
    type: "hello",
    v: 1,
    token: "tok",
    client: "board",
  });
  ws.onmessage?.({ data: '{"type": "pong"}' });
  ws.onmessage?.({ data: "not json" });
  expect(got).toEqual([{ type: "pong" }]);
});

test("a closed socket reconnects with backoff", () => {
  const { t, timers } = setup();
  const states: string[] = [];
  t.onState((s) => states.push(s));
  t.connect();
  FakeSocket.made[0].close();
  expect(states).toEqual(["connecting", "closed"]);
  expect(timers.map((x) => x.ms)).toEqual([BACKOFF[0]]);
  timers[0].fn();
  expect(FakeSocket.made.length).toBe(2);
  FakeSocket.made[1].close();
  expect(timers.map((x) => x.ms)).toEqual([BACKOFF[0], BACKOFF[1]]);
  timers[1].fn();
  FakeSocket.made[2].open();
  expect(states[states.length - 1]).toBe("open");
  const ping = timers.find((x) => x.ms === 20_000);
  expect(ping).toBeDefined();
  ping?.fn();
  expect(FakeSocket.made[2].sent.map((s) => JSON.parse(s).type)).toEqual([
    "hello",
    "subscribe",
    "ping",
  ]);
  t.close();
  expect(FakeSocket.made.length).toBe(3);
});

test("a refused token (4403) stops reconnecting", () => {
  const { t, timers } = setup();
  const states: string[] = [];
  t.onState((s) => states.push(s));
  t.connect();
  FakeSocket.made[0].close(4403);
  expect(states).toEqual(["connecting", "refused"]);
  expect(timers.filter((x) => x.ms !== 20_000)).toEqual([]);
});

test("the token moves from the address to sessionStorage", () => {
  window.history.replaceState(null, "", "/?token=abc&x=1");
  const store = window.sessionStorage;
  store.clear();
  expect(takeToken(window.location, store)).toBe("abc");
  expect(window.location.search).toBe("?x=1");
  expect(takeToken(window.location, store)).toBe("abc");
});
