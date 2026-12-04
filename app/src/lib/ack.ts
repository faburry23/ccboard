// "Seen" entries of a pane (errors, tasks): the owner clears what is on screen (c) and
// from then on the pane shows only what is new, so a glance at a second monitor means
// something (2026-12-01). Kept in the settings under `ack:<pane>:<session>`, so a restart
// keeps it; those keys stay out of the settings file (store::config::kept, keptSetting),
// and go when retention removes their session (store::settings::drop_acks).
import { useCallback, useMemo } from "react";

import { useBoardApi } from "../shell/context";
import { useBoard } from "../store/store";

/** The settings key for a pane's seen entries in a session. */
export const ackKey = (pane: string, session: string) =>
  `ack:${pane}:${session}`;

export function useAck(pane: string): {
  seen: Set<string>;
  ack(ids: string[]): void;
  unack(): void;
} {
  const api = useBoardApi();
  const session = useBoard((s) => s.session?.id ?? "");
  const key = ackKey(pane, session);
  const raw = useBoard((s) => s.settings[key]);
  const seen = useMemo(
    () => new Set(Array.isArray(raw) ? raw.map(String) : []),
    [raw],
  );
  const save = useCallback(
    (next: string[]) => {
      if (!session) return;
      useBoard.setState((s) => ({ settings: { ...s.settings, [key]: next } }));
      api.send({ type: "settings_put", values: { [key]: next } });
    },
    [api, key, session],
  );
  return {
    seen,
    ack: (ids) => {
      const next = new Set(seen);
      for (const id of ids) next.add(id);
      if (next.size !== seen.size) save([...next]);
    },
    unack: () => seen.size && save([]),
  };
}
