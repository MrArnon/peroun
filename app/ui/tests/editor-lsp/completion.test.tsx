import { snippet, startCompletion } from "@codemirror/autocomplete";
import { EditorState } from "@codemirror/state";
import { EditorView } from "@codemirror/view";
import { act, cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";
import type { CompletionItem, CompletionList, Position } from "../../src/api";
import { toTemplate } from "../../src/editor/lsp/snippets";
import { key, stubLayout } from "../helpers/editor";
import { DOC_ID, item, lspDoc, mocked, mountEditor, pause, resetApi, untilCalled } from "./harness";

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

const labels = () =>
  [...document.querySelectorAll(".cm-completionLabel")].map((el) => el.textContent ?? "");

// Items whose range covers the typed word, from the start of the line to the cursor.
function answer(items: Partial<CompletionItem>[]) {
  return async (_doc: string, position: Position): Promise<CompletionList> => ({
    incomplete: false,
    items: items.map((over, index) =>
      item({ index, range: { start: { line: 0, character: 0 }, end: position }, ...over }),
    ),
  });
}

async function ready() {
  mocked("lspOpen").mockResolvedValue(lspDoc("ready"));
  const mounted = await mountEditor({ text: "" });
  await waitFor(() => expect(mocked("lspOpen")).toHaveBeenCalled());
  return mounted;
}

// Retyping replaces the text, so the word before the cursor stays "f".
async function typeUntilAsked(view: EditorView) {
  await untilCalled(() => {
    act(() => {
      view.dispatch({
        changes: { from: 0, to: view.state.doc.length, insert: "f" },
        selection: { anchor: 1 },
        userEvent: "input.type",
      });
    });
  }, mocked("lspComplete"));
}

async function accept(view: EditorView) {
  await pause(150);
  let handled = false;
  act(() => {
    handled = key(view, "Enter");
  });
  expect(handled).toBe(true);
}

test("completion_lists_and_accepts", async () => {
  mocked("lspComplete").mockImplementation(
    answer([
      { label: "fake_alpha", detail: "fake detail alpha", insert: "fake_alpha" },
      { label: "fake_beta", detail: "fake detail beta", insert: "fake_beta()" },
    ]),
  );
  const { view } = await ready();
  await typeUntilAsked(view);
  expect(mocked("lspComplete").mock.calls[0][0]).toBe(DOC_ID);
  expect(mocked("lspComplete").mock.calls[0][1]).toEqual({ line: 0, character: 1 });
  await waitFor(() => expect(labels()).toEqual(["fake_alpha", "fake_beta"]));
  const details = [...document.querySelectorAll(".cm-completionDetail")].map(
    (el) => el.textContent,
  );
  expect(details).toEqual(["fake detail alpha", "fake detail beta"]);
  await accept(view);
  expect(view.state.doc.toString()).toBe("fake_alpha");
  await waitFor(() => expect(labels()).toEqual([]));
});

test("documentation_is_resolved_and_shown_as_text", async () => {
  mocked("lspComplete").mockImplementation(
    answer([{ label: "fake_alpha", documentation: null, index: 7 }]),
  );
  mocked("lspResolve").mockResolvedValue(
    item({ label: "fake_alpha", documentation: "Fake <b>doc</b> text", index: 7 }),
  );
  const { view } = await ready();
  await typeUntilAsked(view);
  await waitFor(() => expect(labels()).toEqual(["fake_alpha"]));
  await waitFor(() => expect(mocked("lspResolve")).toHaveBeenCalledWith(DOC_ID, 7));
  await waitFor(() =>
    expect(document.querySelector(".cm-completionInfo")?.textContent).toContain(
      "Fake <b>doc</b> text",
    ),
  );
  expect(document.querySelector(".cm-completionInfo b")).toBeNull();
});

const selected = (view: EditorView) =>
  view.state.sliceDoc(view.state.selection.main.from, view.state.selection.main.to);

// biome-ignore lint/suspicious/noTemplateCurlyInString: the protocol's snippet syntax
const SNIPPET = "f(${1:a}, $2)$0";

test("snippets_select_the_first_placeholder", async () => {
  const good = toTemplate(SNIPPET);
  expect(good.plain).toBe("f(a, )");
  const parent = document.createElement("div");
  document.body.append(parent);
  const plain = new EditorView({ state: EditorState.create({ doc: "" }), parent });
  snippet(good.template)(plain, null, 0, 0);
  expect(plain.state.doc.toString()).toBe("f(a, )");
  expect(selected(plain)).toBe("a");
  plain.destroy();
  parent.remove();
  expect(toTemplate("f(${1:").plain).toBe("f(");

  mocked("lspComplete").mockImplementation(
    answer([{ label: "fake_snip", insert: SNIPPET, snippet: true }]),
  );
  const first = await ready();
  await typeUntilAsked(first.view);
  await waitFor(() => expect(labels()).toEqual(["fake_snip"]));
  await accept(first.view);
  expect(first.view.state.doc.toString()).toBe("f(a, )");
  expect(selected(first.view)).toBe("a");
  cleanup();

  mocked("lspComplete").mockReset();
  mocked("lspComplete").mockImplementation(
    answer([{ label: "fake_bad", insert: "f(${1:", snippet: true }]),
  );
  const second = await ready();
  await typeUntilAsked(second.view);
  await waitFor(() => expect(labels()).toEqual(["fake_bad"]));
  await accept(second.view);
  expect(second.view.state.doc.toString()).toBe("f(");
});

test("older_completion_answers_are_dropped", async () => {
  let first: (list: CompletionList) => void = () => {};
  mocked("lspComplete")
    .mockImplementationOnce(() => new Promise<CompletionList>((resolve) => (first = resolve)))
    .mockImplementation(answer([{ label: "fake_beta" }]));
  const { view } = await ready();
  await untilCalled(() => act(() => void startCompletion(view)), mocked("lspComplete"));
  act(() => view.dispatch({ selection: { anchor: 0 } }));
  act(() => void startCompletion(view));
  await waitFor(() => expect(mocked("lspComplete")).toHaveBeenCalledTimes(2));
  await waitFor(() => expect(labels()).toEqual(["fake_beta"]));
  const old = await answer([{ label: "fake_alpha" }])(DOC_ID, { line: 0, character: 0 });
  await act(async () => first(old));
  await pause(300);
  expect(labels()).toEqual(["fake_beta"]);
});
