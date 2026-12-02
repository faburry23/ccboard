import { expect, test } from "vitest";

import {
  MARKS,
  ON_MARKS,
  SURFACES,
  TEXT,
  TOKENS,
  contrast,
  resolveTheme,
} from "./theme";

test("the system theme is followed unless one is chosen", () => {
  expect(resolveTheme("system", true)).toBe("dark");
  expect(resolveTheme("system", false)).toBe("light");
  expect(resolveTheme("light", true)).toBe("light");
});

test("every text colour reaches 4.5:1 on every surface", () => {
  const below: string[] = [];
  for (const theme of ["dark", "light"] as const) {
    for (const text of TEXT) {
      const worst = Math.min(
        ...SURFACES.map((s) => contrast(TOKENS[theme][text], TOKENS[theme][s])),
      );
      if (worst < 4.5) below.push(`${theme} ${text}`);
    }
  }
  // Appendix C: every text colour on every surface (owner, 2026-11-28)
  expect(below).toEqual([]);
  expect(contrast("#000000", "#FFFFFF")).toBeCloseTo(21, 5);
});

test("text on a find match reaches 4.5:1 in both themes (9.9a)", () => {
  const below: string[] = [];
  for (const theme of ["dark", "light"] as const)
    for (const mark of MARKS)
      for (const text of ON_MARKS)
        if (contrast(TOKENS[theme][text], TOKENS[theme][mark]) < 4.5)
          below.push(`${theme} ${text} on ${mark}`);
  expect(below).toEqual([]);
});
