// The screens over the board (PLAN 3.6): settings (with the keys editor), sessions
// (archived sessions, opened as a replay), export. Escape or the key that opened one
// closes it. They talk to the server through the shell's BoardApi, like the shell.
import { useEffect, useMemo, useRef, useState } from "react";

import {
  DEFAULT_KEYS,
  changesToStore,
  clash,
  current,
  hint,
  keyName,
  migrateKeys,
  shown,
} from "../lib/keys";
import { localTime, money, parseTs, size } from "../lib/format";
import { notify } from "../lib/notice";
import type { ThemeChoice } from "../lib/theme";
import { useBoard } from "../store/store";
import { useUi } from "../store/ui";
import { inApp } from "../transport/live";
import { useBoardApi } from "./context";
import { Help } from "./Help";
import { EDITORS } from "../lib/editor";
import { Search } from "./Search";
import {
  FOLLOW_CHOICES,
  ON_NEW_SESSION,
  ON_SESSION_END,
  RETURN_DEFAULT,
  RETURN_KEY,
  RETURN_ON_KEY,
  follow,
  followNewest,
  trace,
} from "./Strip";
import { DayView, type DayRow } from "./DayView";

/** PLAN section 12: the settings and their defaults. */
export const DEFAULTS: Record<string, unknown> = {
  theme: "system",
  density: "comfortable",
  font_sans: "",
  font_mono: "",
  ui_scale: 1,
  follow_again_seconds: 20,
  [ON_NEW_SESSION]: "ask",
  [ON_SESSION_END]: "ask",
  [RETURN_KEY]: RETURN_DEFAULT,
  [RETURN_ON_KEY]: true,
  "notify.approval": true,
  "notify.question": true,
  "notify.finished": true,
  "notify.finding": true,
  "notify.idle_minutes": 0,
  "notify.task": true,
  "notify.quiet_from": "",
  "notify.quiet_to": "",
  editor_url: "",
  webhook_url: "",
  launch_at_login: false,
  recording: true,
  archive_days: 90,
  archive_max_mb: 2000,
  "debug.keep_days": 7,
  "debug.keep_mb": 50,
  keys: {},
};

/** A setting's value now: what the server holds, else the default. */
export function setting<T>(values: Record<string, unknown>, key: string): T {
  return (key in values ? values[key] : DEFAULTS[key]) as T;
}

/** The board's own settings applied to the page (theme, density, follow, keys). */
export function applySettings(values: Record<string, unknown>): void {
  useUi.setState({
    theme: setting<ThemeChoice>(values, "theme"),
    density: setting<"comfortable" | "compact">(values, "density"),
    fontSans: String(setting(values, "font_sans") ?? ""),
    fontMono: String(setting(values, "font_mono") ?? ""),
    scale: clampScale(Number(setting(values, "ui_scale")) || 1),
    followAgainSeconds: Number(setting(values, "follow_again_seconds")) || 20,
    keys: migrateKeys(
      (setting<Record<string, string>>(values, "keys") ?? {}) as Record<
        string,
        string
      >,
    ),
  });
}

function useSave() {
  const api = useBoardApi();
  return (values: Record<string, unknown>) =>
    api.send({ type: "settings_put", values });
}

