// Side by side (phase 9.4c): a unified hunk as rows of two columns, the old file on the
// left and the new on the right. Deletions pair with the insertions that follow them, in
// order; what is left over has one side only. Pure, so it is tested alone.

export interface Side {
  no: number;
  text: string;
}

export interface SideRow {
  left?: Side;
  right?: Side;
  /** ctx: the same both sides; change: a deletion paired with an insertion; del, add:
   * one side; hunk: the hunk's header. */
  kind: "ctx" | "change" | "del" | "add" | "hunk";
}

export interface UnifiedHunk {
  old_start: number;
  new_start: number;
  lines: string[];
}

export function sideBySide(hunks: UnifiedHunk[]): SideRow[] {
  const rows: SideRow[] = [];
  for (const h of hunks) {
    rows.push({ kind: "hunk" });
    let [o, n] = [h.old_start, h.new_start];
    let dels: Side[] = [];
    let adds: Side[] = [];
    const flush = () => {
      const pairs = Math.max(dels.length, adds.length);
      for (let i = 0; i < pairs; i++) {
        const left = dels[i];
        const right = adds[i];
        rows.push({
          left,
          right,
          kind: left && right ? "change" : left ? "del" : "add",
        });
      }
      dels = [];
      adds = [];
    };
    for (const line of h.lines) {
      const sign = line.slice(0, 1);
      const text = line.slice(1);
      if (sign === "-") {
        if (adds.length) flush(); // a new block: deletions come first
        dels.push({ no: o++, text });
      } else if (sign === "+") adds.push({ no: n++, text });
      else if (sign === " ") {
        flush();
        rows.push({
          left: { no: o++, text },
          right: { no: n++, text },
          kind: "ctx",
        });
      }
      // "\ No newline at end of file": nothing to show side by side
    }
    flush();
  }
  return rows;
}
