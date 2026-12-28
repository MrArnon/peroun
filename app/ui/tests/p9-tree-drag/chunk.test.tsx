// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { clearDirty, resetMocks, settle } from "../explorer/helpers";
import { pointerDown, removePointer } from "./pointer";
import { mountScene, TREE_AT } from "./scene";

const chunk = vi.hoisted(() => ({ loaded: false }));

vi.mock("../../src/workspace/treeDrag/treeDrag", async (importOriginal) => {
  chunk.loaded = true;
  return await importOriginal();
});
vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => resetMocks());

afterEach(() => {
  cleanup();
  clearDirty();
  removePointer();
});

const source = (rel: string): string =>
  readFileSync(
    new URL(import.meta.url.replace(/tests\/p9-tree-drag\/[^/]+$/, `src/${rel}`)),
    "utf8",
  );

const staticImport =
  /(?:^|\n)\s*(?:import(?!\s+type\b)|export)\b[^;]*?from\s*["'][^"']*treeDrag\/treeDrag(?:\.ts)?["']/;

test("the_drag_chunk_loads_on_press", async () => {
  for (const rel of ["explorer/Tree.tsx", "explorer/ExplorerPanel.tsx", "chat/treeDrop.ts"]) {
    expect(source(rel)).not.toMatch(staticImport);
  }

  const s = mountScene();
  const readme = await s.row("README.md");
  await settle();
  expect(chunk.loaded).toBe(false);

  pointerDown(readme, TREE_AT);
  await waitFor(() => expect(chunk.loaded).toBe(true));
});
