import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { drop, type EditorHandle, park, setDirty } from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import * as viewerApi from "../../src/viewer/viewerApi";
import { mockVirtuoso } from "../helpers/virtuoso";
import {
  answerFixture,
  changeButtons,
  flush,
  HASH,
  isOff,
  mount,
  type Outcome,
  repoFile,
  resetMocks,
  tooltipOf,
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
const dirtyPaths: string[] = [];

beforeEach(() => {
  resetMocks();
  virtuoso.setRange(0, 999);
});

afterEach(() => {
  cleanup();
  for (const path of dirtyPaths.splice(0)) drop(path);
});

const AFTER = { hash: "fake-hash-after-reject", bytes: 40, modifiedMs: 2_000 };
const revert = () => vi.mocked(viewerApi.viewerChangeRevert);
const textReads = () => vi.mocked(viewerApi.viewerText).mock.calls.length;
const answer = (outcome: Outcome) => revert().mockResolvedValue(outcome);

async function threeView(over: Parameters<typeof mount>[1] = {}) {
  const file = repoFile("three.txt", "three.txt");
  const loaded = answerFixture(file, "three");
  await mount(file, over);
  const rejects = await changeButtons("Reject", 3);
  return { file, loaded, rejects };
}

test("reject_calls_the_core_and_reloads", async () => {
  const { file, loaded, rejects } = await threeView();
  answer({ kind: "reverted", base: AFTER, before: "fake text before the reject\n" });
  const reads = textReads();
  fireEvent.click(rejects[1]);

  await waitFor(() => expect(revert()).toHaveBeenCalledTimes(1));
  const second = loaded.hunks[0].changes[1];
  expect(revert()).toHaveBeenCalledWith(
    file.id,
    file.repo?.cwd,
    { oldStart: second.oldStart, newStart: second.newStart, fingerprint: second.fingerprint },
    HASH,
  );
  expect(revert().mock.calls[0][2]).toEqual({
    oldStart: 10,
    newStart: 10,
    fingerprint: "5ed9163a48e6731c0d42078621a09d7a702fe06353c14099879a2406ab696f22",
  });
  await waitFor(() => expect(textReads()).toBeGreaterThan(reads));
  expect(await screen.findByText(/Change rejected/)).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Undo" })).toBeInTheDocument();
  expect(editorApi.editorSave).not.toHaveBeenCalled();
});

test("undo_writes_back_by_hash", async () => {
  const file = repoFile("crlf.txt", "crlf.txt");
  const loaded = answerFixture(file, "crlf", { crlf: true });
  await mount(file);
  const rejects = await changeButtons("Reject", 2);
  answer({ kind: "reverted", base: AFTER, before: "one\r\nTWO\r\nthree\r\nfour\r\nfive\r\n" });
  vi.mocked(editorApi.editorSave).mockResolvedValue({
    kind: "saved",
    base: { hash: "fake-hash-after-undo", bytes: 41, modifiedMs: 3_000 },
  });
  fireEvent.click(rejects[0]);
  await waitFor(() => expect(revert()).toHaveBeenCalledTimes(1));
  const first = loaded.hunks[0].changes[0];
  expect(revert().mock.calls[0][2]).toEqual({
    oldStart: first.oldStart,
    newStart: first.newStart,
    fingerprint: first.fingerprint,
  });

  const undo = await screen.findByRole("button", { name: "Undo" });
  const reads = textReads();
  fireEvent.click(undo);
  await waitFor(() => expect(editorApi.editorSave).toHaveBeenCalledTimes(1));
  expect(editorApi.editorSave).toHaveBeenCalledWith(
    file.id,
    "one\r\nTWO\r\nthree\r\nfour\r\nfive\r\n",
    AFTER.hash,
    "crlf",
  );
  await waitFor(() => expect(textReads()).toBeGreaterThan(reads));
});

test("refused_shows_the_core_line", async () => {
  const { rejects } = await threeView();
  const line = "Fake read-only line from the editor";
  answer({ kind: "refused", line });
  fireEvent.click(rejects[0]);
  expect(await screen.findByText(line)).toBeInTheDocument();
  expect(revert()).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
  expect(editorApi.editorSave).not.toHaveBeenCalled();
});

test("moved_and_changed_answers_reload", async () => {
  const cases: [Outcome, string][] = [
    [{ kind: "moved" }, "The change moved; look again"],
    [{ kind: "changed" }, "The file changed; look again"],
  ];
  for (const [outcome, line] of cases) {
    const { rejects } = await threeView();
    answer(outcome);
    const reads = textReads();
    fireEvent.click(rejects[2]);
    expect(await screen.findByText(line)).toBeInTheDocument();
    await waitFor(() => expect(textReads()).toBeGreaterThan(reads));
    expect(screen.queryByRole("button", { name: "Undo" })).toBeNull();
    cleanup();
    revert().mockReset();
  }
});

const handle = (): EditorHandle => ({
  save: vi.fn(async () => true),
  discard: vi.fn(),
  blocked: () => null,
});

async function expectOff(rejects: HTMLElement[], reason: string | null) {
  for (const button of rejects) {
    expect(isOff(button), button.getAttribute("aria-label") ?? "").toBe(true);
    if (reason !== null) expect(tooltipOf(button)).toContain(reason);
    fireEvent.click(button);
  }
  await flush();
  expect(revert()).not.toHaveBeenCalled();
}

test("reject_is_off_during_a_turn_and_with_edits", async () => {
  const busy = await threeView({ agentBusy: true });
  await expectOff(busy.rejects, "Wait for the agent's turn to end");
  cleanup();

  const file = repoFile("three.txt", "three.txt");
  dirtyPaths.push(file.path);
  park(file.path, { text: "fake unsaved text" }, handle());
  setDirty(file.path, true);
  answerFixture(file, "three");
  await mount(file);
  await expectOff(await changeButtons("Reject", 3), "Save or discard your edits first");
  cleanup();

  const unread = repoFile("three.txt", "three.txt");
  answerFixture(unread, "three");
  vi.mocked(viewerApi.viewerText).mockReturnValue(new Promise(() => {}));
  await mount(unread, { mode: "diff" });
  await expectOff(await changeButtons("Reject", 3), null);
  cleanup();

  const free = await threeView();
  for (const button of free.rejects) expect(isOff(button)).toBe(false);
});
