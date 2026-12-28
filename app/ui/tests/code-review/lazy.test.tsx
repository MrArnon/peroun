// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync } from "node:fs";
import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { mockVirtuoso } from "../helpers/virtuoso";
import {
  answerWith,
  changeButtons,
  commentButtonNear,
  flush,
  hover,
  MAIN,
  mount,
  repoFile,
  resetMocks,
  textCell,
} from "./support";

const parts = vi.hoisted(() => ({ loads: 0 }));

vi.mock("../../src/viewer/review/ReviewParts", async (importOriginal) => {
  parts.loads++;
  return importOriginal();
});
vi.mock("../../src/api", async (importOriginal) => {
  const actual = await importOriginal<Record<string, unknown>>();
  const out: Record<string, unknown> = { ...actual, gitFileDiff: vi.fn() };
  for (const [name, value] of Object.entries(actual)) {
    if (/^agent/.test(name) && typeof value === "function") out[name] = vi.fn();
  }
  return out;
});
vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  viewerText: vi.fn(),
  viewerStat: vi.fn(),
  gitFileDiffFull: vi.fn(),
  viewerChangeRevert: vi.fn(),
}));
vi.mock("../../src/editor/editorApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/editor/editorApi")>()),
  editorSave: vi.fn(),
}));
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn((text: string) =>
    Promise.resolve(text.split("\n").map((t) => [{ text: t, type: null }])),
  ),
}));

mockVirtuoso();

beforeEach(resetMocks);

afterEach(cleanup);

const srcUrl = new URL("../../src/", import.meta.url);
const sources = (): { path: string; text: string }[] =>
  (readdirSync(srcUrl, { recursive: true }) as string[])
    .map((path) => path.replaceAll("\\", "/"))
    .filter((path) => /\.(ts|tsx)$/.test(path))
    .map((path) => ({ path, text: readFileSync(new URL(path, srcUrl), "utf8") as string }));

test("review_parts_are_lazy", async () => {
  const staticImport =
    /^\s*(?:import|export)\s[^;]*?from\s+["'][^"']*review\/ReviewParts(?:\.tsx?)?["']/m;
  const bareImport = /^\s*import\s+["'][^"']*review\/ReviewParts(?:\.tsx?)?["']/m;
  for (const { path, text } of sources()) {
    expect(text, path).not.toMatch(staticImport);
    expect(text, path).not.toMatch(bareImport);
  }

  const file = repoFile();
  answerWith(file, MAIN);
  await mount(file);
  const bravo = await textCell("bravo");
  await changeButtons("Accept", 2);
  hover(bravo);
  await flush();
  await flush();
  expect(parts.loads).toBe(0);

  await waitFor(() => expect(commentButtonNear(bravo)).not.toBeNull());
  fireEvent.click(commentButtonNear(bravo) as HTMLElement);
  expect(await screen.findByRole("form")).toBeInTheDocument();
  expect(parts.loads).toBe(1);
});
