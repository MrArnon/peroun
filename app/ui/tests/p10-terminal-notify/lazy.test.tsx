// @ts-expect-error the UI's types leave out Node.js
import { existsSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { cleanup, render, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import { fake, listening, resetFakes } from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/agents/agentsApi", async (original) =>
  (await import("./helpers")).agentsApiMock(original),
);
vi.mock("@tauri-apps/api/event", async () => (await import("./helpers")).eventMock());
vi.mock("@tauri-apps/api/core", async (original) => ({
  ...(await original<object>()),
  invoke: vi.fn().mockResolvedValue(undefined),
}));

await import("../../src/api");

vi.setConfig({ testTimeout: 20_000 });

const src: string = fileURLToPath(new URL("../../src/", import.meta.url));
const budgets: string = fileURLToPath(new URL("../../lazy-chunks.d/", import.meta.url));
const read = (rel: string): string => readFileSync(`${src}${rel}`, "utf8");

const IMPORT =
  /(?:^|\n)\s*(?:import|export)\s+(type\s+)?([^;'"]*?)\s*from\s*["']([^"']+)["']|(?:^|\n)\s*import\s+["']([^"']+)["']/g;

const resolve = (from: string, spec: string): string | null => {
  if (!spec.startsWith(".")) return null;
  const dir = from.slice(0, from.lastIndexOf("/") + 1);
  const parts: string[] = [];
  for (const part of `${dir}${spec}`.split("/")) {
    if (part === "..") parts.pop();
    else if (part !== "." && part !== "") parts.push(part);
  }
  const base = parts.join("/");
  for (const c of [base, `${base}.ts`, `${base}.tsx`, `${base}/index.ts`, `${base}/index.tsx`]) {
    if (/\.tsx?$/.test(c) && existsSync(`${src}${c}`)) return c;
  }
  return null;
};

// Modules `from` reaches through static value imports.
const reached = (from: string): Set<string> => {
  const seen = new Set<string>();
  const todo = [from];
  while (todo.length > 0) {
    const file = todo.pop() as string;
    if (seen.has(file)) continue;
    seen.add(file);
    for (const m of read(file).matchAll(IMPORT)) {
      const [, typeOnly, names, spec, bare] = m;
      if (typeOnly) continue;
      const list = (names ?? "")
        .replace(/[{}]/g, "")
        .split(",")
        .map((s) => s.trim());
      if (!bare && names?.startsWith("{") && list.every((s) => s === "" || s.startsWith("type ")))
        continue;
      const next = resolve(file, (spec ?? bare) as string);
      if (next) todo.push(next);
    }
  }
  return seen;
};

const LAZY = ["workspace/terminalNotify.ts", "workspace/TerminalNotifySettings.tsx"];

beforeEach(() => {
  resetApi();
  resetFakes();
  localStorage.clear();
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("the_listener_loads_after_the_first_paint", async () => {
  for (const file of LAZY) expect(existsSync(`${src}${file}`), `${file} exists`).toBe(true);
  const initial = reached("main.tsx");
  expect(initial.has("workspace/Workspace.tsx"), [...initial].join(", ")).toBe(true);
  const leaked = LAZY.filter((file) => initial.has(file));
  expect(leaked, "the first chunk imports neither module").toEqual([]);
  const budget = `${budgets}terminalNotify.json`;
  expect(existsSync(budget), "lazy-chunks.d/terminalNotify.json exists").toBe(true);
  expect(JSON.parse(readFileSync(budget, "utf8"))).toEqual({ kb: 2 });

  const App = ((await import("../../src/App")) as { default: ComponentType }).default;
  render(<App />);
  expect(listening(), "nothing listens during the first render").toBe(0);
  await waitFor(() => expect(listening()).toBe(1), { timeout: 10_000 });
  expect(fake.notifyHooksState).not.toHaveBeenCalled();
  expect(fake.notifyHooksPreview).not.toHaveBeenCalled();
});
