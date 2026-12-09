import {
  act,
  fireEvent,
  render,
  screen,
  waitFor,
} from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import frames from "../../../tests/fixtures/frames/mixed.json";
import { localTime } from "../lib/format";
import { useBoard } from "../store/store";
import type { ClientFrame, ServerFrame } from "../store/types";
import { useUi } from "../store/ui";
import { reset } from "../test/board";
import { attach } from "../transport/connect";
import { FakeTransport } from "../transport/fake";
import { BoardContext } from "./context";
import { EXPORT_WAIT_MS } from "./Screens";
import { Shell } from "./Shell";

afterEach(() => {
  vi.restoreAllMocks();
  reset();
});

function board() {
  const sent: ClientFrame[] = [];
  const t = new FakeTransport(frames as ServerFrame[]);
  attach(t);
  t.connect();
  render(
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f),
        copy: () => {},
        history: async () => [],
      }}
    >
      <Shell />
    </BoardContext.Provider>,
  );
  return { t, sent };
}
const key = (k: string, extra: object = {}) =>
  act(() => void fireEvent.keyDown(window, { key: k, ...extra }));

test("settings: changing a key updates its hint; a clash is refused with its reason", () => {
  const { sent } = board();
  key(",");
  expect(screen.getByRole("dialog", { name: "Settings" })).toBeTruthy();
  const zoom = () => document.querySelector('[data-key="zoom"] button')!;
  fireEvent.click(zoom());
  expect(zoom().textContent).toBe("press a key…");
  key("q");
  expect(zoom().textContent).toBe("q");
  expect(useUi.getState().keys).toEqual({ zoom: "q" });
  expect(sent.filter((f) => f.type === "settings_put").pop()).toEqual({
    type: "settings_put",
    values: { keys: { zoom: "q" } },
  });
  // the paused marker's hint follows the follow key
  fireEvent.click(document.querySelector('[data-key="catch_up"] button')!);
  key("x"); // the commands pane's failures-only key: one would hide the other
  expect(document.querySelector(".keys-why")?.textContent).toContain(
    "x is failures_only",
  );
  expect(useUi.getState().keys).toEqual({ zoom: "q" });
  fireEvent.click(screen.getByText("default (z)"));
  expect(useUi.getState().keys).toEqual({});
  expect(zoom().textContent).toBe("z");
  key("Escape");
  expect(screen.queryByRole("dialog")).toBeNull();
});

test("settings: the theme applies at once and is saved", () => {
  const { sent } = board();
  key(",");
  fireEvent.change(screen.getByLabelText("theme"), {
    target: { value: "light" },
  });
  expect(document.documentElement.dataset.theme).toBe("light");
  expect(sent.filter((f) => f.type === "settings_put").pop()).toEqual({
    type: "settings_put",
    values: { theme: "light" },
  });
});

test("settings: the two following choices are ask and ask with nothing saved, and are saved (FLW-5a)", () => {
  const { sent } = board();
  key(",");
  const pick = (k: string) => screen.getByLabelText(k) as HTMLSelectElement;
  for (const k of ["follow.on_new_session", "follow.on_session_end"]) {
    expect(pick(k).value).toBe("ask");
    expect(Array.from(pick(k).options).map((o) => o.value)).toEqual([
      "switch",
      "ask",
      "stay",
    ]);
  }
  fireEvent.change(pick("follow.on_session_end"), {
    target: { value: "stay" },
  });
  expect(sent.filter((f) => f.type === "settings_put").pop()).toEqual({
    type: "settings_put",
    values: { "follow.on_session_end": "stay" },
  });
});

test("settings: the webhook URL is saved when it is http or https (step 6.2)", () => {
  const { sent } = board();
  key(",");
  const box = screen.getByLabelText("webhook_url");
  fireEvent.change(box, { target: { value: "ftp://nope" } });
  fireEvent.blur(box);
  expect(sent.some((f) => f.type === "settings_put")).toBe(false);
  fireEvent.change(box, { target: { value: " https://ntfy.sh/mine " } });
  fireEvent.blur(box);
  expect(sent.filter((f) => f.type === "settings_put").pop()).toEqual({
    type: "settings_put",
    values: { webhook_url: "https://ntfy.sh/mine" },
  });
});

