// How each slice's snapshot holds its entries, so deltas can be applied the same way
// for every slice: keyed slices become { byKey, order, rest }; whole slices stay as
// sent (they only ever get "set").
import type { DeltaOp, SliceName } from "./types";

export interface Keyed<T = Record<string, unknown>> {
  byKey: Record<string, T>;
  order: string[];
  /** The snapshot's other fields (counts and the like). */
  rest: Record<string, unknown>;
}

type Shape =
  | { kind: "map"; field: string }
  | {
      kind: "listIn";
      field: string;
      key: (e: Record<string, unknown>, i: number) => string;
    }
  | { kind: "whole" };

const by =
  (name: string) =>
  (e: Record<string, unknown>): string =>
    String(e[name]);
const index = (_e: unknown, i: number): string => String(i);

/** Where each slice keeps its entries (the Rust snapshots in crates/core/src/state). */
export const SHAPES: Record<SliceName, Shape> = {
  turns: { kind: "map", field: "turns" },
  calls: { kind: "listIn", field: "calls", key: by("id") },
  files: { kind: "map", field: "files" },
  diffs: { kind: "listIn", field: "diffs", key: by("call_id") },
  tests: { kind: "listIn", field: "runs", key: by("call_id") },
  todos: { kind: "whole" },
  cost: { kind: "whole" },
  context: { kind: "whole" },
  questions: { kind: "whole" },
  background: { kind: "listIn", field: "tasks", key: by("task_id") },
  errors: { kind: "whole" },
  web: { kind: "listIn", field: "entries", key: by("call_id") },
  git: { kind: "whole" },
  timing: { kind: "map", field: "turns" },
  findings: { kind: "listIn", field: "findings", key: index },
};

export type SliceValue = Keyed | Record<string, unknown> | null;

function keyedFrom(
  entries: [string, Record<string, unknown>][],
  rest: Record<string, unknown>,
): Keyed {
  const byKey: Record<string, Record<string, unknown>> = {};
  const order: string[] = [];
  for (const [k, v] of entries) {
    byKey[k] = v;
    order.push(k);
  }
  return { byKey, order, rest };
}

/** A slice's snapshot as the store keeps it. */
export function fromSnapshot(name: SliceName, snapshot: unknown): SliceValue {
  const shape = SHAPES[name];
  if (snapshot == null) return null;
  if (shape.kind === "whole") return snapshot as Record<string, unknown>;
  const obj = { ...(snapshot as Record<string, unknown>) };
  const inner = obj[shape.field];
  delete obj[shape.field];
  if (shape.kind === "map") {
    return keyedFrom(
      Object.entries((inner as Record<string, Record<string, unknown>>) ?? {}),
      obj,
    );
  }
  const list = (inner as Record<string, unknown>[]) ?? [];
  return keyedFrom(
    list.map((e, i) => [shape.key(e, i), e]),
    obj,
  );
}

/** A slice after one delta (a new object; the old one is untouched). */
export function applyDelta(
  name: SliceName,
  current: SliceValue,
  delta: DeltaOp,
): SliceValue {
  if (delta.op === "set") return fromSnapshot(name, delta.value);
  if (SHAPES[name].kind === "whole") return current;
  const keyed: Keyed = (current as Keyed) ?? { byKey: {}, order: [], rest: {} };
  if (delta.op === "remove") {
    const byKey = { ...keyed.byKey };
    delete byKey[delta.key];
    return {
      ...keyed,
      byKey,
      order: keyed.order.filter((k) => k !== delta.key),
      // a capped slice's running total of dropped entries (additions.md 9.2)
      rest:
        delta.dropped == null
          ? keyed.rest
          : { ...keyed.rest, dropped: delta.dropped },
    };
  }
  const known = delta.key in keyed.byKey;
  return {
    ...keyed,
    byKey: {
      ...keyed.byKey,
      [delta.key]: delta.value as Record<string, unknown>,
    },
    order: known ? keyed.order : [...keyed.order, delta.key],
  };
}

/** A keyed slice's entries, in order. */
export function entries<T = Record<string, unknown>>(slice: SliceValue): T[] {
  const keyed = slice as Keyed<T> | null;
  if (!keyed || !keyed.order) return [];
  return keyed.order.map((k) => keyed.byKey[k]);
}
