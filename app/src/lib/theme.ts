// Theme and density: follow the system unless the user chose (PLAN 9.4).

/** The tokens of Appendix C, for the contrast test and canvas panes. */
export const TOKENS = {
  dark: {
    "--state-working": "#4C8DFF",
    "--state-yours": "#3DD68C",
    "--state-approval": "#FF5C5C",
    "--state-input": "#FFB64C",
    "--state-idle": "#838892",
    "--find-secret": "#B388FF",
    "--find-claim": "#FF8F4C",
    "--accent": "#39C5CF",
    "--bg": "#0E1116",
    "--panel": "#151A21",
    "--panel-2": "#1B2129",
    "--border": "#2A313B",
    "--fg": "#E6E9EF",
    "--fg-muted": "#A7AEBA",
    "--fg-dim": "#818996",
    "--match": "#4D3F00",
    "--match-current": "#663000",
  },
  light: {
    "--state-working": "#1F5FD6",
    "--state-yours": "#177C4A",
    "--state-approval": "#D02B2B",
    "--state-input": "#9B5E00",
    "--state-idle": "#696E78",
    "--find-secret": "#6E3FD6",
    "--find-claim": "#B24F1A",
    "--accent": "#0D7981",
    "--bg": "#F6F7F9",
    "--panel": "#FFFFFF",
    "--panel-2": "#EEF1F5",
    "--border": "#D5DAE1",
    "--fg": "#14181E",
    "--fg-muted": "#4C5563",
    "--fg-dim": "#656D78",
    "--match": "#FFDD66",
    "--match-current": "#FFBF75",
  },
} as const;

export const SURFACES = ["--bg", "--panel", "--panel-2"] as const;
/** The backgrounds of a find match (9.9a): the text keeps its colour on them, so the body
 * and the muted text (outputs) must stay readable. */
export const MARKS = ["--match", "--match-current"] as const;
export const ON_MARKS = ["--fg", "--fg-muted"] as const;
export const TEXT = [
  "--fg",
  "--fg-muted",
  "--fg-dim",
  "--state-working",
  "--state-yours",
  "--state-approval",
  "--state-input",
  "--state-idle",
  "--find-secret",
  "--find-claim",
  "--accent",
] as const;

function luminance(hex: string): number {
  const c = [1, 3, 5].map((i) => parseInt(hex.slice(i, i + 2), 16) / 255);
  const f = (v: number) =>
    v <= 0.03928 ? v / 12.92 : ((v + 0.055) / 1.055) ** 2.4;
  return 0.2126 * f(c[0]) + 0.7152 * f(c[1]) + 0.0722 * f(c[2]);
}

/** WCAG contrast ratio of two colours. */
export function contrast(a: string, b: string): number {
  const [hi, lo] = [luminance(a), luminance(b)].sort((x, y) => y - x);
  return (hi + 0.05) / (lo + 0.05);
}

export type ThemeChoice = "system" | "dark" | "light";

/** The theme to show for a choice and the system's preference. */
export function resolveTheme(
  choice: ThemeChoice,
  systemDark: boolean,
): "dark" | "light" {
  if (choice === "dark" || choice === "light") return choice;
  return systemDark ? "dark" : "light";
}

/** The fonts as CSS variables on the page; "" restores the bundled default. A custom name
 * is quoted and the bundled font follows it, so a name that is not installed falls back. */
export function applyFonts(
  sans: string,
  mono: string,
  doc: Document = document,
): void {
  const style = doc.documentElement.style;
  const list = (v: string, fallback: string) => {
    const t = v.trim();
    if (!t) return "";
    // a bare name (no comma) is a font the user typed: quote it
    const head = t.includes(",") || t.includes('"') ? t : `"${t}"`;
    return `${head}, ${fallback}`;
  };
  const s = list(sans, '"Inter", system-ui, -apple-system, sans-serif');
  const m = list(mono, '"JetBrains Mono", ui-monospace, Menlo, monospace');
  if (s) style.setProperty("--font-sans", s);
  else style.removeProperty("--font-sans");
  if (m) style.setProperty("--font-mono", m);
  else style.removeProperty("--font-mono");
}

/** Set the theme and density on the page, and follow system changes while on "system". */
export function applyTheme(
  choice: ThemeChoice,
  density: "comfortable" | "compact",
  doc: Document = document,
): () => void {
  const media = window.matchMedia?.("(prefers-color-scheme: dark)");
  const set = () => {
    doc.documentElement.dataset.theme = resolveTheme(
      choice,
      media?.matches ?? true,
    );
    doc.documentElement.dataset.density = density;
  };
  set();
  media?.addEventListener?.("change", set);
  return () => media?.removeEventListener?.("change", set);
}
