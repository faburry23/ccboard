// Vitest setup. jsdom has no canvas: without this stub every pane that draws (cost,
// system, plot, the games) prints "Not implemented: HTMLCanvasElement.prototype.getContext"
// and hides real failures in the noise (review.md B.13). The panes already handle a null
// context (they draw nothing).
HTMLCanvasElement.prototype.getContext = (() =>
  null) as unknown as typeof HTMLCanvasElement.prototype.getContext;
