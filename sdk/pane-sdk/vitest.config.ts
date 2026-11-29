import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

export default defineConfig({
  test: { environment: "jsdom" },
  // the tutorial imports the SDK as the copy that sits in its folder
  resolve: {
    alias: [
      {
        find: /^\.\/pane-sdk\.js$/,
        replacement: fileURLToPath(new URL("./src/index.ts", import.meta.url)),
      },
    ],
  },
});