test("settings: Send a test posts the address typed and shows the answer (owner's note 31)", () => {
  const { t, sent } = board();
  key(",");
  const box = screen.getByLabelText("webhook_url");
  fireEvent.change(box, { target: { value: " https://ntfy.sh/mine " } });
  fireEvent.click(screen.getByRole("button", { name: "Send a test" }));
  expect(sent.filter((f) => f.type === "webhook_test").pop()).toEqual({
    type: "webhook_test",
    url: "https://ntfy.sh/mine",
  });
  expect(screen.getByLabelText("webhook test").textContent).toContain(
    "sending…",
  );
  act(() => t.push({ type: "webhook_test", ok: false, message: "sent (403)" }));
  const shown = screen.getByLabelText("webhook test");
  expect(shown.textContent).toContain("sent (403)");
  expect(shown.className).toBe("test-failed");
  act(() => t.push({ type: "webhook_test", ok: true, message: "sent (200)" }));
  expect(screen.getByLabelText("webhook test").className).toBe("dim");
});

test("sessions: the table filters through the server; a row opens a replay", () => {
  const { t, sent } = board();
  key("s");
  expect(sent.filter((f) => f.type === "sessions").pop()).toEqual({
    type: "sessions",
    query: null,
  });
  fireEvent.change(screen.getByLabelText("search sessions"), {
    target: { value: "demo" },
  });
  expect(sent.filter((f) => f.type === "sessions").pop()).toEqual({
    type: "sessions",
    query: "demo",
  });
  act(() =>
    t.push({
      type: "sessions",
      rows: [
        {
          id: "abc123456",
          started: "2026-11-24T10:00:01Z",
          last_update: null,
          project: "/Users/dev/demo",
          title: "Fix the greeting",
          turns: 3,
          cost: 0.5,
          size: 20480,
        },
      ],
    }),
  );
  const row = document.querySelector('[data-session="abc123456"]')!;
  expect(row.textContent).toBe(
    // the local day and time (review BRD-8), whatever zone the test runs in
    `${localTime(Date.parse("2026-11-24T10:00:01Z"))}demoFix the greeting3$0.5020.0KBReplay`,
  );
  fireEvent.click(row);
  expect(sent.filter((f) => f.type === "replay").pop()).toEqual({
    type: "replay",
    sub: "main",
    session: "abc123456",
    speed: 10,
  });
  expect(document.querySelector(".replay-bar")?.textContent).toContain(
    "▶ replay abc12345 at 10× · read-only · space pauses",
  );
  // space pauses (the server says so), space again resumes
  key(" ");
  expect(sent.filter((f) => f.type === "replay_pause").pop()).toEqual({
    type: "replay_pause",
    sub: "main",
    paused: true,
  });
  act(() =>
    t.push({
      type: "replay_state",
      sub: "main",
      speed: 10,
      paused: true,
      done: false,
    }),
  );
  expect(document.querySelector(".replay-bar")?.textContent).toContain(
    "⏸ replay paused",
  );
  key(" ");
  expect(sent.filter((f) => f.type === "replay_pause").pop()).toMatchObject({
    paused: false,
  });
  act(() =>
    t.push({
      type: "replay_state",
      sub: "main",
      speed: 10,
      paused: false,
      done: true,
    }),
  );
  expect(document.querySelector(".replay-bar")?.textContent).toContain(
    "replay done",
  );
  // back to the session shown when the replay opened (owner, 2026-12-09)
  fireEvent.click(screen.getByText("back to live"));
  expect(sent.pop()).toEqual({
    type: "subscribe",
    sub: "main",
    project: null,
    session: "mixed",
    history: "all",
  });
  expect(document.querySelector(".replay-bar")).toBeNull();
});

test("export: asks the server, then downloads the file in the browser", () => {
  const { t, sent } = board();
  const urls: Blob[] = [];
  URL.createObjectURL = (b: Blob) => (urls.push(b), "blob:x");
  URL.revokeObjectURL = () => {};
  const clicks = vi
    .spyOn(HTMLAnchorElement.prototype, "click")
    .mockImplementation(function (this: HTMLAnchorElement) {
      expect(this.download).toBe("demo.md");
    });
  key("e");
  fireEvent.change(screen.getByLabelText("format"), {
    target: { value: "md" },
  });
  fireEvent.click(screen.getByRole("button", { name: "Export" }));
  const session = useBoard.getState().session!.id;
  expect(sent.pop()).toEqual({
    type: "export",
    session,
    format: "md",
    redact: true,
    full: false,
  });
  act(() =>
    t.push({
      type: "export",
      session,
      format: "md",
      name: "demo.md",
      content: "# demo",
    }),
  );
  expect(clicks).toHaveBeenCalledTimes(1);
  expect(urls.length).toBe(1);
});

