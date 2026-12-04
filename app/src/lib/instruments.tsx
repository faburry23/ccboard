// Small instruments drawn on a canvas (PLAN 3.5: the cost pane's gauge and sparkline,
// the tests and system panes). Passive: they draw when their values, their size or the
// theme shown change, never on a timer. Colours come from the theme's CSS custom
// properties.
import { useEffect, useRef, useState } from "react";

/** A theme colour by token name ("--accent"), resolved on the page. */
function colour(el: Element, token: string): string {
  return getComputedStyle(el).getPropertyValue(token).trim() || "#888";
}

function useCanvas(
  draw: (
    ctx: CanvasRenderingContext2D,
    w: number,
    h: number,
    el: HTMLCanvasElement,
  ) => void,
  deps: unknown[],
) {
  const ref = useRef<HTMLCanvasElement>(null);
  // the theme shown, not the one chosen: under "system" the OS switches it (review
  // BRD-18); `applyTheme` sets it on the page
  const [theme, setTheme] = useState(
    () => document.documentElement.dataset.theme ?? "",
  );
  useEffect(() => {
    const root = document.documentElement;
    const watch = new MutationObserver(() =>
      setTheme(root.dataset.theme ?? ""),
    );
    watch.observe(root, { attributes: true, attributeFilter: ["data-theme"] });
    return () => watch.disconnect();
  }, []);
  // a canvas drawn for one width is stretched at another (blurry): drawn again
  const [size, setSize] = useState("");
  useEffect(() => {
    const el = ref.current;
    if (!el || typeof ResizeObserver === "undefined") return;
    const watch = new ResizeObserver(() =>
      setSize(`${el.clientWidth}x${el.clientHeight}`),
    );
    watch.observe(el);
    return () => watch.disconnect();
  }, []);
  useEffect(() => {
    const el = ref.current;
    const ctx = el?.getContext?.("2d");
    if (!el || !ctx) return; // no canvas (tests): the text next to it says the same
    const ratio = window.devicePixelRatio || 1;
    const [w, h] = [el.clientWidth || 120, el.clientHeight || 12];
    el.width = Math.round(w * ratio);
    el.height = Math.round(h * ratio);
    ctx.setTransform(ratio, 0, 0, ratio, 0, 0);
    ctx.clearRect(0, 0, w, h);
    draw(ctx, w, h, el);
    // eslint-disable-next-line react-hooks/exhaustive-deps
  }, [...deps, theme, size]);
  return ref;
}

/** A horizontal gauge: `share` filled (green, amber over 60 %, red over 85 %), and a
 * tick where auto-compaction happens. */
export function Gauge({ share, mark }: { share: number; mark?: number }) {
  const s = Math.max(0, Math.min(1, share));
  const ref = useCanvas(
    (ctx, w, h, el) => {
      ctx.fillStyle = colour(el, "--panel-2");
      ctx.fillRect(0, 0, w, h);
      ctx.fillStyle = colour(
        el,
        s < 0.6
          ? "--state-yours"
          : s < 0.85
            ? "--state-input"
            : "--state-approval",
      );
      ctx.fillRect(0, 0, w * s, h);
      if (mark != null) {
        ctx.fillStyle = colour(el, "--fg-muted");
        ctx.fillRect(Math.round(w * mark) - 1, 0, 2, h);
      }
    },
    [s, mark],
  );
  return (
    <canvas
      ref={ref}
      className="gauge"
      role="img"
      aria-label={`${Math.round(s * 100)} %`}
    />
  );
}

/** A sparkline of `values`, oldest first; the newest point is marked. `height` (CSS px)
 * lets a pane make it as tall as it has room for (9.8b). */
export function Sparkline({
  values,
  label,
  height,
}: {
  values: number[];
  label: string;
  height?: number;
}) {
  const ref = useCanvas(
    (ctx, w, h, el) => {
      if (values.length === 0) return;
      const max = Math.max(...values, 1);
      const step = values.length > 1 ? w / (values.length - 1) : 0;
      const y = (v: number) => h - 1 - (v / max) * (h - 2);
      ctx.strokeStyle = colour(el, "--accent");
      ctx.lineWidth = 1.5;
      ctx.beginPath();
      values.forEach((v, i) =>
        i ? ctx.lineTo(i * step, y(v)) : ctx.moveTo(0, y(v)),
      );
      ctx.stroke();
      ctx.fillStyle = colour(el, "--fg");
      ctx.fillRect(
        (values.length - 1) * step - 1.5,
        y(values[values.length - 1]) - 1.5,
        3,
        3,
      );
    },
    [values.join(","), height],
  );
  return (
    <canvas
      ref={ref}
      className="sparkline"
      role="img"
      aria-label={label}
      style={height != null ? { height } : undefined}
    />
  );
}
