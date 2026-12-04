import { expect, test } from "vitest";

import { duration, localDay, localTime, money, size } from "./format";

test("durations, sizes, money", () => {
  expect(duration(null)).toBe("");
  expect(duration(640)).toBe("640ms");
  expect(duration(1500)).toBe("1.5s");
  expect(duration(95_000)).toBe("1m35s");
  expect(duration(3 * 3600_000 + 5 * 60_000)).toBe("3h05m");
  expect(size(18234)).toBe("17.8KB");
  expect(size(16 * 1024 ** 3)).toBe("16.0GB");
  expect(money(4.2)).toBe("$4.20");
});

test("localDay is the calendar day where the user is", () => {
  // 23:30 local on 5 January: the UTC day may already be the 6th
  expect(localDay(new Date(2026, 0, 5, 23, 30).getTime())).toBe("2026-01-05");
  expect(localDay(new Date(2026, 11, 2, 0, 10).getTime())).toBe("2026-12-02");
});

test("localTime is the day and time where the user is, to the minute (BRD-8)", () => {
  // 22:30 local on 2 December: in UTC-3 that is already 01:30 on the 3rd
  expect(localTime(new Date(2026, 11, 2, 22, 30, 59).getTime())).toBe(
    "2026-12-02 22:30",
  );
  expect(localTime(new Date(2026, 0, 5, 7, 5).getTime())).toBe(
    "2026-01-05 07:05",
  );
});
