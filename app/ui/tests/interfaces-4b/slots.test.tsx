// @ts-expect-error the UI's types leave out Node.js
import { existsSync, readFileSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { cleanup, render, screen } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, expect, test, vi } from "vitest";
import { seen } from "./fake-view";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/review/ReviewParts", async () =>
  (await import("./fake-view")).fakeView("ReviewParts"),
);
vi.mock("../../src/viewer/slides/SlideView", async () =>
  (await import("./fake-view")).fakeView("SlideView"),
);
vi.mock("../../src/viewer/table/sql/SqlBar", async () =>
  (await import("./fake-view")).fakeView("SqlBar"),
);
vi.mock("../../src/viewer/system/SystemPreview", async () =>
  (await import("./fake-view")).fakeView("SystemPreview"),
);

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const src: string = fileURLToPath(new URL("../../src/", import.meta.url));
const read = (rel: string): string => readFileSync(`${src}${rel}`, "utf8");
const budgetsDir: string = fileURLToPath(new URL("../../lazy-chunks.d/", import.meta.url));
const budget = (name: string): number =>
  (JSON.parse(readFileSync(`${budgetsDir}${name}.json`, "utf8")) as { kb: number }).kb;

const SLOTS: [string, string, string][] = [
  ["viewer/review/ReviewSlot.tsx", "ReviewParts", "ReviewSlot"],
  ["viewer/slides/SlideViewSlot.tsx", "SlideView", "SlideViewSlot"],
  ["viewer/table/sql/SqlBarSlot.tsx", "SqlBar", "SqlBarSlot"],
  ["viewer/system/SystemPreviewSlot.tsx", "SystemPreview", "SystemPreviewSlot"],
];

