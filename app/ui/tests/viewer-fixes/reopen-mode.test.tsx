import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import * as viewerApi from "../../src/viewer/viewerApi";
import { add, ctx, del, diff, hunk, mount, textOf } from "../code-viewer/changes/support";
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

const lines = [ctx("kept row", 1, 1), del("old row", 2), add("new row", 2)];
const FULL = diff([hunk(lines)]);

beforeEach(() => {
  localStorage.clear();
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValue(null);
  vi.mocked(viewerApi.viewerText)
    .mockReset()
    .mockResolvedValue({ text: textOf(lines), encoding: "utf-8", crlf: false });
  vi.mocked(viewerApi.gitFileDiffFull).mockReset().mockResolvedValue(FULL);
  vi.mocked(api.gitFileDiff).mockReset().mockResolvedValue(FULL);
});

afterEach(cleanup);

test("a new open in the same mode puts that mode back", async () => {
  const view = await mount({ mode: "diff" });
  const radio = (name: string) => screen.getByRole("radio", { name });
  await waitFor(() => expect(radio("Diff")).toBeChecked());
  fireEvent.click(radio("File"));
  await waitFor(() => expect(radio("File")).toBeChecked());
  view.rerender({ mode: "diff", opened: 1 });
  await waitFor(() => expect(radio("Diff")).toBeChecked());
});
