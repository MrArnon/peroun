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

const TEXT = "fake new one\n";

test("the editor offers no diff for a new file", async () => {
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(
    diff([hunk([add("fake new one", 1)])], { status: "untracked" }),
  );
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText(TEXT));
  await mount({ file: repoFile() }, { until: TEXT });
  await waitFor(() => expect(viewerApi.gitFileDiffFull).toHaveBeenCalledWith(REPO.cwd, REPO.path));
  expect(await screen.findByText(/Not committed yet/)).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Show diff" })).toBeNull();
});

test("the editor keeps the diff for a tracked file", async () => {
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(diff([]));
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText(TEXT));
  await mount({ file: repoFile() }, { until: TEXT });
  expect(await screen.findByText(/No changes against the last commit/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Show diff" })).toBeInTheDocument();
});
