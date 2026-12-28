import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as viewerApi from "../../src/viewer/viewerApi";
import { mockVirtuoso } from "../helpers/virtuoso";
import {
  answerWith,
  bodyText,
  changeButtons,
  field,
  flush,
  focusLine,
  HASH,
  key,
  MAIN,
  mount,
  repoFile,
  resetMocks,
  textCell,
} from "./support";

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

const virtuoso = mockVirtuoso();

beforeEach(() => {
  resetMocks();
  virtuoso.setRange(0, 999);
});

afterEach(cleanup);

test("review_keys", async () => {
  const file = repoFile();
  const answer = answerWith(file, MAIN);
  const second = answer.hunks[0].changes[1];
  vi.mocked(viewerApi.viewerChangeRevert).mockResolvedValue({
    kind: "reverted",
    base: { hash: "fake-hash-after-key", bytes: 30, modifiedMs: 2_000 },
    before: "fake text before the key\n",
  });
  await mount(file);
  await textCell("bravo");
  await changeButtons("Accept", 2);

  key(focusLine(2), "c");
  const form = await screen.findByRole("form");
  const box = field(form);
  box.focus();
  key(box, "a");
  key(box, "r");
  key(box, "c");
  await flush();
  expect(bodyText()).not.toMatch(/of 2 accepted/);
  expect(viewerApi.viewerChangeRevert).not.toHaveBeenCalled();
  expect(screen.getAllByRole("form")).toHaveLength(1);
  fireEvent.keyDown(box, { key: "Escape", code: "Escape" });
  await waitFor(() => expect(screen.queryByRole("form")).toBeNull());

  key(focusLine(12), "a");
  await waitFor(() => expect(bodyText()).toMatch(/1 of 2 accepted/));

  key(focusLine(12), "r");
  await waitFor(() => expect(viewerApi.viewerChangeRevert).toHaveBeenCalledTimes(1));
  expect(viewerApi.viewerChangeRevert).toHaveBeenCalledWith(
    file.id,
    file.repo?.cwd,
    { oldStart: second.oldStart, newStart: second.newStart, fingerprint: second.fingerprint },
    HASH,
  );
  expect(second).toMatchObject({ oldStart: 13, newStart: 12 });
});