const HIT = {
  started: "2026-11-24T10:00:01Z",
  session_id: "abc123456",
  project: "/Users/dev/demo",
  turn: 2,
  kind: "commands",
  line: "python -m pytest -q",
};

test("search: S opens it; a reply renders rows with the words marked (phase 9.3a)", () => {
  const { t, sent } = board();
  key("S");
  expect(screen.getByRole("dialog", { name: "Search" })).toBeTruthy();
  expect(sent.some((f) => f.type === "search")).toBe(false); // nothing asked yet
  fireEvent.change(screen.getByLabelText("search words"), {
    target: { value: "pytest" },
  });
  expect(sent.filter((f) => f.type === "search").pop()).toEqual({
    type: "search",
    query: "pytest",
    limit: 50,
  });
  act(() => t.push({ type: "search", hits: [HIT] }));
  const rows = document.querySelectorAll(".search-hits tbody tr");
  expect(rows.length).toBe(1);
  expect(rows[0].textContent).toBe(
    "2026-11-24demoabc123452commandspython -m pytest -q",
  );
  expect(rows[0].querySelector("mark")?.textContent).toBe("pytest");
});

test("search: the prompt library is a kind with no words", () => {
  const { sent } = board();
  key("S");
  fireEvent.change(screen.getByLabelText("search kind"), {
    target: { value: "prompts" },
  });
  expect(sent.filter((f) => f.type === "search").pop()).toEqual({
    type: "search",
    kind: "prompts",
    limit: 50,
  });
});

test("search: a regular expression is marked as the server matched it, C++ as typed", () => {
  // a note of the 2026-12-05 review: every metacharacter was escaped, so `colou?r` found
  // its hits and marked nothing on them
  const { t } = board();
  key("S");
  const marks = (query: string, line: string) => {
    fireEvent.change(screen.getByLabelText("search words"), {
      target: { value: query },
    });
    act(() => t.push({ type: "search", hits: [{ ...HIT, line }] }));
    return Array.from(document.querySelectorAll(".search-hits mark")).map(
      (m) => m.textContent,
    );
  };
  expect(marks("colou?r", "the color and the colour")).toEqual([
    "color",
    "colour",
  ]);
  // a stacked quantifier is no regex on the server either: the words, as typed
  expect(marks("C++", "C and C++ code")).toEqual(["C++"]);
  // one that matches nothing visible marks nothing
  expect(marks("x*", "abc")).toEqual([]);
});

test("search: Enter on a hit replays its session, then selects its turn once the session arrives", () => {
  const { t, sent } = board();
  key("S");
  fireEvent.change(screen.getByLabelText("search words"), {
    target: { value: "pytest" },
  });
  act(() => t.push({ type: "search", hits: [HIT] }));
  act(
    () =>
      void fireEvent.keyDown(screen.getByLabelText("search words"), {
        key: "Enter",
      }),
  );
  expect(screen.queryByRole("dialog", { name: "Search" })).toBeNull();
  expect(sent.filter((f) => f.type === "replay").pop()).toEqual({
    type: "replay",
    sub: "main",
    session: "abc123456",
    speed: 0,
  });
  expect(sent.some((f) => f.type === "select")).toBe(false); // not before the session
  act(() =>
    t.push({
      type: "session",
      sub: "main",
      session: { id: "abc123456", path: "abc123456.jsonl" },
      meta: {},
      switched: true,
    } as ServerFrame),
  );
  expect(sent.filter((f) => f.type === "select").pop()).toEqual({
    type: "select",
    sub: "main",
    turn: 2,
    src: "search",
  });
  expect(useBoard.getState().selection?.turn).toBe(2);
});

