import { ChangeSet, EditorSelection, EditorState, Text, type Transaction } from "@codemirror/state";
import type { EditorView, ViewUpdate } from "@codemirror/view";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { TextChange } from "../../src/api";
import { lspChange } from "../../src/editor/editorApi";
import { MAX_CHANGES, MAX_TRANSACTIONS, makeSync, toChanges } from "../../src/editor/lsp/sync";

vi.mock("../../src/editor/editorApi", async () => (await import("./mocks")).editorApiMock());

const sent = () => vi.mocked(lspChange).mock.calls.map((c) => c[2] as TextChange[]);

beforeEach(() => {
  vi.useFakeTimers();
  vi.mocked(lspChange).mockReset();
  vi.mocked(lspChange).mockResolvedValue({ resync: false });
});
afterEach(() => vi.useRealTimers());

function editor(doc: string) {
  let state = EditorState.create({
    doc,
    extensions: EditorState.allowMultipleSelections.of(true),
  });
  const view = {
    get state() {
      return state;
    },
  } as unknown as EditorView;
  const sync = makeSync("fake-doc", state.doc);
  sync.attach(view);
  const run = (trs: Transaction[]) => {
    state = trs[trs.length - 1].state;
    sync.update({ transactions: trs, state, docChanged: true } as unknown as ViewUpdate);
  };
  return { sync, run, state: () => state };
}

// One transaction that replaces every "a" of "a-a-…" with "b", one change per hit.
function replaceAll(state: EditorState): Transaction {
  const ranges = [];
  for (let i = 0; i < state.doc.length; i += 2) ranges.push(EditorSelection.range(i, i + 1));
  const selected = state.update({ selection: EditorSelection.create(ranges) }).state;
  return selected.update(selected.replaceSelection("b"));
}

test("a flush with more changes than the limit sends the whole text", () => {
  const { run, state } = editor("a-".repeat(MAX_CHANGES + 1));
  run([replaceAll(state())]);
  vi.advanceTimersByTime(200);
  expect(sent()).toEqual([[{ range: null, text: "b-".repeat(MAX_CHANGES + 1) }]]);
});

test("a flush at the limit sends its changes", () => {
  const { run, state } = editor("a-".repeat(MAX_CHANGES));
  run([replaceAll(state())]);
  vi.advanceTimersByTime(200);
  expect(sent()).toHaveLength(1);
  expect(sent()[0]).toHaveLength(MAX_CHANGES);
  expect(sent()[0][0].range).not.toBeNull();
});

test("a flush with more transactions than the limit sends the whole text", () => {
  const { run, state } = editor("");
  for (let i = 0; i <= MAX_TRANSACTIONS; i++) {
    run([state().update({ changes: { from: state().doc.length, insert: "x" } })]);
  }
  vi.advanceTimersByTime(200);
  expect(sent()).toEqual([[{ range: null, text: "x".repeat(MAX_TRANSACTIONS + 1) }]]);
});

test("converting a large change set stays linear", () => {
  vi.useRealTimers();
  const before = Text.of(["a-".repeat(100_000)]);
  const specs = Array.from({ length: 100_000 }, (_, i) => ({
    from: 2 * i,
    to: 2 * i + 1,
    insert: "b",
  }));
  const set = ChangeSet.of(specs, before.length);
  const began = performance.now();
  const changes = toChanges(set, before);
  expect(performance.now() - began).toBeLessThan(2_000);
  expect(changes).toHaveLength(100_000);
  expect(changes[0].range?.start.character).toBe(199_998);
});
