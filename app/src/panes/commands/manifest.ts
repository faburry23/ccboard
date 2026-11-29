import { DEFAULT_KEYS } from "../../lib/keys";
import type { PaneManifest } from "../types";

export const manifest: PaneManifest = {
  id: "commands",
  title: "Commands",
  kind: "passive",
  slices: ["calls", "status", "events"],
  tile: false,
  keys: DEFAULT_KEYS.filter(
    (k) => k.id === "failures_only" || k.id === "expand" || k.id === "sync",
  ),
};