test("sessions: the day view shows a year of days; a click filters the table to one (phase 9.3c)", () => {
  // the day view ends with today's week: the date is set, never read
  vi.useFakeTimers({ toFake: ["Date"] });
  vi.setSystemTime(new Date(2026, 10, 30, 12, 0)); // Mon 30 Nov 2026, local
  const { t, sent } = board();
  key("s");
  expect(sent.filter((f) => f.type === "days").pop()).toEqual({
    type: "days",
    since: 366,
  });
  const row = (day: string, working_s: number) => ({
    day,
    sessions: 3,
    turns: 9,
    cost_usd: 4.21,
    working_s,
    waiting_s: 60,
    tests_passed: 2,
    tests_failed: 1,
  });
  act(() =>
    t.push({
      type: "days",
      rows: [
        row("2026-11-10", 7800),
        row("2026-11-24", 3600),
        row("2026-11-30", 600),
      ],
    } as ServerFrame),
  );
  const squares = document.querySelectorAll(".day-grid [data-day]");
  expect(squares.length).toBe(7 * 53);
  // Monday at the top of the last column: 30 Nov is a Monday
  const last = document.querySelectorAll(".day-week")[52];
  expect(last.firstElementChild?.getAttribute("data-day")).toBe("2026-11-30");
  const coloured = Array.from(squares)
    .filter((s) => s.getAttribute("data-level") !== "0")
    .map((s) => s.getAttribute("data-day"));
  expect(coloured).toEqual(["2026-11-10", "2026-11-24", "2026-11-30"]);
  const tenth = document.querySelector('[data-day="2026-11-10"]')!;
  expect(tenth.getAttribute("data-level")).toBe("5");
  expect(tenth.getAttribute("title")).toBe(
    "Tue 10 Nov · 3 sessions · 2h10m working · $4.21",
  );
  fireEvent.click(tenth);
  expect(sent.filter((f) => f.type === "sessions").pop()).toEqual({
    type: "sessions",
    query: null,
    day: "2026-11-10",
  });
  expect(tenth.className).toContain("picked");
  fireEvent.click(tenth); // a second click clears
  expect(sent.filter((f) => f.type === "sessions").pop()).toEqual({
    type: "sessions",
    query: null,
  });
  vi.useRealTimers();
});

test("export: an error answer or a lost connection ends the wait", () => {
  // the review's note beside BRD-22: the button stayed on "exporting…" for good
  const { t } = board();
  key("e");
  const button = () => screen.getByRole("button", { name: /Export|exporting/ });
  fireEvent.click(button());
  expect(button().textContent).toBe("exporting…");
  // an error about something else does not end it
  act(() =>
    t.push({ type: "error", code: "bad_frame", message: "x" } as ServerFrame),
  );
  expect(button().textContent).toBe("exporting…");
  act(() =>
    t.push({
      type: "error",
      code: "no_session",
      message: 'no archived session "mixed"',
    } as ServerFrame),
  );
  expect(button().textContent).toBe("Export");
  expect(screen.getByTestId("strip").textContent).toContain(
    'export failed: no archived session "mixed"',
  );
  fireEvent.click(button());
  act(() => useBoard.setState({ connection: "closed" }));
  expect(button().textContent).toBe("Export");
});

test("export: only the selected turn when ticked (phase 9.3d)", () => {
  const { sent } = board();
  act(() =>
    useBoard.setState({ selection: { turn: 2, src: "turns", origin: "here" } }),
  );
  key("e");
  const box = screen.getByLabelText("only this turn") as HTMLInputElement;
  expect(box.checked).toBe(true); // on by default when a turn is selected
  expect(screen.getByText("Only turn 2")).toBeTruthy();
  fireEvent.click(screen.getByRole("button", { name: "Export" }));
  const session = useBoard.getState().session!.id;
  expect(sent.pop()).toEqual({
    type: "export",
    session,
    format: "md",
    redact: true,
    full: false,
    turn: 2,
  });
  fireEvent.click(box);
  fireEvent.click(screen.getByRole("button", { name: /Export|exporting/ }));
  expect(sent.pop()).not.toHaveProperty("turn");
});

test("settings: Import… reads the file and sends its settings and layouts (phase 9.5b)", async () => {
  const { sent } = board();
  key(",");
  const file = new File(
    [
      JSON.stringify({
        ccboard: 1,
        settings: { theme: "light", "games.snake.best": 99, "pane:x": {} },
        layouts: { work: { view: "commands" } },
      }),
    ],
    "ccboard-settings.json",
    { type: "application/json" },
  );
  act(
    () =>
      void fireEvent.change(screen.getByLabelText("import settings"), {
        target: { files: [file] },
      }),
  );
  await waitFor(() =>
    expect(sent.some((f) => f.type === "layout_put" && f.name === "work")).toBe(
      true,
    ),
  );
  expect(sent).toContainEqual({
    type: "settings_put",
    values: { theme: "light" },
  });
  expect(sent).toContainEqual({
    type: "layout_put",
    name: "work",
    tree: { view: "commands" },
  });
  expect(useUi.getState().theme).toBe("light");
});

