// A fake board on the other end of the channel.
import type { Channel } from "../src/index";

export function fakeBoard() {
  const sent: Record<string, unknown>[] = [];
  let handler: ((m: unknown) => void) | null = null;
  const channel: Channel = {
    post: (m) => void sent.push(m),
    listen: (h) => {
      handler = h;
      return () => (handler = null);
    },
  };
  const say = (m: Record<string, unknown>) => handler?.({ ccboard: 1, ...m });
  const init = (extra: Record<string, unknown> = {}) =>
    say({
      type: "init",
      pane: "letter-count",
      props: {
        mode: "full",
        size: { w: 600, h: 400 },
        visible: true,
        focused: false,
        zoomed: false,
        selection: null,
        filter: "",
        following: true,
      },
      slices: { turns: { entries: [{ turn: 1 }] } },
      events: [],
      status: { state: "working", doing: "" },
      session: { id: "s1" },
      ...extra,
    });
  return { channel, sent, say, init };
}

export const tick = () => new Promise((r) => setTimeout(r, 0));
