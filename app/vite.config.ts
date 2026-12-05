/// <reference types="vitest/config" />
import { defineConfig, type Plugin } from "vite";
import react from "@vitejs/plugin-react";
// @ts-expect-error type error without @types/node package
import process from "node:process";
const host = process.env.TAURI_DEV_HOST;

/** Fontsource's stylesheets give each face a .woff2 file and a .woff fallback. Every
 * engine the board runs in (the app's WebKit, any current browser) reads woff2, so the
 * fallback only made the board bigger (300 kB of 1.3 MB): taken out of the stylesheets,
 * the .woff files are no longer emitted. */
function woff2Only(): Plugin {
  return {
    name: "ccboard-woff2-only",
    enforce: "pre",
    transform(code, id) {
      if (!id.includes("@fontsource/") || !id.endsWith(".css")) return null;
      return code.replace(
        /,\s*url\([^)]*\.woff\)\s*format\(['"]woff['"]\)/g,
        "",
      );
    },
  };
}

// https://vite.dev/config/
export default defineConfig(() => ({
  plugins: [woff2Only(), react()],

  // Vite options tailored for Tauri development and only applied in `tauri dev` or `tauri build`
  //
  // 1. prevent Vite from obscuring rust errors
  clearScreen: false,
  // 2. tauri expects a fixed port, fail if that port is not available
  server: {
    port: 1420,
    strictPort: true,
    // the help screen bundles ../docs/help (PLAN 9.1)
    fs: { allow: [".", "../docs/help"] },
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      // 3. tell Vite to ignore watching `src-tauri`
      ignored: ["**/src-tauri/**"],
    },
  },
  test: {
    environment: "jsdom",
    setupFiles: ["src/test-setup.ts"],
  },
}));