test("settings: Export… gathers the settings and every layout into one file", () => {
  const { t, sent } = board();
  const saved: Blob[] = [];
  URL.createObjectURL = (b: Blob) => (saved.push(b), "blob:x");
  URL.revokeObjectURL = () => {};
  vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(function (
    this: HTMLAnchorElement,
  ) {
    expect(this.download).toBe("ccboard-settings.json");
  });
  key(",");
  fireEvent.click(screen.getByRole("button", { name: "Export…" }));
  expect(sent.pop()).toEqual({ type: "layouts_list" });
  act(() =>
    t.push({ type: "layouts", names: ["last", "work"] } as ServerFrame),
  );
  expect(sent.slice(-2)).toEqual([
    { type: "layout_get", name: "last" },
    { type: "layout_get", name: "work" },
  ]);
  act(() =>
    t.push({
      type: "layout",
      name: "last",
      tree: { view: "diffs" },
    } as ServerFrame),
  );
  expect(saved.length).toBe(0); // not before every layout came
  act(() =>
    t.push({
      type: "layout",
      name: "work",
      tree: { view: "commands" },
    } as ServerFrame),
  );
  expect(saved.length).toBe(1);
});

test("settings: Export… does not wait for ever for a layout that never comes (BRD-22)", () => {
  vi.useFakeTimers();
  try {
    const { t } = board();
    const saved: Blob[] = [];
    URL.createObjectURL = (b: Blob) => (saved.push(b), "blob:x");
    URL.revokeObjectURL = () => {};
    vi.spyOn(HTMLAnchorElement.prototype, "click").mockImplementation(() => {});
    key(",");
    fireEvent.click(screen.getByRole("button", { name: "Export…" }));
    act(() =>
      t.push({ type: "layouts", names: ["last", "work"] } as ServerFrame),
    );
    act(() =>
      t.push({
        type: "layout",
        name: "last",
        tree: { view: "diffs" },
      } as ServerFrame),
    );
    // "work" never comes (an error for it, a lost connection)
    act(() => void vi.advanceTimersByTime(EXPORT_WAIT_MS - 1));
    expect(saved.length).toBe(0);
    act(() => void vi.advanceTimersByTime(1));
    expect(saved.length).toBe(1);
    expect(
      screen.getByRole("button", { name: "Export…" }).hasAttribute("disabled"),
    ).toBe(false);
  } finally {
    vi.useRealTimers();
  }
});

test("settings: a font applies at once as a CSS variable and is saved", () => {
  const { sent } = board();
  key(",");
  fireEvent.change(screen.getByLabelText("font_mono"), {
    target: { value: "System (SF Mono, Menlo)" },
  });
  expect(sent.filter((f) => f.type === "settings_put").pop()).toEqual({
    type: "settings_put",
    values: { font_mono: "ui-monospace, Menlo, monospace" },
  });
  expect(
    document.documentElement.style.getPropertyValue("--font-mono"),
  ).toContain("ui-monospace");
  fireEvent.change(screen.getByLabelText("font_sans"), {
    target: { value: "custom" },
  });
  fireEvent.change(screen.getByLabelText("font_sans_custom"), {
    target: { value: "Avenir" },
  });
  fireEvent.blur(screen.getByLabelText("font_sans_custom"));
  expect(document.documentElement.style.getPropertyValue("--font-sans")).toBe(
    '"Avenir", "Inter", system-ui, -apple-system, sans-serif',
  );
  fireEvent.change(screen.getByLabelText("font_sans"), {
    target: { value: "Inter (bundled)" },
  });
  expect(document.documentElement.style.getPropertyValue("--font-sans")).toBe(
    "",
  );
});

test("settings: a custom font or editor is saved when its field is left, not per key (BRD-29)", () => {
  const { sent } = board();
  key(",");
  const puts = () => sent.filter((f) => f.type === "settings_put");
  fireEvent.change(screen.getByLabelText("font_mono"), {
    target: { value: "custom" },
  });
  fireEvent.change(screen.getByLabelText("editor"), {
    target: { value: "custom" },
  });
  const before = puts().length;
  const font = screen.getByLabelText("font_mono_custom");
  for (const typed of ["F", "Fi", "Fira", "Fira Code "]) {
    fireEvent.change(font, { target: { value: typed } });
  }
  const editor = screen.getByLabelText("editor_url");
  for (const typed of ["v", "vscode://", "vscode://file/{path}:{line}"]) {
    fireEvent.change(editor, { target: { value: typed } });
  }
  expect(puts().length).toBe(before);
  fireEvent.blur(font);
  fireEvent.keyDown(editor, { key: "Enter" });
  fireEvent.blur(editor); // Enter blurs in the browser; jsdom needs it said
  expect(puts().slice(before)).toEqual([
    { type: "settings_put", values: { font_mono: "Fira Code" } },
    {
      type: "settings_put",
      values: { editor_url: "vscode://file/{path}:{line}" },
    },
  ]);
  // left again unchanged: nothing more
  fireEvent.blur(screen.getByLabelText("font_mono_custom"));
  expect(puts().length).toBe(before + 2);
});