function KeysEditor() {
  const keys = useUi((s) => s.keys);
  const save = useSave();
  const [waiting, setWaiting] = useState<string | null>(null);
  const [why, setWhy] = useState<string | null>(null);
  const setKeys = (next: Record<string, string>) => {
    useUi.setState({ keys: next });
    save({ keys: next });
  };
  useEffect(() => {
    if (!waiting) return;
    const onKey = (e: KeyboardEvent) => {
      e.preventDefault();
      e.stopPropagation();
      if (e.key === "Escape") {
        setWaiting(null);
        return;
      }
      if (["Shift", "Control", "Alt", "Meta"].includes(e.key)) return;
      const name = keyName(e);
      const reason = clash(waiting, name, keys);
      if (reason) {
        setWhy(reason);
      } else {
        const next = changesToStore({ ...keys, [waiting]: name });
        useUi.setState({ keys: next });
        save({ keys: next });
        setWhy(null);
      }
      setWaiting(null);
    };
    window.addEventListener("keydown", onKey, true);
    return () => window.removeEventListener("keydown", onKey, true);
  }, [waiting, keys, save]);
  return (
    <div className="keys-editor">
      <h3>
        Keys{" "}
        {Object.keys(keys).length ? (
          <button type="button" onClick={() => setKeys({})}>
            all to defaults
          </button>
        ) : null}
      </h3>
      {why ? <div className="status-error keys-why">{why}</div> : null}
      <table>
        <tbody>
          {DEFAULT_KEYS.map((d) => (
            <tr key={d.id} data-key={d.id}>
              <td>{d.what}</td>
              <td className="dim">{d.scope}</td>
              <td>
                {d.fixed ? (
                  <kbd>{shown(current(d.id, keys))}</kbd>
                ) : (
                  <button type="button" onClick={() => setWaiting(d.id)}>
                    {waiting === d.id
                      ? "press a key…"
                      : shown(current(d.id, keys))}
                  </button>
                )}
                {!d.fixed && d.id in keys ? (
                  <button
                    type="button"
                    className="key-default"
                    onClick={() => {
                      const next = { ...keys };
                      delete next[d.id];
                      setKeys(next);
                    }}
                  >
                    default ({shown(d.key)})
                  </button>
                ) : null}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
    </div>
  );
}

/** The fonts (the owner, 2026-12-01): the bundled one, the system's, or any font installed
 * on the machine by name. The value is a CSS font-family list; "" is the default. */
export const FONTS: Record<"sans" | "mono", Record<string, string>> = {
  sans: {
    "Inter (bundled)": "",
    System: "system-ui, -apple-system, sans-serif",
  },
  mono: {
    "JetBrains Mono (bundled)": "",
    "System (SF Mono, Menlo)": "ui-monospace, Menlo, monospace",
  },
};

function FontPicker({
  kind,
  value,
  onChange,
}: {
  kind: "sans" | "mono";
  value: string;
  onChange(v: string): void;
}) {
  const presets = FONTS[kind];
  const named = Object.entries(presets).find(([, v]) => v === value)?.[0];
  const [custom, setCustom] = useState(named == null);
  const shown = custom ? "custom" : named;
  return (
    <>
      <select
        aria-label={`font_${kind}`}
        value={shown}
        onChange={(e) => {
          const v = e.target.value;
          setCustom(v === "custom");
          if (v !== "custom") onChange(presets[v]);
        }}
      >
        {[...Object.keys(presets), "custom"].map((k) => (
          <option key={k}>{k}</option>
        ))}
      </select>
      {shown === "custom" ? (
        <TextField
          name={`font_${kind}_custom`}
          placeholder={
            kind === "sans"
              ? "a font installed here, e.g. Avenir"
              : "e.g. Fira Code"
          }
          value={value}
          onSave={onChange}
        />
      ) : null}
    </>
  );
}

/** The editor for "open in editor" (phase 9.4b): a preset, or a template of your own. */
function EditorPicker({
  value,
  onChange,
}: {
  value: string;
  onChange(v: string): void;
}) {
  const preset =
    value === ""
      ? "off"
      : (Object.entries(EDITORS).find(([, t]) => t === value)?.[0] ?? "custom");
  const [custom, setCustom] = useState(preset === "custom");
  const shown = custom ? "custom" : preset;
  return (
    <>
      <select
        aria-label="editor"
        value={shown}
        onChange={(e) => {
          const v = e.target.value;
          setCustom(v === "custom");
          if (v === "off") onChange("");
          else if (v !== "custom") onChange(EDITORS[v]);
        }}
      >
        {["off", ...Object.keys(EDITORS), "custom"].map((k) => (
          <option key={k}>{k}</option>
        ))}
      </select>
      {shown === "custom" ? (
        <TextField
          name="editor_url"
          placeholder="vscode://file/{path}:{line}"
          value={value}
          onSave={onChange}
        />
      ) : null}
    </>
  );
}

/** A text setting, saved when the field is left (or Enter) and changed, trimmed: as
 * `NumberField`, not a `settings_put` per keystroke (review BRD-29). */
function TextField({
  name,
  value,
  placeholder,
  onSave,
}: {
  name: string;
  value: string;
  placeholder: string;
  onSave(v: string): void;
}) {
  return (
    <input
      key={value} // a value changed elsewhere shows
      aria-label={name}
      placeholder={placeholder}
      defaultValue={value}
      onBlur={(e) => {
        const v = e.target.value.trim();
        if (v !== value) onSave(v);
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur();
      }}
    />
  );
}

/** Whether a setting travels in the settings file (as crates/core store::config::kept). */
export const keptSetting = (k: string) =>
  !k.startsWith("pane:") &&
  !k.startsWith("ack:") &&
  !(k.startsWith("games.") && k.endsWith(".best"));

/** Save `content` as `name`: the app's save dialog, or a download in a browser tab. */
function saveAs(
  api: ReturnType<typeof useBoardApi>,
  name: string,
  content: string,
) {
  if (inApp()) {
    api.send({ type: "shell", action: "save", args: { name, content } });
    notify(`saving ${name}: choose where`);
  } else download(name, content);
}

/** A picked file's text (FileReader: every browser and the test DOM have it). */
function readText(file: File): Promise<string> {
  return new Promise((resolve, reject) => {
    const r = new FileReader();
    r.onload = () => resolve(String(r.result ?? ""));
    r.onerror = () => reject(r.error);
    r.readAsText(file);
  });
}

/** Settings and saved layouts as a file (phase 9.5b): Export… builds it from the settings
 * and each layout (layouts_list, then layout_get for each name); Import… reads the file
 * you pick, here in the page, and sends settings_put and layout_put. */
/** How long Export… waits for the layouts it asked for: one that does not come (an error
 * for its name, a lost connection) left the button on "exporting…" (review BRD-22). */
export const EXPORT_WAIT_MS = 5000;

function ConfigFile() {
  const api = useBoardApi();
  const names = useBoard((s) => s.layouts);
  const layout = useBoard((s) => s.layout);
  const [want, setWant] = useState<string[] | null>(null);
  const got = useRef<Record<string, unknown>>({});
  const asked = useRef(false);
  const finish = (trees: Record<string, unknown>) => {
    const values = Object.fromEntries(
      Object.entries(useBoard.getState().settings).filter(([k]) =>
        keptSetting(k),
      ),
    );
    const file = { ccboard: 1, settings: values, layouts: trees };
    saveAs(api, "ccboard-settings.json", JSON.stringify(file, null, 2) + "\n");
    setWant(null);
  };
  useEffect(() => {
    if (!asked.current) return;
    asked.current = false;
    got.current = {};
    if (names.length === 0) finish({});
    else {
      setWant(names);
      for (const name of names) api.send({ type: "layout_get", name });
    }
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [names]);
  useEffect(() => {
    if (!want) return;
    const t = setTimeout(() => {
      const missing = want.filter((n) => !(n in got.current)).length;
      notify(
        `${missing} layout${missing === 1 ? "" : "s"} did not come: exported without`,
      );
      finish(got.current);
    }, EXPORT_WAIT_MS);
    return () => clearTimeout(t);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [want]);
  useEffect(() => {
    if (!want || !layout || !want.includes(layout.name)) return;
    got.current[layout.name] = layout.tree;
    if (want.every((n) => n in got.current)) finish(got.current);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [layout, want]);
  const pick = async (file: File | undefined) => {
    if (!file) return;
    let data: {
      ccboard?: number;
      settings?: Record<string, unknown>;
      layouts?: Record<string, unknown>;
    };
    try {
      data = JSON.parse(await readText(file));
    } catch {
      notify("that file is not JSON");
      return;
    }
    if (data?.ccboard !== 1) {
      notify('not a ccboard settings file (no "ccboard": 1)');
      return;
    }
    const values = Object.fromEntries(
      Object.entries(data.settings ?? {}).filter(([k]) => keptSetting(k)),
    );
    const trees = Object.entries(data.layouts ?? {});
    if (Object.keys(values).length) {
      api.send({ type: "settings_put", values });
      const next = { ...useBoard.getState().settings, ...values };
      applySettings(next);
      useBoard.setState({ settings: next });
    }
    for (const [name, tree] of trees)
      api.send({ type: "layout_put", name, tree });
    notify(
      `imported ${Object.keys(values).length} settings and ${trees.length} layouts`,
    );
  };
  return (
    <p>
      Settings and layouts as a file:{" "}
      <button
        type="button"
        disabled={want != null}
        onClick={() => {
          asked.current = true;
          api.send({ type: "layouts_list" });
        }}
      >
        {want ? "exporting…" : "Export…"}
      </button>{" "}
      <label className="file-button">
        Import…{" "}
        <input
          type="file"
          accept="application/json,.json"
          aria-label="import settings"
          onChange={(e) => void pick(e.target.files?.[0])}
        />
      </label>
    </p>
  );
}

/** The text size stays between 50 % and 200 %, in whole tenths. */
export function clampScale(x: number): number {
  return Math.round(Math.min(2, Math.max(0.5, x)) * 10) / 10;
}

/** A whole-number setting, saved when the field is left (or Enter) with a whole number
 * of at least `min`; anything else puts the value back (review BRD-20: every keystroke
 * saved, and an emptied field saved 0, "no limit" for the archive). */
function NumberField({
  name,
  value,
  min,
  onSave,
}: {
  name: string;
  value: number;
  min: number;
  onSave(n: number): void;
}) {
  return (
    <input
      key={value} // a value changed elsewhere shows
      type="number"
      aria-label={name}
      min={min}
      step={1}
      defaultValue={value}
      onBlur={(e) => {
        const text = e.target.value.trim();
        const n = Number(text);
        if (text !== "" && Number.isInteger(n) && n >= min) {
          if (n !== value) onSave(n);
        } else e.target.value = String(value);
      }}
      onKeyDown={(e) => {
        if (e.key === "Enter") e.currentTarget.blur();
      }}
    />
  );
}

function Settings() {
  const keys = useUi((s) => s.keys);
  // why this session's archive stopped growing, from the `recorder` frame (review PRO-20)
  const stopped = useBoard((s) => s.recording?.stopped);
  const scale = useUi((s) => s.scale);
  const values = useBoard((s) => s.settings);
  const save = useSave();
  const api = useBoardApi();
  // Send a test (owner's note 31): the address typed, saved or not
  const webhookBox = useRef<HTMLInputElement>(null);
  const tested = useBoard((s) => s.webhookTest);
  const [testing, setTesting] = useState(false);
  useEffect(() => {
    if (tested) setTesting(false);
  }, [tested]);
  const set = (key: string, value: unknown) => {
    const next = { ...values, [key]: value };
    applySettings(next);
    useBoard.setState({ settings: next });
    save({ [key]: value });
  };
  const choice = (key: string, options: string[]) => (
    <select
      value={String(setting(values, key))}
      onChange={(e) => set(key, e.target.value)}
      aria-label={key}
    >
      {options.map((o) => (
        <option key={o}>{o}</option>
      ))}
    </select>
  );
  const toggle = (key: string) => (
    <input
      type="checkbox"
      aria-label={key}
      checked={Boolean(setting(values, key))}
      onChange={(e) => set(key, e.target.checked)}
    />
  );
  const number = (key: string, min = 0) => (
    <NumberField
      name={key}
      value={Number(setting(values, key))}
      min={min}
      onSave={(n) => set(key, n)}
    />
  );
  const time = (key: string) => (
    <input
      type="time"
      aria-label={key}
      value={String(setting(values, key) ?? "")}
      onChange={(e) => set(key, e.target.value)}
    />
  );
  return (
    <div className="screen-body settings">
      <table>
        <tbody>
          <tr>
            <th>Theme</th>
            <td>{choice("theme", ["system", "dark", "light"])}</td>
          </tr>
          <tr>
            <th>Density</th>
            <td>{choice("density", ["comfortable", "compact"])}</td>
          </tr>
          <tr>
            <th>Text size</th>
            <td>
              <button
                type="button"
                aria-label="smaller text"
                onClick={() => set("ui_scale", clampScale(scale - 0.1))}
              >
                −
              </button>{" "}
              {Math.round(scale * 100)} %{" "}
              <button
                type="button"
                aria-label="bigger text"
                onClick={() => set("ui_scale", clampScale(scale + 0.1))}
              >
                +
              </button>
              <span className="dim">
                {" "}
                · in the desktop app also Cmd+ and Cmd-, Cmd+0 resets
              </span>
            </td>
          </tr>
          <tr>
            <th>Font (text)</th>
            <td>
              <FontPicker
                kind="sans"
                value={String(setting(values, "font_sans") ?? "")}
                onChange={(v) => set("font_sans", v)}
              />
            </td>
          </tr>
          <tr>
            <th>Font (code)</th>
            <td>
              <FontPicker
                kind="mono"
                value={String(setting(values, "font_mono") ?? "")}
                onChange={(v) => set("font_mono", v)}
              />
            </td>
          </tr>
          <tr>
            <th>Catch up after (s)</th>
            <td>{number("follow_again_seconds", 1)}</td>
          </tr>
          <tr>
            <th>Come back to the pinned tab</th>
            <td>{toggle(RETURN_ON_KEY)}</td>
          </tr>
          <tr>
            <th>Back to the pinned tab after (s)</th>
            <td>{number(RETURN_KEY, 10)}</td>
          </tr>
          <tr>
            <th>When a new session starts</th>
            <td>{choice(ON_NEW_SESSION, [...FOLLOW_CHOICES])}</td>
          </tr>
          <tr>
            <th>When the session on the board ends</th>
            <td>{choice(ON_SESSION_END, [...FOLLOW_CHOICES])}</td>
          </tr>
          <tr>
            <th>Notify: needs approval</th>
            <td>{toggle("notify.approval")}</td>
          </tr>
          <tr>
            <th>Notify: a question</th>
            <td>{toggle("notify.question")}</td>
          </tr>
          <tr>
            <th>Notify: finished</th>
            <td>{toggle("notify.finished")}</td>
          </tr>
          <tr>
            <th>Notify: a finding</th>
            <td>{toggle("notify.finding")}</td>
          </tr>
          <tr>
            <th>Notify: a background task ended</th>
            <td>{toggle("notify.task")}</td>
          </tr>
          <tr>
            <th>Quiet hours (local; findings still notify)</th>
            <td>
              {time("notify.quiet_from")} to {time("notify.quiet_to")}
            </td>
          </tr>
          <tr>
            <th>Remind me after Claude waited (min, 0: never)</th>
            <td>{number("notify.idle_minutes")}</td>
          </tr>
          <tr>
            <th>Open in editor ({hint("open_editor", keys)})</th>
            <td>
              <EditorPicker
                value={String(setting(values, "editor_url") ?? "")}
                onChange={(v) => set("editor_url", v)}
              />
            </td>
          </tr>
          <tr>
            <th>Webhook URL</th>
            <td>
              <input
                ref={webhookBox}
                type="url"
                aria-label="webhook_url"
                placeholder="https://… (empty: none)"
                defaultValue={String(setting(values, "webhook_url") ?? "")}
                onBlur={(e) => {
                  const url = e.target.value.trim();
                  if (url === "" || /^https?:\/\//.test(url))
                    set("webhook_url", url);
                }}
              />
              <button
                type="button"
                disabled={testing}
                onClick={() => {
                  const url = webhookBox.current?.value.trim() ?? "";
                  if (url === "") return;
                  useBoard.setState({ webhookTest: null });
                  setTesting(true);
                  api.send({ type: "webhook_test", url });
                }}
              >
                Send a test
              </button>
              {(testing || tested) && (
                <span
                  className={tested && !tested.ok ? "test-failed" : "dim"}
                  role="status"
                  aria-label="webhook test"
                >
                  {" "}
                  {tested ? tested.message : "sending…"}
                </span>
              )}
              <span className="dim">
                {" "}
                the same four events, posted as JSON: the state only, never the
                session's content
              </span>
            </td>
          </tr>
          <tr>
            <th>Launch at login (desktop app)</th>
            <td>{toggle("launch_at_login")}</td>
          </tr>
          <tr>
            <th>Recording (archive and index)</th>
            <td>
              {toggle("recording")}
              {stopped && (
                <span className="dim">
                  {" "}
                  stopped for this session: {stopped}
                </span>
              )}
            </td>
          </tr>
          <tr>
            <th>Keep the archive (days)</th>
            <td>{number("archive_days")}</td>
          </tr>
          <tr>
            <th>Keep the archive (MB)</th>
            <td>{number("archive_max_mb")}</td>
          </tr>
          <tr>
            <th>Keep debug logs (days; the current run is always kept)</th>
            <td>{number("debug.keep_days", 1)}</td>
          </tr>
          <tr>
            <th>Keep debug logs (MB)</th>
            <td>{number("debug.keep_mb", 1)}</td>
          </tr>
        </tbody>
      </table>
      <p className="dim">
        Notifications and launch at login act in the desktop app. The archive
        limits are applied about once an hour while recording is on (0 means no
        limit for that one); a session used in the last 24 hours is never
        removed, and notes and bookmarks always stay. Recording acts at once and
        the tray's Recording item follows it; <code>ccboard serve</code> starts
        with it, unless it was started with <code>--no-record</code>.
      </p>
      <ConfigFile />
      <KeysEditor />
    </div>
  );
}

interface SessionRow {
  id: string;
  started: string | null;
  last_update: string | null;
  project: string | null;
  title: string | null;
  turns: number;
  cost: number | null;
  size: number;
}

export const SPEEDS = [1, 2, 10, 60, 0];

function Sessions() {
  const api = useBoardApi();
  const rows = useBoard((s) => s.sessions as SessionRow[]);
  const [query, setQuery] = useState("");
  const [speed, setSpeed] = useState(10);
  const [day, setDay] = useState<string | null>(null);
  const days = useBoard((s) => s.days as DayRow[] | null);
  useEffect(() => {
    api.send(
      day
        ? { type: "sessions", query: query || null, day }
        : { type: "sessions", query: query || null },
    );
  }, [api, query, day]);
  useEffect(() => {
    api.send({ type: "days", since: 366 });
  }, [api]);
  const open = (id: string) => {
    api.send({ type: "replay", sub: "main", session: id, speed });
    // back to live returns to the session shown now (owner, 2026-12-09)
    useBoard.setState((s) => ({
      replaying: { session: id, speed },
      returnTo: s.replaying ? s.returnTo : (s.session?.id ?? null),
    }));
    useUi.setState({ screen: null });
  };
  // a running session is followed live (FLW-4c, note 13: it was replayed); every row
  // can still be replayed
  const live = useBoard((s) => s.live);
  const runs = (id: string) => live.some((r) => r.id === id);
  const followRow = (id: string) => {
    follow(id, api.send, "sessions");
    useUi.setState({ screen: null });
  };
  const button = (label: string, act: () => void) => (
    <button
      type="button"
      onClick={(e) => {
        e.stopPropagation(); // the row's own click would act too
        act();
      }}
    >
      {label}
    </button>
  );
  return (
    <div className="screen-body sessions">
      <div className="sessions-bar">
        <input
          autoFocus
          aria-label="search sessions"
          placeholder="search: project or title"
          value={query}
          onChange={(e) => setQuery(e.target.value)}
        />{" "}
        replay at{" "}
        <select
          aria-label="speed"
          value={speed}
          onChange={(e) => setSpeed(Number(e.target.value))}
        >
          {SPEEDS.map((s) => (
            <option key={s} value={s}>
              {s === 0 ? "at once" : `${s}×`}
            </option>
          ))}
        </select>
      </div>
      {days ? <DayView rows={days} picked={day} onPick={setDay} /> : null}
      <table className="sessions-table">
        <thead>
          <tr>
            <th>date</th>
            <th>project</th>
            <th>title</th>
            <th>turns</th>
            <th>cost</th>
            <th>size</th>
            <th></th>
          </tr>
        </thead>
        <tbody>
          {rows.map((r) => (
            <tr
              key={r.id}
              data-session={r.id}
              className={runs(r.id) ? "running" : undefined}
              onClick={() => (runs(r.id) ? followRow(r.id) : open(r.id))}
            >
              <td>{r.started ? localTime(parseTs(r.started) ?? 0) : ""}</td>
              <td>{(r.project ?? "").split("/").filter(Boolean).pop()}</td>
              <td>{r.title ?? ""}</td>
              <td>{r.turns}</td>
              <td>{money(r.cost)}</td>
              <td>{size(r.size)}</td>
              <td className="sessions-actions">
                {runs(r.id) ? button("Follow", () => followRow(r.id)) : null}
                {button("Replay", () => open(r.id))}
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {rows.length === 0 ? (
        <div className="dim">No archived sessions match.</div>
      ) : null}
    </div>
  );
}

export const FORMATS = ["md", "html", "json", "review"];

/** Hand `content` to the browser as a file download. */
export function download(name: string, content: string): void {
  const url = URL.createObjectURL(
    new Blob([content], { type: "text/plain;charset=utf-8" }),
  );
  const a = document.createElement("a");
  a.href = url;
  a.download = name;
  document.body.appendChild(a);
  a.click();
  a.remove();
  setTimeout(() => URL.revokeObjectURL(url), 1000);
}

/** The error codes the server answers an `export` with (crates/core requests.rs). */
const EXPORT_ERRORS = ["no_session", "bad_format", "no_store"];

function Export() {
  const api = useBoardApi();
  const session = useBoard((s) => s.session?.id ?? null);
  const exported = useBoard((s) => s.exported);
  const [format, setFormat] = useState("md");
  const [redact, setRedact] = useState(true);
  const [full, setFull] = useState(false);
  const [asked, setAsked] = useState(false);
  // phase 9.3d: only the selected turn, ticked by default when a turn is selected
  const selected = useBoard((s) => s.selection?.turn ?? null);
  const [oneTurn, setOneTurn] = useState(selected != null);
  useEffect(() => {
    if (!asked || !exported || exported.session !== session) return;
    if (inApp()) {
      // the app's webview does not download: the server opens a save dialog
      api.send({
        type: "shell",
        action: "save",
        args: { name: exported.name, content: exported.content },
      });
      notify(`saving ${exported.name}: choose where`);
    } else download(exported.name, exported.content);
    useBoard.setState({ exported: null });
    setAsked(false);
  }, [api, asked, exported, session]);
  // an error answer or a lost connection ends the wait (it said "exporting…" for good);
  // errors come with no request id: only the export's own codes, after the ask, count
  const errors = useBoard((s) => s.errors);
  const connection = useBoard((s) => s.connection);
  const newestBefore = useRef<(typeof errors)[number] | null>(null);
  useEffect(() => {
    if (!asked) return;
    if (connection !== "open") {
      setAsked(false);
      return;
    }
    const failed = errors
      .slice(errors.indexOf(newestBefore.current!) + 1)
      .find((e) => EXPORT_ERRORS.includes(e.code));
    if (failed) {
      setAsked(false);
      notify(`export failed: ${failed.message}`);
    }
  }, [asked, errors, connection]);
  if (!session)
    return <div className="screen-body dim">No session to export.</div>;
  return (
    <div className="screen-body export">
      <table>
        <tbody>
          <tr>
            <th>Format</th>
            <td>
              <select
                aria-label="format"
                value={format}
                onChange={(e) => setFormat(e.target.value)}
              >
                {FORMATS.map((f) => (
                  <option key={f}>{f}</option>
                ))}
              </select>
            </td>
          </tr>
          <tr>
            <th>Redact secrets</th>
            <td>
              <input
                type="checkbox"
                aria-label="redact"
                checked={redact}
                onChange={(e) => setRedact(e.target.checked)}
              />
            </td>
          </tr>
          {selected != null ? (
            <tr>
              <th>Only turn {selected}</th>
              <td>
                <input
                  type="checkbox"
                  aria-label="only this turn"
                  checked={oneTurn}
                  onChange={(e) => setOneTurn(e.target.checked)}
                />
              </td>
            </tr>
          ) : null}
          <tr>
            <th>Full outputs</th>
            <td>
              <input
                type="checkbox"
                aria-label="full"
                checked={full}
                onChange={(e) => setFull(e.target.checked)}
              />
            </td>
          </tr>
        </tbody>
      </table>
      {!redact ? (
        <p className="status-input">
          Without redaction the file may hold secrets from command output.
        </p>
      ) : null}
      <button
        type="button"
        onClick={() => {
          const known = useBoard.getState().errors;
          newestBefore.current = known[known.length - 1] ?? null;
          setAsked(true);
          api.send(
            oneTurn && selected != null
              ? {
                  type: "export",
                  session,
                  format,
                  redact,
                  full,
                  turn: selected,
                }
              : { type: "export", session, format, redact, full },
          );
        }}
      >
        {asked ? "exporting…" : "Export"}
      </button>
    </div>
  );
}

const TITLES = {
  settings: "Settings",
  sessions: "Sessions",
  export: "Export",
  help: "Help",
  search: "Search",
};

/** The open screen, over the board. */
export function Screens() {
  const screen = useUi((s) => s.screen);
  const body = useMemo(
    () =>
      screen === "settings" ? (
        <Settings />
      ) : screen === "sessions" ? (
        <Sessions />
      ) : screen === "export" ? (
        <Export />
      ) : screen === "help" ? (
        <Help />
      ) : screen === "search" ? (
        <Search />
      ) : null,
    [screen],
  );
  if (!screen) return null;
  return (
    <div className="screen" role="dialog" aria-label={TITLES[screen]}>
      <header className="screen-title">
        <strong>{TITLES[screen]}</strong>
        <button
          type="button"
          className="screen-close"
          onClick={() => useUi.setState({ screen: null })}
        >
          Esc · close
        </button>
      </header>
      {body}
    </div>
  );
}

/** "replaying <id> at 10× · back to live" while a replay is on the board. */
export function ReplayBar() {
  const api = useBoardApi();
  const replaying = useBoard((s) => s.replaying);
  const keys = useUi((s) => s.keys);
  if (!replaying) return null;
  return (
    <div className="replay-bar">
      {replaying.done
        ? "replay done"
        : replaying.paused
          ? "⏸ replay paused"
          : "▶ replay"}{" "}
      {replaying.session.slice(0, 8)} at{" "}
      {replaying.speed === 0 ? "full speed" : `${replaying.speed}×`} · read-only
      {replaying.done
        ? ""
        : ` · ${hint("replay_pause", keys)} ${replaying.paused ? "resumes" : "pauses"}`}{" "}
      <button
        type="button"
        onClick={() => {
          // to the session shown before the replay, even ended; else the newest (owner,
          // 2026-12-09: it went to the hub's pick, which stays where it started)
          const back = useBoard.getState().returnTo;
          trace(api.send, "back to live", { to: back });
          useBoard.setState({ replaying: null, returnTo: null });
          if (back) follow(back, api.send, "back to live");
          else followNewest(api.send);
        }}
      >
        back to live
      </button>
    </div>
  );
}
