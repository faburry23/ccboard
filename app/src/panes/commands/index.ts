import { createElement } from "react";

import { entries } from "../../store/slices";
import type { BoardState } from "../../store/store";
import { definePane } from "../definePane";
import { FAILED, useCalls, type Call } from "./data";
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

/** Red edge: Claude waits for approval, or a dangerous command is running. */
function alert(s: BoardState): boolean {
  if (s.status?.state === "needs_approval") return true;
  return entries<Call>(s.slices.calls ?? null).some(
    (c) => c.status === "running" && c.risk === "Danger",
  );
}

export default definePane({ manifest, Tile, Full, Counters, alert });
