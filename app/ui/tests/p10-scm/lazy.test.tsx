// @ts-expect-error the UI's types leave out Node.js
import { readdirSync, readFileSync, statSync } from "node:fs";
// @ts-expect-error the UI's types leave out Node.js
import { join } from "node:path";
// @ts-expect-error the UI's types leave out Node.js
import { fileURLToPath } from "node:url";
import { act, cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { StatusList } from "../../src/api";
import * as api from "../../src/api";
import * as scm from "../../src/changes/scmApi";
import * as editorApi from "../../src/editor/editorApi";
import { mount, resetAll } from "./support";

const loads = vi.hoisted(() => ({ scm: 0 }));

vi.mock("../../src/api");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/changes/scmApi");
vi.mock("../../src/workspace/repoSignal", { spy: true });
vi.mock("../../src/changes/scm/SourceControl", () => {
  loads.scm++;
  const SourceControl = () => <p>Fake source control</p>;
  return { SourceControl, default: SourceControl };
});

beforeEach(() => {
  resetAll();
});

afterEach(cleanup);

const src: string = fileURLToPath(new URL("../../src/", import.meta.url));

function sources(dir: string): string[] {
  return readdirSync(dir).flatMap((name: string) => {
    const path: string = join(dir, name);
    if (statSync(path).isDirectory()) return sources(path);
    return /\.tsx?$/.test(name) ? [path] : [];
  });
}

const notRepo: StatusList = { repo: false, branch: null, entries: [], truncated: false };

test("the_scm_chunk_loads_with_the_view", async () => {
  for (const path of sources(src)) {
    if (/[\\/]changes[\\/]scm[\\/]/.test(path)) continue;
    const text: string = readFileSync(path, "utf8");
    const imports = [...text.matchAll(/import\s+([^;]*?)\s*from\s*["']([^"']+)["']/g)];
    for (const [, what, from] of imports) {
      if (!/(^|\/)scm\/SourceControl$/.test(from) || /^type\b/.test(what)) continue;
      throw new Error(`${path} imports SourceControl statically`);
    }
  }

  vi.mocked(editorApi.gitStatus).mockReturnValue(new Promise(() => {}));
  vi.mocked(api.gitChanges).mockReturnValue(new Promise(() => {}));
  mount("k-pending");
  await act(async () => {});
  await new Promise((r) => setTimeout(r, 50));
  expect(loads.scm).toBe(0);
  expect(screen.queryByText("Fake source control")).toBeNull();
  cleanup();

  vi.mocked(editorApi.gitStatus).mockResolvedValue(notRepo);
  vi.mocked(api.gitChanges).mockResolvedValue({
    repo: false,
    files: [],
    ignored: [],
    truncated: false,
  });
  mount("k-not-repo");
  await waitFor(() => expect(editorApi.gitStatus).toHaveBeenCalled());
  await act(async () => {});
  await new Promise((r) => setTimeout(r, 50));
  expect(loads.scm).toBe(0);
  expect(screen.queryByText("Fake source control")).toBeNull();
  cleanup();

  resetAll();
  mount("k-repo");
  const fake = await screen.findByText("Fake source control");
  expect(loads.scm).toBe(1);

  const row = await waitFor(() => {
    const found = screen
      .getAllByRole("button")
      .find((b) => (b.textContent ?? "").includes("src/fake-staged.ts"));
    expect(found).toBeDefined();
    return found as HTMLElement;
  });
  expect(fake.compareDocumentPosition(row) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  const refresh = screen.getByRole("button", { name: "Refresh" });
  expect(refresh.compareDocumentPosition(fake) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();
  expect(scm.gitCommit).not.toHaveBeenCalled();
});
