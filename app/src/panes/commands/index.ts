import { createElement } from "react";

import { definePane } from "../definePane";
import { FAILED, useCalls } from "./data";
import { Full } from "./Full";
import { manifest } from "./manifest";
import { Tile } from "./Tile";

/** "3 ✗": failed commands. */
function Counters() {
  const failed = useCalls().filter((c) => FAILED.includes(c.status)).length;
  return failed
    ? createElement("span", { className: "status-error" }, `${failed} ✗`)
    : null;
}

export default definePane({ manifest, Tile, Full, Counters });
