import { cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as editorApi from "../../src/editor/editorApi";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  add,
  diff,
  editorText,
  forgetEditors,
  hunk,
  mount,
  REPO,
  repoFile,
  resetMocks,
} from "../editor/support";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/editor/dirty", { spy: true });
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn(),
}));

beforeEach(resetMocks);

afterEach(() => {
  cleanup();
  forgetEditors();
});

const TEXT = "fake new one\nfake new two\n";
const NEW = diff([hunk([add("fake new one", 1), add("fake new two", 2)])], {
  status: "untracked",
});
const MARKS = [
  ".cm-line-added",
  ".cm-line-changed",
  ".cm-gutter-added",
  ".cm-gutter-changed",
  ".cm-gutter-removed",
  ".cm-removed-row",
].join(", ");
const bodyText = () => document.body.textContent ?? "";

test("new_files_show_as_themselves", async () => {
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(NEW);
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText(TEXT));
  await mount({ file: repoFile() }, { until: TEXT });
  await waitFor(() => expect(viewerApi.gitFileDiffFull).toHaveBeenCalledWith(REPO.cwd, REPO.path));
  expect(await screen.findByText(/Not committed yet/)).toBeInTheDocument();
  expect(document.querySelectorAll(MARKS)).toHaveLength(0);
  expect(bodyText()).not.toMatch(/No changes against the last commit/);
  expect(bodyText()).not.toMatch(/Changes against the last commit:/);
});

test("tracked_files_without_changes_keep_the_line", async () => {
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(diff([]));
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText(TEXT));
  await mount({ file: repoFile() }, { until: TEXT });
  expect(await screen.findByText(/No changes against the last commit/)).toBeInTheDocument();
  expect(bodyText()).not.toMatch(/Not committed yet/);
  expect(document.querySelectorAll(MARKS)).toHaveLength(0);
});
