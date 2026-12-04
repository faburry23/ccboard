import { act, fireEvent, render } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";

import frames from "../../../../tests/fixtures/frames/mixed.json";
import { BoardContext } from "../../shell/context";
import { Shell, paneAction } from "../../shell/Shell";
import { useBoard } from "../../store/store";
import type { ClientFrame, ServerFrame } from "../../store/types";
import { useUi } from "../../store/ui";
import { FULL, TILE, reset, showPane } from "../../test/board";
import { attach } from "../../transport/connect";
import { FakeTransport } from "../../transport/fake";
import { stamp } from ".";

afterEach(() => {
  vi.useRealTimers();
  reset();
});

const notes: ServerFrame = {
  type: "notes",
  sub: "main",
  text: "first idea\n\n## 10:02 · turn 2\n\nthe login expired",
};

test("tile: the last entry's first line and the bookmark count", () => {
  showPane("notes", TILE, [
    notes,
    { type: "marks", sub: "main", turns: [1, 3] },
  ]);
  expect(
    Array.from(document.querySelectorAll(".notes-tile > div")).map(
      (d) => d.textContent,
    ),
  ).toEqual(["10:02 · turn 2", "the login expired", "2 bookmarks"]);
});

function editor(): { sent: ClientFrame[]; t: FakeTransport } {
  const sent: ClientFrame[] = [];
  const t = new FakeTransport([...(frames as ServerFrame[]), notes]);
  attach(t);
  t.connect();
  useUi.setState({ tree: { view: "notes" }, focused: "" });
  render(
    <BoardContext.Provider
      value={{
        send: (f) => void sent.push(f),
        copy: () => {},
        history: async () => [],
      }}
    >
      <Shell sizes={{ "": FULL }} />
    </BoardContext.Provider>,
  );
  return { sent, t };
}

test("full: the saved notes, autosave a second after typing, the notes are asked for", () => {
  vi.useFakeTimers();
  const { sent } = editor();
  expect(sent.map((f) => f.type)).toContain("notes_get");
  const area = document.querySelector<HTMLTextAreaElement>(".notes-editor")!;
  expect(area.value).toBe(notes.type === "notes" ? notes.text : "");
  fireEvent.change(area, { target: { value: "first idea, changed" } });
  expect(document.querySelector(".notes-head")?.textContent).toContain(
    "saving…",
  );
  act(() => void vi.advanceTimersByTime(999));
  expect(sent.filter((f) => f.type === "notes_set")).toEqual([]);
  act(() => void vi.advanceTimersByTime(2));
  expect(sent.filter((f) => f.type === "notes_set")).toEqual([
    {
      type: "notes_set",
      sub: "main",
      session: "mixed",
      text: "first idea, changed",
    },
  ]);
  expect(document.querySelector(".notes-head")?.textContent).toContain("saved");
});

test("full: Ctrl+n adds a timestamped entry; bookmarks are listed and select", () => {
  const at = new Date(2026, 10, 28, 14, 5); // the time the entry is stamped with
  vi.useFakeTimers();
  vi.setSystemTime(at);
  editor();
  act(() =>
    useBoard.setState({
      marks: [2],
      markList: [{ turn: 2, line: 33, label: "Login expired" }],
    }),
  );
  act(() => paneAction("new_entry", ""));
  const area = document.querySelector<HTMLTextAreaElement>(".notes-editor")!;
  expect(area.value.endsWith(`\n\n${stamp(at, 3)}\n\n`)).toBe(true);
  expect(stamp(at, 3)).toBe("## 14:05 · turn 3");
  expect(document.querySelector(".notes-mark")?.textContent).toBe(
    "★ turn 2 Login expired",
  );
  fireEvent.click(document.querySelector(".notes-mark")!);
  expect(useBoard.getState().selection).toMatchObject({ turn: 2, seq: 33 });
});

test("a switch inside the save window writes nothing to the new session (review PAN-1)", () => {
  vi.useFakeTimers();
  const { sent, t } = editor();
  const area = () =>
    document.querySelector<HTMLTextAreaElement>(".notes-editor")!;
  fireEvent.change(area(), { target: { value: "typed in mixed" } });
  act(() => void vi.advanceTimersByTime(500));
  // the board follows another session before the save goes out
  const session = (frames as ServerFrame[]).find((f) => f.type === "session")!;
  act(() =>
    t.push({
      ...session,
      session: { ...(session as { session: object }).session, id: "other" },
      switched: true,
    } as ServerFrame),
  );
  act(() => void vi.advanceTimersByTime(2_000));
  expect(sent.filter((f) => f.type === "notes_set")).toEqual([]);
  expect(sent.filter((f) => f.type === "notes_get").length).toBe(2);
  // the new session's notes replace the old text, which is no edit in progress
  act(() => t.push({ type: "notes", sub: "main", text: "other's notes" }));
  expect(area().value).toBe("other's notes");
  expect(document.querySelector(".notes-head")?.textContent).toContain("saved");
});

test("a session switch during the autosave saves the text to neither session (PAN-25)", () => {
  vi.useFakeTimers();
  try {
    const { sent, t } = editor();
    const area = document.querySelector<HTMLTextAreaElement>(".notes-editor")!;
    fireEvent.change(area, { target: { value: "typed for mixed" } });
    // the board moves to another session before the save
    act(() =>
      t.push({
        type: "session",
        sub: "main",
        switched: true,
        session: { id: "other", path: "other.jsonl", cwd: "/Users/dev/api" },
        meta: {},
      } as unknown as ServerFrame),
    );
    act(() => void vi.advanceTimersByTime(5000));
    expect(
      sent.filter(
        (f) =>
          f.type === "notes_set" &&
          (f as { text?: string }).text === "typed for mixed",
      ),
    ).toEqual([]);
  } finally {
    vi.useRealTimers();
  }
});
