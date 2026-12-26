import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import { drop, setDirty } from "../../src/editor/dirty";
import * as viewerApi from "../../src/viewer/viewerApi";
import { add, ctx, del, diff, file, hunk, mount } from "../code-viewer/changes/support";
import { mockVirtuoso } from "../helpers/virtuoso";

vi.mock("../../src/api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/api")>()),
  gitFileDiff: vi.fn(),
}));
vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  viewerText: vi.fn(),
  viewerStat: vi.fn(),
  gitFileDiffFull: vi.fn(),
}));
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn((text: string) =>
    Promise.resolve(text.split("\n").map((t) => [{ text: t, type: null }])),
  ),
}));

mockVirtuoso();

const LINES = [ctx("keep", 1, 1), del("the quick fox", 2), add("the slow fox", 2)];
const NOTE = "The diff shows the saved file";

beforeEach(() => {
  localStorage.clear();
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValue(null);
  vi.mocked(viewerApi.viewerText)
    .mockReset()
    .mockResolvedValue({ text: "keep\nthe slow fox\n", encoding: "utf-8", crlf: false });
  vi.mocked(viewerApi.gitFileDiffFull)
    .mockReset()
    .mockResolvedValue(diff([hunk(LINES)]));
  vi.mocked(api.gitFileDiff)
    .mockReset()
    .mockResolvedValue(diff([hunk(LINES)]));
});

afterEach(() => {
  cleanup();
  drop(file().path);
});

async function inDiffMode() {
  await mount({ mode: "diff" });
  await screen.findByText("the slow fox");
  const radio = screen.queryByRole("radio", { name: "Diff" });
  if (radio && !(radio as HTMLInputElement).checked) fireEvent.click(radio);
  await waitFor(() => expect(document.querySelector(".diff-del, .diff-add")).not.toBeNull());
}

test("diff_note_for_unsaved_files", async () => {
  await inDiffMode();
  expect(screen.queryByText(NOTE)).toBeNull();
  cleanup();

  setDirty(file().path, true);
  await inDiffMode();
  expect(await screen.findByText(NOTE)).toBeInTheDocument();
});
