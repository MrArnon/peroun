import { diagnosticCount } from "@codemirror/lint";
import type { EditorView } from "@codemirror/view";
import { act, cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";
import type { Diagnostic } from "../../src/api";
import { key, stubLayout } from "../helpers/editor";
import {
  DOC_ID,
  emit,
  findStatus,
  mocked,
  mountEditor,
  pause,
  resetApi,
  typeText,
} from "./harness";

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

const DIAGNOSTICS = "lsp://diagnostics";

const diag = (line: number, from: number, to: number, over: Partial<Diagnostic> = {}) => ({
  range: { start: { line, character: from }, end: { line, character: to } },
  severity: "error" as const,
  message: "fake error",
  source: "fake-pyls",
  code: null,
  ...over,
});

const ERROR = diag(0, 6, 10, { message: "<b>x</b> fake error" });
const WARNING = diag(1, 0, 5, { severity: "warning", message: "fake warning" });

async function send(view: EditorView, version: number | null, items: Diagnostic[], count: number) {
  await waitFor(() => {
    emit(DIAGNOSTICS, { docId: DOC_ID, version, items });
    expect(diagnosticCount(view.state)).toBe(count);
  });
}

async function ready() {
  const mounted = await mountEditor();
  await findStatus(/starting python/i);
  return mounted;
}

test("diagnostics_show_marks_and_messages_as_text", async () => {
  const { view } = await ready();
  await send(view, 1, [ERROR, WARNING], 2);
  await screen.findByText(/1 error, 1 warning/);
  const gutters = view.dom.querySelector(".cm-gutters");
  await waitFor(() => {
    expect(gutters?.textContent).toContain("✕");
    expect(gutters?.textContent).toContain("▲");
  });

  act(() => {
    key(view, "F8");
  });
  await waitFor(() => expect(document.body.textContent).toContain("<b>x</b> fake error"));
  expect(document.querySelector("b")).toBeNull();
  act(() => emit(DIAGNOSTICS, { docId: "fake-doc-other", version: null, items: [] }));
  expect(diagnosticCount(view.state)).toBe(2);
});

test("stale_diagnostics_are_dropped", async () => {
  const { view } = await ready();
  await send(view, null, [ERROR], 1);
  await screen.findByText(/1 error/);
  typeText(view, "x", view.state.doc.length);
  await waitFor(() => expect(mocked("lspChange")).toHaveBeenCalled());
  expect(mocked("lspChange").mock.calls[0][1]).toBe(2);
  await pause(50);

  act(() => emit(DIAGNOSTICS, { docId: DOC_ID, version: 1, items: [ERROR, WARNING] }));
  await pause(300);
  expect(diagnosticCount(view.state)).toBe(1);
  expect(screen.queryAllByText(/1 warning/)).toHaveLength(0);

  await send(view, 2, [ERROR, WARNING], 2);
  await screen.findByText(/1 error, 1 warning/);
});

test("problems_step_with_f8", async () => {
  const { view } = await ready();
  await send(view, 1, [ERROR, WARNING], 2);
  expect(view.state.selection.main.head).toBe(0);
  act(() => {
    key(view, "F8");
  });
  expect(view.state.selection.main.from).toBe(6);
  act(() => {
    key(view, "F8");
  });
  expect(view.state.selection.main.from).toBe(11);
  act(() => {
    key(view, "F8", { shift: true });
  });
  expect(view.state.selection.main.from).toBe(6);
});
