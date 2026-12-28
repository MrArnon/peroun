// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync, statSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { join } from "node:path";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as viewerApi from "../../src/viewer/viewerApi";
import { mockVirtuoso } from "../helpers/virtuoso";
import { fakeInfo, fakeTool, filterButton, renderTable, resetCore } from "./helpers";

const state = vi.hoisted(() => ({ loads: 0 }));

vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/viewer/table/sql/SqlBar", () => {
  state.loads++;
  const SqlBar = () => <p>Fake SQL bar</p>;
  return { SqlBar, default: SqlBar };
});

beforeEach(() => {
  mockVirtuoso();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

const src: string = fileURLToPath(new URL("../../src/", import.meta.url));

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name: string) => {
    const path: string = join(dir, name);
    if (statSync(path).isDirectory()) return sources(path);
    return /\.tsx?$/.test(name) ? [path] : [];
  });
}

test("sql_bar_is_lazy", async () => {
  for (const path of sources(src)) {
    const text: string = readFileSync(path, "utf8");
    const imports = [...text.matchAll(/import\s+([^;]*?)\s*from\s*["']([^"']+)["']/g)];
    for (const [, what, from] of imports) {
      if (!/(^|\/)SqlBar$/.test(from) || /^type\b/.test(what)) continue;
      throw new Error(`${path} imports SqlBar statically`);
    }
  }

  resetCore(fakeInfo(), fakeTool({ found: false, path: null, version: null, usable: false }));
  renderTable();
  expect(await screen.findByText("fake-c-0")).toBeInTheDocument();
  fireEvent.click(filterButton());
  await waitFor(() => expect(viewerApi.queryTool).toHaveBeenCalled());
  expect(state.loads).toBe(0);

  cleanup();
  resetCore();
  renderTable();
  expect(await screen.findByText("fake-c-0")).toBeInTheDocument();
  await waitFor(() => expect(screen.getByRole("button", { name: "SQL" })).toBeEnabled());
  expect(state.loads).toBe(0);

  fireEvent.click(screen.getByRole("button", { name: "SQL" }));
  expect(await screen.findByText("Fake SQL bar")).toBeInTheDocument();
  expect(state.loads).toBe(1);
});
