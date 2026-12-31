// @ts-expect-error the UI's types leave out Node.js
import { existsSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { act, cleanup, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { ViewerFile } from "../../src/api";
import { installMatchMedia } from "../theme/harness";
import { fakeFile, resetViewerApi } from "../viewer-routing/helpers";
import { live, mocks, resetApi } from "../workspace/helpers";

type OutsideDeps = { show: (file: ViewerFile) => void; notice: (text: string) => void };

const state = vi.hoisted(() => ({
  dividerLoads: 0,
  outside: [] as unknown[],
}));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("@tauri-apps/api/core", async (original) => ({
  ...(await original<object>()),
  invoke: vi.fn().mockResolvedValue(undefined),
}));
vi.mock("../../src/viewer/ViewerSlot", async () =>
  (await import("../viewer-routing/helpers")).viewerSlotMock(),
);
vi.mock("../../src/workspace/panes/PaneDividers", () => {
  state.dividerLoads++;
  return { default: () => null };
});
vi.mock("../../src/workspace/outside", () => ({
  startOutsideOpen: (deps: OutsideDeps) => {
    state.outside.push(deps);
    return () => {};
  },
}));

await import("../../src/api");

vi.setConfig({ testTimeout: 20_000 });

const LAYOUT_KEY = "peroun.workspace.layout";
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

const LAZY = ["PaneDividers", "treeDrag", "NoticeSlot", "openWith", "outside"];
const STUBS = [
  "workspace/panes/PaneDividers.tsx",
  "workspace/toast/NoticeSlot.tsx",
  "ui/openWith.ts",
  "workspace/outside.ts",
];
const NEW_BUDGETS: Record<string, number> = {
  PaneDividers: 2,
  treeDrag: 3,
  NoticeSlot: 2,
  openWith: 2,
  outside: 1,
};
const RAISED_BUDGETS: Record<string, number> = {
  webview: 4,
  editorLibrary: 119,
  notify: 2,
  ExplorerPanel: 8,
  SettingsView: 6,
};

const stem = (path: string) => (path.split("/").pop() ?? "").replace(/\.tsx?$/, "");

beforeEach(() => {
  resetApi();
  resetViewerApi();
  localStorage.clear();
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("new_slots_are_lazy", () => {
  for (const file of STUBS) expect(existsSync(`${src}${file}`), `${file} exists`).toBe(true);
  const initial = reached("main.tsx");
  expect(initial.has("App.tsx"), [...initial].join(", ")).toBe(true);
  expect(initial.has("workspace/Workspace.tsx")).toBe(true);
  expect(initial.has("workspace/toast/signal.ts"), "the signal is in the first chunk").toBe(true);
  expect(initial.has("workspace/panes/paneColumns.ts"), "paneColumns is in the first chunk").toBe(
    true,
  );
  const leaked = [...initial].filter((file) => LAZY.includes(stem(file)));
  expect(leaked, "the first chunk imports none of the new lazy modules").toEqual([]);

  for (const [name, kb] of Object.entries({ ...NEW_BUDGETS, ...RAISED_BUDGETS })) {
    const file = `${budgets}${name}.json`;
    expect(existsSync(file), `lazy-chunks.d/${name}.json exists`).toBe(true);
    expect(JSON.parse(readFileSync(file, "utf8")), name).toEqual({ kb });
  }
});

const seedPanes = (count: number) => {
  const sessions = [live("k1", "/work/alpha", "ready"), live("k2", "/work/beta", "ready")];
  const panes = [{ tabs: ["chat:k1"], active: "chat:k1" }];
  if (count > 1) panes.push({ tabs: ["chat:k2"], active: "chat:k2" });
  localStorage.setItem(LAYOUT_KEY, JSON.stringify({ panes, focus: 0 }));
  mocks.agentList.mockResolvedValue(sessions);
  mocks.agentHistory = vi.fn().mockResolvedValue([]);
  mocks.sessionParent = vi.fn().mockResolvedValue(null);
};

const renderApp = async () => {
  const App = ((await import("../../src/App")) as { default: ComponentType }).default;
  return render(<App />);
};

test("new_slots_are_lazy: dividers load with two panes", async () => {
  seedPanes(1);
  await renderApp();
  await screen.findByRole("tab", { name: /alpha/ });
  await act(async () => {
    await new Promise((r) => setTimeout(r, 100));
  });
  expect(state.dividerLoads, "one pane loads no dividers").toBe(0);
  cleanup();

  seedPanes(2);
  await renderApp();
  await screen.findByRole("region", { name: "Pane 2" });
  await waitFor(() => expect(state.dividerLoads).toBe(1));
});

test("new_slots_are_lazy: files from outside start after the first paint", async () => {
  state.outside.length = 0;
  seedPanes(2);
  await renderApp();
  const left = await screen.findByRole("region", { name: "Pane 1" });
  const right = await screen.findByRole("region", { name: "Pane 2" });
  await waitFor(() => expect(state.outside).toHaveLength(1), { timeout: 5000 });
  const deps = state.outside[0] as OutsideDeps;

  await act(async () => {
    deps.show(fakeFile("/fake/outside/notes.txt", { id: "fake-outside-1" }));
  });
  await waitFor(() =>
    expect(
      within(left)
        .getAllByRole("tab")
        .some((t) => /notes\.txt/.test(t.textContent ?? "")),
    ).toBe(true),
  );
  expect(
    within(right)
      .queryAllByRole("tab")
      .some((t) => /notes\.txt/.test(t.textContent ?? "")),
  ).toBe(false);

  await act(async () => {
    deps.notice("Fake notice from outside");
  });
  expect(await within(left).findByText("Fake notice from outside")).toBeInTheDocument();
});