test("settings: why recording stopped for the session is shown by its toggle", () => {
  // review PRO-20: the `recorder` frame's `stopped` was stored and shown nowhere
  const { t } = board();
  act(() =>
    t.push({
      type: "recorder",
      sub: "main",
      on: false,
      stopped: "the log no longer matches the archive",
    } as ServerFrame),
  );
  key(",");
  const dialog = screen.getByRole("dialog", { name: "Settings" });
  expect(dialog.textContent).toContain("the log no longer matches the archive");
});

test("settings: a number is saved when the field is left with a whole number (BRD-20)", () => {
  const { sent } = board();
  key(",");
  const days = screen.getByLabelText("archive_days") as HTMLInputElement;
  const puts = () => sent.filter((f) => f.type === "settings_put");
  // emptied to type a new one: nothing saved while typing, nor when left empty
  fireEvent.change(days, { target: { value: "" } });
  fireEvent.change(days, { target: { value: "3" } });
  expect(puts()).toEqual([]);
  fireEvent.change(days, { target: { value: "" } });
  fireEvent.blur(days);
  expect(puts()).toEqual([]);
  expect(days.value).toBe("90"); // back to what it was
  // a negative number is refused too
  fireEvent.change(days, { target: { value: "-5" } });
  fireEvent.blur(days);
  expect(puts()).toEqual([]);
  // a whole number, then Enter: saved once
  fireEvent.change(days, { target: { value: "30" } });
  fireEvent.keyDown(days, { key: "Enter" });
  fireEvent.blur(days);
  expect(puts()).toEqual([
    { type: "settings_put", values: { archive_days: 30 } },
  ]);
  // follow-again takes 1 second at least: 0 is put back
  const follow = screen.getByLabelText(
    "follow_again_seconds",
  ) as HTMLInputElement;
  fireEvent.change(follow, { target: { value: "0" } });
  fireEvent.blur(follow);
  expect(puts()).toHaveLength(1);
});

test("sessions: a running session is followed, not replayed; Replay stays (FLW-4c, note 13)", () => {
  const { t, sent } = board();
  act(() =>
    t.push({
      type: "live",
      sessions: [{ id: "run1", cwd: "/Users/dev/api", state: "working" }],
    } as ServerFrame),
  );
  const row = (id: string) => ({
    id,
    started: "2026-11-24T10:00:01Z",
    last_update: null,
    project: "/Users/dev/api",
    title: id,
    turns: 1,
    cost: 0,
    size: 1024,
  });
  const open = () => {
    key("s");
    act(() =>
      t.push({
        type: "sessions",
        rows: [row("run1"), row("old1")],
      } as ServerFrame),
    );
  };
  const buttons = (id: string) =>
    Array.from(
      document.querySelectorAll(
        `[data-session="${id}"] .sessions-actions button`,
      ),
    ).map((b) => b.textContent);
  open();
  expect(buttons("run1")).toEqual(["Follow", "Replay"]);
  expect(buttons("old1")).toEqual(["Replay"]);
  // the row itself, or Follow: a live subscribe that locks, no replay
  // (the strip has a row for it too: the table's row here)
  fireEvent.click(document.querySelector('tr[data-session="run1"]')!);
  expect(sent.filter((f) => f.type === "replay")).toEqual([]);
  expect(sent.filter((f) => f.type === "subscribe").pop()).toEqual({
    type: "subscribe",
    sub: "main",
    project: null,
    session: "run1",
    history: "all",
  });
  expect(useBoard.getState().pinned).toBeNull(); // following is not locking (2026-12-09)
  expect(useUi.getState().screen).toBeNull();
  // Replay on the running one replays it
  open();
  fireEvent.click(screen.getAllByText("Replay")[0]);
  expect(sent.filter((f) => f.type === "replay").pop()).toEqual({
    type: "replay",
    sub: "main",
    session: "run1",
    speed: 10,
  });
});
