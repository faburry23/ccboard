import { expect, test } from "vitest";

import { sideBySide } from "./side";

test("a pure insert, a pure delete, and a change with unequal sides (phase 9.4c)", () => {
  const rows = sideBySide([
    { old_start: 1, new_start: 1, lines: [" a", "+b", "+c", " d"] },
    { old_start: 10, new_start: 12, lines: [" x", "-y", "-z", " w"] },
    {
      old_start: 20,
      new_start: 20,
      lines: [" p", "-q1", "-q2", "-q3", "+r1", "\\ No newline at end of file"],
    },
  ]);
  const plain = rows.map((r) => [
    r.kind,
    r.left ? `${r.left.no}:${r.left.text}` : "",
    r.right ? `${r.right.no}:${r.right.text}` : "",
  ]);
  expect(plain).toEqual([
    ["hunk", "", ""],
    ["ctx", "1:a", "1:a"],
    ["add", "", "2:b"],
    ["add", "", "3:c"],
    ["ctx", "2:d", "4:d"],
    ["hunk", "", ""],
    ["ctx", "10:x", "12:x"],
    ["del", "11:y", ""],
    ["del", "12:z", ""],
    ["ctx", "13:w", "13:w"],
    ["hunk", "", ""],
    ["ctx", "20:p", "20:p"],
    ["change", "21:q1", "21:r1"],
    ["del", "22:q2", ""],
    ["del", "23:q3", ""],
  ]);
});
