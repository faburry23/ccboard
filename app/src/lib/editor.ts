// Open in editor (phase 9.4b): a file at a line, through the editor's own URL scheme. The
// setting `editor_url` holds a template with {path}, {line} and {project}; only the schemes
// below are ever opened (the server refuses any other one too).
import { notify } from "./notice";
import { useBoard } from "../store/store";
import { useUi } from "../store/ui";
import type { BoardApi } from "../shell/context";
import { inApp } from "../transport/live";
import { hint } from "./keys";

/** The editors offered in the settings, with their templates. */
export const EDITORS: Record<string, string> = {
  "VS Code": "vscode://file/{path}:{line}",
  Cursor: "cursor://file/{path}:{line}",
  Zed: "zed://file/{path}:{line}",
  JetBrains:
    "jetbrains://idea/navigate/reference?project={project}&path={path}:{line}",
};

/** The schemes "open in editor" may use (the same list as the server's). */
export const EDITOR_SCHEMES = [
  "vscode",
  "vscode-insiders",
  "cursor",
  "zed",
  "jetbrains",
];

/** A path for a URL: each part percent-encoded, the slashes kept. */
function encodePath(path: string): string {
  return path.split("/").map(encodeURIComponent).join("/");
}

/** The URL that opens `path` at `line`, or null when the template is empty or its
 * scheme is not one of the editors'. */
export function editorUrl(
  template: string,
  path: string,
  line: number,
  project = "",
): string | null {
  const t = template.trim();
  const scheme = /^([a-z][a-z0-9+.-]*):/i.exec(t)?.[1]?.toLowerCase();
  if (!t || !scheme || !EDITOR_SCHEMES.includes(scheme)) return null;
  // a leading slash is already in vscode://file/{path}
  const p = t.includes("://file/")
    ? encodePath(path).replace(/^\//, "")
    : encodePath(path);
  return t
    .split("{path}")
    .join(p)
    .split("{line}")
    .join(String(Math.max(1, Math.floor(line))))
    .split("{project}")
    .join(encodeURIComponent(project));
}

/** The first line a hunk changes in the new file (for diffs). */
export function firstChanged(hunk: {
  new_start: number;
  lines: string[];
}): number {
  let n = hunk.new_start;
  for (const l of hunk.lines) {
    if (l.startsWith("+") || l.startsWith("-")) return Math.max(1, n);
    if (l.startsWith(" ")) n += 1;
  }
  return Math.max(1, hunk.new_start);
}

/** Open `path` at `line` in the editor the settings name; says how to set one if none. */
export function openInEditor(api: BoardApi, path: string, line = 1): void {
  const template = String(useBoard.getState().settings.editor_url ?? "");
  const cwd = String(useBoard.getState().session?.cwd ?? "");
  const project = cwd.split("/").filter(Boolean).pop() ?? "";
  const url = editorUrl(template, path, line, project);
  if (!url) {
    const keys = useUi.getState().keys;
    notify(
      template
        ? "that editor address is not one ccboard opens"
        : `no editor set: Settings (${hint("settings", keys)}) → Open in editor`,
    );
    return;
  }
  if (inApp()) api.send({ type: "shell", action: "open_url", args: { url } });
  else window.open(url);
  notify(`opening ${path.split("/").pop()} in the editor`);
}
