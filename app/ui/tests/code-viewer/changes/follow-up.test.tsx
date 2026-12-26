import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { TextContent } from "../../../src/api";
import * as api from "../../../src/api";
import * as viewerApi from "../../../src/viewer/viewerApi";
import { mockVirtuoso } from "../../helpers/virtuoso";
import { add, ctx, del, diff, file, hunk, mount, textOf, tinted } from "./support";

vi.mock("../../../src/api", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../../src/api")>()),
  gitFileDiff: vi.fn(),
}));
vi.mock("../../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../../src/viewer/viewerApi")>()),
  viewerText: vi.fn(),
  viewerStat: vi.fn(),
  gitFileDiffFull: vi.fn(),
}));
vi.mock("../../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn((text: string) =>
    Promise.resolve(text.split("\n").map((t) => [{ text: t, type: null }])),
  ),
}));

mockVirtuoso();

const lines = [ctx("kept row", 1, 1), del("old row", 2), add("new row", 2)];
const FULL = diff([hunk(lines)]);
const text = (t: string): TextContent => ({ text: t, encoding: "utf-8", crlf: false });

beforeEach(() => {
  localStorage.clear();
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValue(null);
  vi.mocked(viewerApi.viewerText)
    .mockReset()
    .mockResolvedValue(text(textOf(lines)));
  vi.mocked(viewerApi.gitFileDiffFull).mockReset().mockResolvedValue(FULL);
  vi.mocked(api.gitFileDiff).mockReset().mockResolvedValue(FULL);
});

afterEach(cleanup);

test("show_diff_moves_focus_to_the_view_radio", async () => {
  await mount();
  const show = await screen.findByRole("button", { name: "Show diff" });
  show.focus();
  fireEvent.click(show);
  const radio = screen.getByRole("radio", { name: "Diff" });
  await waitFor(() => expect(radio).toBeChecked());
  expect(document.activeElement).toBe(radio);
});

test("another_files_answer_never_overlays_this_one", async () => {
  const view = await mount();
  await waitFor(() => expect(tinted().length).toBeGreaterThan(0));
  vi.mocked(viewerApi.gitFileDiffFull).mockReturnValue(new Promise(() => {}));
  vi.mocked(viewerApi.viewerText).mockResolvedValue(text("other one\nother two\n"));
  view.rerender({
    file: file({
      id: "fake-id-2",
      path: "/fake/repo/src/bravo.txt",
      name: "bravo.txt",
      repo: { cwd: "/fake/repo", path: "src/bravo.txt" },
    }),
  });
  expect(await screen.findByText("other two")).toBeInTheDocument();
  expect(tinted()).toHaveLength(0);
});

test("side_by_side_has_a_name", async () => {
  localStorage.setItem("peroun.viewer.diffLayout", "side");
  await mount({ mode: "diff" });
  expect(await screen.findByRole("figure", { name: "Diff, side by side" })).toBeInTheDocument();
});

test("an_error_shows_its_message", async () => {
  vi.mocked(viewerApi.gitFileDiffFull).mockRejectedValue(new Error("fake failure"));
  await mount();
  expect(await screen.findByText("fake failure")).toBeInTheDocument();
  expect(document.body.textContent).not.toContain("Error:");
});
