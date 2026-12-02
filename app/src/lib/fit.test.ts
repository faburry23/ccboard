import { expect, test } from "vitest";

import { TITLE_ROW, fit, type Block } from "./fit";

const blocks: Block[] = [
  { key: "total", h: 40 },
  { key: "bar", h: (w) => (w > 400 ? 20 : 40) },
  { key: "table", h: 200 },
];
const at = (h: number, w = 300) => fit({ w, h: h + TITLE_ROW }, blocks);

test("fit: the blocks that fit from the top, the first always", () => {
  expect(at(10)).toEqual(["total"]); // too small even for it: still shown
  expect(at(60)).toEqual(["total"]);
  expect(at(80)).toEqual(["total", "bar"]);
  expect(at(279)).toEqual(["total", "bar"]);
  expect(at(280)).toEqual(["total", "bar", "table"]);
  // a height by width: wider, the bar is shorter and the table fits sooner
  expect(at(260, 600)).toEqual(["total", "bar", "table"]);
  expect(at(260, 300)).toEqual(["total", "bar"]);
});

test("fit: nothing after the first block that does not fit; a min lets a list in", () => {
  const list: Block[] = [
    { key: "a", h: 50 },
    { key: "big", h: 500 },
    { key: "small", h: 10 },
  ];
  expect(fit({ w: 300, h: 100 + TITLE_ROW }, list)).toEqual(["a"]);
  const scrolls: Block[] = [
    { key: "a", h: 50 },
    { key: "list", h: 500, min: 40 },
    { key: "after", h: 10 },
  ];
  // the list takes what is left; nothing remains for the block after it
  expect(fit({ w: 300, h: 100 + TITLE_ROW }, scrolls)).toEqual(["a", "list"]);
});
