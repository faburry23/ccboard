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
