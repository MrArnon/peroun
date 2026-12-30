// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { clearDirty, findItem, openFolder, resetMocks, settle } from "../explorer/helpers";
import {
  answerFileOps,
  contextChoose,
  disk,
  fieldNamed,
  mountTree,
  onPlatform,
  pressEsc,
  RENAME,
} from "./support";

const chunk = vi.hoisted(() => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue("Linux x86_64");
  return { loaded: false };
});

vi.mock("../../src/explorer/actions/FileActions", async (importOriginal) => {
  chunk.loaded = true;
  return await importOriginal();
});
vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => {
  onPlatform("linux");
  resetMocks();
  answerFileOps();
});

afterEach(() => {
  cleanup();
  clearDirty();
});

const source = (rel: string): string =>
  readFileSync(
    new URL(import.meta.url.replace(/tests\/p10-file-actions\/[^/]+$/, `src/${rel}`)),
    "utf8",
  );

const staticImportOf = (name: string) =>
  new RegExp(
    `(?:^|\\n)\\s*(?:import(?!\\s+type\\b)|export)\\b[^;]*?from\\s*["'][^"']*actions/${name}(?:\\.tsx?)?["']`,
  );

test("the_actions_chunk_loads_on_first_use", async () => {
  for (const rel of [
    "explorer/ExplorerPanel.tsx",
    "explorer/Tree.tsx",
    "explorer/ExplorerSlot.tsx",
    "explorer/rows.ts",
    "explorer/useFolders.ts",
  ]) {
    for (const name of ["FileActions", "NameField", "MoveList"]) {
      expect(source(rel), `${rel} imports ${name}`).not.toMatch(staticImportOf(name));
    }
  }
  const lazyImport = /import\(\s*["']\.\/actions\/FileActions(?:\.tsx)?["']\s*\)/;
  expect(
    ["explorer/ExplorerPanel.tsx", "explorer/Tree.tsx"].some((rel) => lazyImport.test(source(rel))),
  ).toBe(true);

  disk();
  mountTree();
  await openFolder("src");
  await findItem("beta.ts");
  await settle();
  expect(chunk.loaded).toBe(false);

  await contextChoose("beta.ts", RENAME);
  const field = await fieldNamed("New name for beta.ts");
  await waitFor(() => expect(chunk.loaded).toBe(true));
  pressEsc(field);
});
