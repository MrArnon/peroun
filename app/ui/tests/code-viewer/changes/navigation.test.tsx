import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { DiffLine } from "../../../src/api";
import { buildModel } from "../../../src/viewer/code/changes/model";
import * as viewerApi from "../../../src/viewer/viewerApi";
import { mockVirtuoso } from "../../helpers/virtuoso";
import { add, addedRows, ctx, diff, hunk, mount, textOf } from "./support";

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

const virtuoso = mockVirtuoso();

// 60 new lines; lines 5 and 40 were added.
const sixty: DiffLine[] = [];
for (let n = 1, old = 1; n <= 60; n++) {
  if (n === 5 || n === 40) sixty.push(add(`fresh line ${n}`, n));
  else sixty.push(ctx(`line ${n}`, old++, n));
}

const indices = () =>
  virtuoso.scrolls().map((s) => (typeof s === "number" ? s : (s as { index: number }).index));
const press = (target: Element, shiftKey = false) =>
  fireEvent.keyDown(target, { key: "F7", code: "F7", shiftKey });

beforeEach(() => {
  localStorage.clear();
  vi.mocked(viewerApi.viewerStat).mockReset().mockResolvedValue(null);
  vi.mocked(viewerApi.viewerText)
    .mockReset()
    .mockResolvedValue({ text: textOf(sixty), encoding: "utf-8", crlf: false });
  vi.mocked(viewerApi.gitFileDiffFull)
    .mockReset()
    .mockResolvedValue(diff([hunk(sixty)]));
});

afterEach(cleanup);

test("next_and_previous_change", async () => {
  expect(buildModel(diff([hunk(sixty)]), 60).blocks).toEqual([4, 39]);
  await mount();
  await waitFor(() => expect(addedRows()).toHaveLength(2));
  expect(screen.getByRole("button", { name: "Previous change" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Next change" })).toBeInTheDocument();
  const target = screen.getByText("line 10");
  // A slow runner can deliver the view's own first scroll after the rows show; count from
  // the point where scrolling has settled.
  let seen = -1;
  while (seen !== indices().length) {
    seen = indices().length;
    await new Promise((resolve) => setTimeout(resolve, 50));
  }
  const start = indices().length;
  const moves = () => indices().slice(start);

  press(target, true);
  expect(moves()).toEqual([]);
  press(target);
  await waitFor(() => expect(moves()).toEqual([4]));
  press(target);
  await waitFor(() => expect(moves()).toEqual([4, 39]));
  press(target);
  press(target, true);
  await waitFor(() => expect(moves()).toEqual([4, 39, 4]));
  press(target, true);
  fireEvent.click(screen.getByRole("button", { name: "Previous change" }));
  expect(moves()).toEqual([4, 39, 4]);
  fireEvent.click(screen.getByRole("button", { name: "Next change" }));
  await waitFor(() => expect(moves()).toEqual([4, 39, 4, 39]));
});
