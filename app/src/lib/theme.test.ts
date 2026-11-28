import { expect, test } from "vitest";

import { SURFACES, TEXT, TOKENS, contrast, resolveTheme } from "./theme";

test("the system theme is followed unless one is chosen", () => {
  expect(resolveTheme("system", true)).toBe("dark");
  expect(resolveTheme("system", false)).toBe("light");
  expect(resolveTheme("light", true)).toBe("light");
});

test("text colours on every surface: which reach 4.5:1", () => {
  const below: string[] = [];
  for (const theme of ["dark", "light"] as const) {
    for (const text of TEXT) {
      const worst = Math.min(
        ...SURFACES.map((s) => contrast(TOKENS[theme][text], TOKENS[theme][s])),
      );
      if (worst < 4.5) below.push(`${theme} ${text}`);
    }
  }
  // Appendix C as written: the main text passes; these do not and wait for the owner's
  // choice of values (TODO.md). The list makes any change visible.
  expect(below).toEqual([
    "dark --fg-dim",
    "dark --state-idle",
    "light --fg-dim",
    "light --state-yours",
    "light --state-approval",
    "light --state-input",
    "light --state-idle",
    "light --find-claim",
    "light --accent",
  ]);
  expect(contrast("#000000", "#FFFFFF")).toBeCloseTo(21, 5);
});
