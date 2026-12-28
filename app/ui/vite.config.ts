/// <reference types="vitest/config" />

// @ts-expect-error type error without @types/node package
import { readdirSync, readFileSync } from "node:fs";
// @ts-expect-error type error without @types/node package
import { createRequire } from "node:module";
// @ts-expect-error type error without @types/node package
import process from "node:process";
// @ts-expect-error type error without @types/node package
import { fileURLToPath } from "node:url";
import react from "@vitejs/plugin-react";
import { defineConfig, type Plugin } from "vite";

const host = process.env.TAURI_DEV_HOST;

// The PDF library loads its image decoders by these exact names, so they are copied unhashed.
const DECODERS = ["jbig2_nowasm_fallback.js", "openjpeg_nowasm_fallback.js"];
const DECODER_DIR = "assets/pdf-decoders";

function decoderSource(name: string): string {
  const require = createRequire(import.meta.url);
  return readFileSync(require.resolve(`pdfjs-dist/wasm/${name}`), "utf8");
}

function pdfDecoders(): Plugin {
  return {
    name: "pdf-decoders",
    // A copy made only when the bundle is written would leave the dev server without them.
    configureServer(server) {
      server.middlewares.use((req, res, next) => {
        const path = (req.url ?? "").split(/[?#]/)[0];
        const name = DECODERS.find((d) => path === `/${DECODER_DIR}/${d}`);
        if (!name) return next();
        res.setHeader("Content-Type", "text/javascript");
        res.end(decoderSource(name));
      });
    },
    generateBundle() {
      for (const name of DECODERS) {
        this.emitFile({
          type: "asset",
          fileName: `${DECODER_DIR}/${name}`,
          source: decoderSource(name),
        });
      }
    },
  };
}

// The PDF library's packed character maps and their licence, read by the core by name.
const CMAP_DIR = "assets/pdf-cmaps";

function pdfCmaps(): Plugin {
  return {
    name: "pdf-cmaps",
    generateBundle() {
      const require = createRequire(import.meta.url);
      const dir = require.resolve("pdfjs-dist/package.json").replace(/package\.json$/, "cmaps/");
      for (const name of readdirSync(dir) as string[]) {
        if (!name.endsWith(".bcmap") && name !== "LICENSE") continue;
        this.emitFile({
          type: "asset",
          fileName: `${CMAP_DIR}/${name}`,
          source: readFileSync(`${dir}${name}`),
        });
      }
    },
  };
}

// In jsdom tests Vite turns `new URL(path, import.meta.url)` into a dev server address; tests
// that read source files by it need the file URL itself.
function fileUrlsInTests(): Plugin {
  return {
    name: "file-urls-in-tests",
    enforce: "pre",
    apply: () => !!process.env.VITEST,
    transform(code, id) {
      if (!/[\\/]tests[\\/]/.test(id) || !code.includes("import.meta.url")) return null;
      return { code: code.replaceAll("import.meta.url", 'import.meta["url"]'), map: null };
    },
  };
}

const SHARED_VIEWER =
  /\/src\/(?:viewer\/(?:tokens\/|markdown\/|frame\/|viewerApi\.)|changes\/(?:visible|wordPairs|HunkView)\.)/;
const SHARED_EDITOR = /\/src\/(?:editor\/editorApi\.|viewer\/code\/(?:changes\/|lines\.))/;
const SHARED_AGENTS = /\/src\/agents\/agentsApi\./;
const SHARED_CONFIG = /\/src\/config\/(?:configApi|limits|types)\./;

function sharedOf(ids: string[], rule: RegExp): boolean {
  return (
    ids.some((id) => rule.test(id)) &&
    ids.every((id) => rule.test(id) || id.includes("/node_modules/") || id.startsWith("\0"))
  );
}

// Names chunks without moving modules between them: chunk groups pull the first chunk's
// dependencies into shared chunks, which then load up front.
function chunkFileName(chunk: { moduleIds: string[]; isDynamicEntry: boolean }): string {
  const ids = chunk.moduleIds.map((id) => id.replace(/\\/g, "/"));
  if (ids.some((id) => id.includes("/node_modules/pdfjs-dist/build/pdf.mjs"))) {
    return "assets/pdfLibrary-[hash].js";
  }
  if (ids.some((id) => id.includes("/node_modules/docx-preview/"))) {
    return "assets/docxLibrary-[hash].js";
  }
  if (ids.some((id) => id.includes("/node_modules/@codemirror/view/"))) {
    return "assets/editorLibrary-[hash].js";
  }
  if (chunk.isDynamicEntry) return "assets/[name]-[hash].js";
  if (sharedOf(ids, SHARED_VIEWER)) return "assets/viewerShared-[hash].js";
  if (sharedOf(ids, SHARED_EDITOR)) return "assets/editorShared-[hash].js";
  if (sharedOf(ids, SHARED_AGENTS)) return "assets/agentsShared-[hash].js";
  if (sharedOf(ids, SHARED_CONFIG)) return "assets/configShared-[hash].js";
  return "assets/[name]-[hash].js";
}

export default defineConfig(() => ({
  test: {
    environment: "jsdom",
    include: ["tests/**/*.test.{ts,tsx}"],
    setupFiles: ["tests/setup.ts"],
    // Coverage on hosted macOS runners runs several times slower than a local run.
    testTimeout: 20_000,
    coverage: {
      provider: "v8",
      include: ["src/**/*.{ts,tsx}"],
      // The entry point only mounts <App /> into the page; tests render components directly.
      exclude: ["src/main.tsx", "src/vite-env.d.ts", "src/demo/**"],
      reporter: ["text-summary"],
      thresholds: { lines: 80 },
    },
  },
  plugins: [react(), pdfDecoders(), pdfCmaps(), fileUrlsInTests()],
  resolve: {
    alias: [
      {
        find: /^@ungap\/structured-clone$/,
        replacement: fileURLToPath(new URL("src/nativeClone.ts", import.meta.url)),
      },
    ],
  },

  // demo.html is for development only: the build and its bundle budget cover index.html alone.
  build: {
    rolldownOptions: {
      input: fileURLToPath(new URL("index.html", import.meta.url)),
      output: { chunkFileNames: chunkFileName },
    },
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