const IMPORT =
  /(?:^|\n)\s*(?:import|export)\s+(type\s+)?([^;'"]*?)\s*from\s*["']([^"']+)["']|(?:^|\n)\s*import\s+["']([^"']+)["']/g;

const resolveFrom = (from: string, spec: string): string | null => {
  if (!spec.startsWith(".")) return null;
  const parts: string[] = [];
  for (const part of `${from.slice(0, from.lastIndexOf("/") + 1)}${spec}`.split("/")) {
    if (part === "..") parts.pop();
    else if (part !== "." && part !== "") parts.push(part);
  }
  const base = parts.join("/");
  for (const c of [base, `${base}.ts`, `${base}.tsx`, `${base}/index.ts`, `${base}/index.tsx`]) {
    if (/\.tsx?$/.test(c) && existsSync(`${src}${c}`)) return c;
  }
  return null;
};

// Everything `main.tsx` reaches through static value imports.
const initialModules = (): Set<string> => {
  const seenFiles = new Set<string>();
  const todo = ["main.tsx"];
  while (todo.length > 0) {
    const file = todo.pop() as string;
    if (seenFiles.has(file)) continue;
    seenFiles.add(file);
    for (const m of read(file).matchAll(IMPORT)) {
      const [, typeOnly, names, spec, bare] = m;
      if (typeOnly) continue;
      const list = (names ?? "")
        .replace(/[{}]/g, "")
        .split(",")
        .map((s) => s.trim());
      if (!bare && names?.startsWith("{") && list.every((s) => s === "" || s.startsWith("type ")))
        continue;
      const next = resolveFrom(file, (spec ?? bare) as string);
      if (next) todo.push(next);
    }
  }
  return seenFiles;
};

const staticImportOf = (spec: string) =>
  new RegExp(
    `(?:^|\\n)\\s*(?:import(?!\\s+type\\b)|export)\\b[^;]*?from\\s*["']${spec}["']` +
      `|(?:^|\\n)\\s*import\\s*["']${spec}["']`,
  );

const BUDGETS: Record<string, number> = {
  ReviewParts: 6,
  SqlBar: 3,
  SlideView: 8,
  SystemPreview: 3,
  CodeView: 18,
  TableView: 13,
  HtmlView: 6,
  PptxView: 5,
  NotebookView: 10,
  PdfView: 11,
  ViewerView: 7,
  SettingsView: 7,
  ImageView: 5,
};

const fakeFile = {
  id: "v-fake-1",
  path: "/fake/repo/alpha.bin",
  name: "alpha.bin",
  kind: "other",
  bytes: 12,
  modifiedMs: 1_700_000_000_000,
  mediaType: null,
  language: null,
  tooLarge: false,
  repo: null,
  relative: null,
  quickLook: false,
};

const PROPS: Record<string, Record<string, unknown>> = {
  ReviewSlot: {
    file: { ...fakeFile, kind: "code", name: "alpha.ts", path: "/fake/repo/alpha.ts" },
    cwd: "/fake/repo",
    model: null,
    lines: ["fake line"],
    mode: "file",
    agentBusy: false,
    editing: false,
    baseHash: null,
    ends: "lf",
    sendToSession: vi.fn(),
    reviewSessions: vi.fn(() => []),
    onReload: vi.fn(),
    guard: vi.fn(),
  },
  SlideViewSlot: {
    file: { ...fakeFile, kind: "pptx" },
    deck: { width: 9_144_000, height: 6_858_000, slides: [], truncated: false },
    visible: true,
  },
  SqlBarSlot: { info: { tableId: "t-fake-1" }, tool: { found: false }, onResult: vi.fn() },
  SystemPreviewSlot: { file: fakeFile, reason: "other" },
};

const LOADERS: Record<string, () => Promise<unknown>> = {
  ReviewSlot: () => import("../../src/viewer/review/ReviewSlot"),
  SlideViewSlot: () => import("../../src/viewer/slides/SlideViewSlot"),
  SqlBarSlot: () => import("../../src/viewer/table/sql/SqlBarSlot"),
  SystemPreviewSlot: () => import("../../src/viewer/system/SystemPreviewSlot"),
};

test("follow_up_slots_are_lazy", async () => {
  // The system preview slot mounts its view only on Windows.
  vi.spyOn(navigator, "platform", "get").mockReturnValue("Win32");
  for (const [slot, view] of SLOTS) {
    const text = read(slot);
    const lazyImport = new RegExp(
      `lazy\\(\\s*(?:async\\s*)?\\(\\)\\s*=>\\s*import\\(\\s*["']\\./${view}(?:\\.tsx)?["']`,
    );
    expect(text, `${slot} loads ${view} through lazy`).toMatch(lazyImport);
    expect(text, `${slot} imports ${view} only lazily`).not.toMatch(
      staticImportOf(`\\./${view}(?:\\.tsx)?`),
    );
  }

  const initial = initialModules();
  expect(initial.has("App.tsx"), [...initial].join(", ")).toBe(true);
  expect(initial.has("workspace/drop/PaneDrop.tsx"), "the pane drop target is initial").toBe(true);
  expect(initial.has("viewer/viewerApi.ts"), "no initial module imports viewerApi.ts").toBe(false);
  for (const [slot, view] of SLOTS) {
    const dir = slot.slice(0, slot.lastIndexOf("/") + 1);
    expect(initial.has(`${dir}${view}.tsx`), `${view} stays out of the first chunk`).toBe(false);
  }

  for (const [name, kb] of Object.entries(BUDGETS)) {
    expect(budget(name), `lazy-chunks.d/${name}.json`).toBe(kb);
  }

  for (const [slot, view, exported] of SLOTS) {
    const mod = (await LOADERS[exported]()) as unknown as Record<
      string,
      ComponentType<Record<string, unknown>> | undefined
    >;
    const Slot = mod[exported] ?? mod.default;
    if (!Slot) throw new Error(`${slot} exports no ${exported}`);
    render(<Slot {...PROPS[exported]} />);
    expect(await screen.findByText(`Fake ${view}`)).toBeInTheDocument();
    expect(seen.props[view]).toMatchObject(
      Object.fromEntries(
        Object.entries(PROPS[exported]).filter(([, v]) => typeof v !== "function"),
      ),
    );
    cleanup();
  }
});
