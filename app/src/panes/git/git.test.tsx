import { afterEach, expect, test } from "vitest";

import type { ServerFrame } from "../../store/types";
import { FULL, TILE, reset, showPane, texts } from "../../test/board";
import { shortStat } from ".";

afterEach(reset);

// the git slice's shape (crates/core/src/state/git.rs) for a repository
const repo: ServerFrame = {
  type: "state",
  sub: "main",
  slice: "git",
  delta: {
    op: "set",
    value: {
      ok: true,
      error: "",
      branch: "main",
      ahead: 1,
      behind: 0,
      dirty: [
        { status: " M", path: "/Users/dev/demo/hello.py", claude: true },
        { status: "??", path: "/Users/dev/demo/notes.txt", claude: false },
      ],
      commits: [
        {
          hash: "3f2a9c1",
          time: "2026-11-24T10:05:00+00:00",
          subject: "Fix the greeting",
          stat: "1 file changed, 1 insertion(+), 1 deletion(-)",
        },
      ],
    },
  },
};

test("tile: a folder that is not a repository says so", () => {
  showPane("git", TILE);
  expect(document.querySelector(".pane-body")?.textContent).toBe(
    "not a git repository",
  );
});

test("tile and full for a repository", () => {
  showPane("git", TILE, [repo]);
  expect(texts(".git-tile > div")).toEqual([
    "branch main ↑1 ↓0",
    "2 uncommitted · 1 ✎ claude",
    "1 commit this session",
  ]);
  reset();
  showPane("git", FULL, [repo]);
  expect(texts(".git-row")).toEqual([
    " M hello.py ✎ claude",
    "?? notes.txt",
    "3f2a9c1 " +
      document.querySelectorAll(".git-row")[2].children[1].textContent +
      "Fix the greeting 1 file, 1+, 1-",
  ]);
  expect(shortStat("2 files changed, 10 insertions(+), 3 deletions(-)")).toBe(
    "2 files, 10+, 3-",
  );
});

test("a capped list counts every uncommitted file (review STA-2)", () => {
  // the core sends at most 1,000 rows and the count of all of them
  const capped = structuredClone(repo) as typeof repo & {
    delta: { value: Record<string, unknown> };
  };
  capped.delta.value.dirty_count = 1_500;
  showPane("git", TILE, [capped]);
  expect(texts(".git-tile > div")[1]).toBe("1500 uncommitted · 1 ✎ claude");
  reset();
  showPane("git", FULL, [capped]);
  expect(document.querySelector(".git-sub")?.textContent).toBe(
    "uncommitted (1500)",
  );
  expect(
    document.querySelector('[data-block="dirty"] > :last-child')?.textContent,
  ).toBe("… 1498 more");
});

test("26 uncommitted files: the list scrolls and the commits still show (PAN-11)", () => {
  const value = (repo as { delta: { value: Record<string, unknown> } }).delta
    .value;
  const many: ServerFrame = {
    ...repo,
    delta: {
      op: "set",
      value: {
        ...value,
        dirty: Array.from({ length: 26 }, (_, i) => ({
          status: " M",
          path: `/Users/dev/demo/f${i}.py`,
          claude: false,
        })),
      },
    },
  } as ServerFrame;
  showPane("git", { w: 900, h: 600 }, [many]);
  const dirty = document.querySelector<HTMLElement>('[data-block="dirty"]')!;
  expect(dirty).not.toBeNull();
  expect(document.querySelector('[data-block="commits"]')).not.toBeNull();
  // the list keeps its height and scrolls in it
  expect(dirty.style.overflowY).toBe("auto");
  expect(parseFloat(dirty.style.maxHeight)).toBeLessThan(26 * 20);
});
