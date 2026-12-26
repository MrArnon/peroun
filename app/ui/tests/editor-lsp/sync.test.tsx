import { ChangeSet, EditorSelection, EditorState, Text } from "@codemirror/state";
import { act, cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";
import type { TextChange } from "../../src/api";
import { SYNC_EVERY_MS, toChanges } from "../../src/editor/lsp/sync";
import { stubLayout } from "../helpers/editor";
import { DOC_ID, findStatus, mocked, mountEditor, pause, resetApi, typeText } from "./harness";

vi.mock("../../src/editor/editorApi", async () => (await import("./mocks")).editorApiMock());
vi.mock("@tauri-apps/api/event", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/event")>()),
  ...(await import("./mocks")).eventMock(),
}));
vi.mock("@tauri-apps/api/core", async (importOriginal) => ({
  ...(await importOriginal<typeof import("@tauri-apps/api/core")>()),
  invoke: vi.fn(() => new Promise(() => {})),
}));
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn(() => new Promise(() => {})),
}));

beforeAll(stubLayout);
beforeEach(resetApi);
afterEach(cleanup);

// The core's rule: each change applies to the result of the ones before it.
function apply(text: string, changes: TextChange[]): string {
  let out = text;
  for (const change of changes) {
    if (change.range === null) {
      out = change.text;
      continue;
    }
    const lines = out.split("\n");
    const at = (p: { line: number; character: number }) => {
      let offset = 0;
      for (let i = 0; i < p.line; i++) offset += lines[i].length + 1;
      return offset + Math.min(p.character, lines[p.line].length);
    };
    const from = at(change.range.start);
    const to = at(change.range.end);
    out = out.slice(0, from) + change.text + out.slice(to);
  }
  return out;
}

const point = (line: number, character: number) => ({ line, character });

test("changes_are_sent_as_utf16_ranges", async () => {
  expect(SYNC_EVERY_MS).toBe(100);
  const { view } = await mountEditor({ text: "é😀\nsecond line\n" });
  await findStatus(/starting python/i);
  // The status shows before React runs the effect that attaches the sync; text typed earlier
  // is rightly sent whole.
  await act(async () => {});
  const typedAt = Date.now();
  typeText(view, "x", 3);
  await waitFor(() => expect(mocked("lspChange")).toHaveBeenCalled(), { timeout: 1000 });
  expect(Date.now() - typedAt).toBeLessThan(1000);
  expect(mocked("lspChange")).toHaveBeenCalledWith(DOC_ID, 2, [
    { range: { start: point(0, 3), end: point(0, 3) }, text: "x" },
  ]);
  expect(view.state.doc.toString()).toBe("é😀x\nsecond line\n");

  const before = Text.of(["ab", "cd", "ef"]);
  const deletion = ChangeSet.of([{ from: 1, to: 7 }], before.length);
  expect(toChanges(deletion, before)).toEqual([
    { range: { start: point(0, 1), end: point(2, 1) }, text: "" },
  ]);
  const emoji = Text.of(["é😀 tail"]);
  expect(toChanges(ChangeSet.of([{ from: 3, insert: "x" }], emoji.length), emoji)).toEqual([
    { range: { start: point(0, 3), end: point(0, 3) }, text: "x" },
  ]);
});

test("multi_cursor_changes_apply_in_sequence", async () => {
  const state = EditorState.create({
    doc: "abcdefgh",
    selection: EditorSelection.create([EditorSelection.cursor(2), EditorSelection.cursor(6)]),
    extensions: EditorState.allowMultipleSelections.of(true),
  });
  const tr = state.update(state.replaceSelection("x"));
  const changes = toChanges(tr.changes, state.doc);
  expect(changes).toEqual([
    { range: { start: point(0, 6), end: point(0, 6) }, text: "x" },
    { range: { start: point(0, 2), end: point(0, 2) }, text: "x" },
  ]);
  expect(apply("abcdefgh", changes)).toBe(tr.state.doc.toString());
  expect(tr.state.doc.toString()).toBe("abxcdefxgh");

  const { view } = await mountEditor({ text: "abcdefgh" });
  await findStatus(/starting python/i);
  act(() => {
    view.dispatch({
      selection: EditorSelection.create([EditorSelection.cursor(2), EditorSelection.cursor(6)]),
    });
  });
  act(() => {
    view.dispatch({ ...view.state.replaceSelection("x"), userEvent: "input.type" });
  });
  expect(view.state.doc.toString()).toBe("abxcdefxgh");
  await waitFor(() => expect(mocked("lspChange")).toHaveBeenCalled());
  const [, version, sent] = mocked("lspChange").mock.calls[0];
  expect(version).toBe(2);
  expect(sent[0].range.start.character).toBe(6);
  expect(apply("abcdefgh", sent)).toBe(view.state.doc.toString());
});

test("resync_sends_the_whole_text", async () => {
  mocked("lspChange").mockResolvedValueOnce({ resync: true });
  const { view } = await mountEditor({ text: "one\ntwo\n" });
  await findStatus(/starting python/i);
  typeText(view, "x", 0);
  await waitFor(() => expect(mocked("lspChange")).toHaveBeenCalledTimes(1));
  expect(mocked("lspChange").mock.calls[0][1]).toBe(2);
  await pause(300);
  if (mocked("lspChange").mock.calls.length === 1) typeText(view, "y", 1);
  await waitFor(() => expect(mocked("lspChange").mock.calls.length).toBeGreaterThanOrEqual(2));
  const [docId, version, changes] = mocked("lspChange").mock.calls[1];
  expect(docId).toBe(DOC_ID);
  expect(version).toBe(3);
  expect(changes).toHaveLength(1);
  expect(changes[0].range).toBeNull();
  expect(["xone\ntwo\n", "xyone\ntwo\n"]).toContain(changes[0].text);
  expect(changes[0].text).toBe(view.state.doc.toString());
});
