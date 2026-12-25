import { fileURLToPath } from "node:url";
import { defineConfig } from "vite";
import react from "@vitejs/plugin-react";

// https://tauri.app/start/frontend/vite/
export default defineConfig({
  plugins: [react()],
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    // Rust rebuilds must not trigger frontend reloads.
    watch: { ignored: ["**/src-tauri/**"] },
  },
  build: {
    // WebView2 is evergreen Chromium: no need to down-level the output.
    target: "chrome110",
    sourcemap: false,
    // Two independent pages: the sidebar (index.html) and the AI Companion window (companion.html). The sidebar
    // bundle contains no Companion code and no Companion styles.
    rollupOptions: {
      input: {
        main: fileURLToPath(new URL("./index.html", import.meta.url)),
        companion: fileURLToPath(new URL("./companion.html", import.meta.url)),
      },
    },
  },
});
