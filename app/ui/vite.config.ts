/// <reference types="vitest/config" />

// @ts-expect-error type error without @types/node package
import process from "node:process";
// @ts-expect-error type error without @types/node package
import { fileURLToPath } from "node:url";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

const host = process.env.TAURI_DEV_HOST;

export default defineConfig(() => ({
  test: {
    environment: "jsdom",
    include: ["tests/**/*.test.{ts,tsx}"],
    setupFiles: ["tests/setup.ts"],
    coverage: {
      provider: "v8",
      include: ["src/**/*.{ts,tsx}"],
      // The entry point only mounts <App /> into the page; tests render components directly.
      exclude: ["src/main.tsx", "src/vite-env.d.ts", "src/demo/**"],
      reporter: ["text-summary"],
      thresholds: { lines: 80 },
    },
  },
  plugins: [react()],

  // demo.html is for development only: the build and its bundle budget cover index.html alone.
  build: {
    rolldownOptions: { input: fileURLToPath(new URL("index.html", import.meta.url)) },
  },
  optimizeDeps: { entries: ["index.html", "demo.html"] },

  // Tauri expects a fixed port and reports Rust errors itself.
  clearScreen: false,
  server: {
    port: 1420,
    strictPort: true,
    host: host || false,
    hmr: host
      ? {
          protocol: "ws",
          host,
          port: 1421,
        }
      : undefined,
    watch: {
      ignored: ["**/src-tauri/**"],
    },
  },
}));
