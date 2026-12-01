// The rule between turns in a list pane (the reference's TurnRule): "turn N" and the
// prompt's first words, so a long list says where one turn ends and the next starts.
import { entries } from "../store/slices";
import { useBoard } from "../store/store";

/** The first words of a turn's prompt, from the turns slice. */
export function usePreview(): (turn: number) => string {
  const turns = useBoard((s) => s.slices.turns ?? null);
  return (turn) =>
    String(
      entries<{ turn: number; preview?: string }>(turns).find(
        (t) => t.turn === turn,
      )?.preview ?? "",
    ).slice(0, 120);
}

/** The turn of the first row on screen, fixed above the list while it scrolls (the owner,
 * 2026-12-01: long outputs lost the turn). Shown by the pane when that row is not the first
 * of its turn, so it never doubles the bar still on screen. */
export function TurnHead({
  turn,
  preview,
  onSelect,
}: {
  /** None: the head is there but empty, so the list below never changes height. */
  turn: number | null;
  preview: string;
  onSelect?(): void;
}) {
  if (turn == null) return <div className="turn-head empty" aria-hidden />;
  return (
    <div className="turn-head" data-turn={turn} onClick={onSelect}>
      <strong>turn {turn}</strong> <em className="dim">{preview}</em>
    </div>
  );
}

/** A click on the bar selects the start of the turn (additions.md 1.2). */
export function TurnBar({
  turn,
  preview,
  onSelect,
}: {
  turn: number;
  preview: string;
  onSelect?(): void;
}) {
  return (
    <div className="turn-bar" data-turn={turn} onClick={onSelect}>
      <strong>turn {turn}</strong> <em className="dim">{preview}</em>
    </div>
  );
}
