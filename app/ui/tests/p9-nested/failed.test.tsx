import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  clearDirty,
  findItem,
  hasLetter,
  item,
  mount,
  openFolder,
  ROOT,
  resetMocks,
  serve,
  settle,
  st,
  statusOf,
} from "../explorer/helpers";
import { plainFile, repoDir, says, serveStatuses } from "./support";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => resetMocks());

afterEach(() => {
  cleanup();
  clearDirty();
});

test("a_failed_nested_status_says_so", async () => {
  serve({ "": [repoDir("inner")], inner: [plainFile("a.ts")] });
  serveStatuses({ [ROOT]: statusOf([st("inner/", { untracked: true })]) });
  mount();
  await openFolder("inner");
  await findItem("a.ts");
  await settle();
  await waitFor(() => expect(says(item("inner"), "Status not available")).toBe(true));
  expect(item("inner")).toHaveAccessibleDescription(/Repository/);
  expect(hasLetter(item("a.ts"), "U")).toBe(false);
});
