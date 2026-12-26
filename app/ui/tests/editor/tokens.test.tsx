import { EditorView } from "@codemirror/view";
import { act, cleanup, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as editorApi from "../../src/editor/editorApi";
import { TOKENS_DELAY_MS } from "../../src/editor/tokens";
import { type Token, tokenize } from "../../src/viewer/tokens/tokenize";
import { cm, docText, editorText, forgetEditors, mount, resetMocks } from "./support";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/editor/dirty", { spy: true });
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn(),
}));

beforeEach(resetMocks);

afterEach(() => {
  cleanup();
  forgetEditors();
  vi.useRealTimers();
});

type Pending = { text: string; resolve: (lines: Token[][]) => void };

function deferTokens(): Pending[] {
  const calls: Pending[] = [];
  vi.mocked(tokenize).mockImplementation(
    (text: string) =>
      new Promise<Token[][]>((resolve) => {
        calls.push({ text, resolve });
      }),
  );
  return calls;
}

const keywordFirst = (text: string): Token[][] =>
  text.split("\n").map((line) => {
    const at = line.indexOf("let");
    if (at < 0) return [{ text: line, type: null }];
    const out: Token[] = [];
    if (at > 0) out.push({ text: line.slice(0, at), type: null });
    out.push({ text: "let", type: "keyword" });
    out.push({ text: line.slice(at + 3), type: null });
    return out;
  });

const open = (text: string) => vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText(text));
const keyword = () => document.querySelector<HTMLElement>(".cm-content span.tok.tok-keyword");
const wait = (ms: number) =>
  act(async () => {
    await new Promise((resolve) => setTimeout(resolve, ms));
  });

function tokenRanges(view: EditorView) {
  const out: { from: number; to: number }[] = [];
  for (const source of view.state.facet(EditorView.decorations)) {
    const set = typeof source === "function" ? source(view) : source;
    set.between(0, view.state.doc.length, (from, to, value) => {
      const cls = (value.spec as { class?: string }).class ?? "";
      if (/(^|\s)tok-/.test(cls)) out.push({ from, to });
    });
  }
  return out;
}

test("tokens_become_decorations", async () => {
  open("let x\n");
  vi.mocked(tokenize).mockImplementation((text: string) => Promise.resolve(keywordFirst(text)));
  await mount({}, { until: "let x\n" });
  await waitFor(() => expect(keyword()?.textContent).toBe("let"));
  expect(tokenize).toHaveBeenCalledWith("let x\n", "typescript");
  expect(keyword()?.className).toMatch(/(^|\s)tok(\s|$)/);
  expect(docText()).toBe("let x\n");
});

test("large_files_stay_plain", async () => {
  const text = Array.from({ length: 50_001 }, (_, i) => `const n${i} = ${i};`).join("\n");
  open(text);
  await mount({}, { until: text });
  await wait(TOKENS_DELAY_MS + 150);
  expect(tokenize).not.toHaveBeenCalled();
  expect(await screen.findByText(/Highlighting is off for large files/)).toBeInTheDocument();
});

test("tokens_build_only_for_the_viewport", async () => {
  const text = Array.from({ length: 50_000 }, () => "let x").join("\n");
  const calls = deferTokens();
  open(text);
  await mount({}, { until: text });
  await waitFor(() => expect(calls).toHaveLength(1));
  expect(calls[0].text).toBe(text);

  act(() => cm().dispatch({ changes: { from: 0, insert: "a" } }));
  await wait(TOKENS_DELAY_MS * 2);
  expect(tokenize).toHaveBeenCalledTimes(1);

  await act(async () => {
    calls[0].resolve(keywordFirst(text));
  });
  await waitFor(() => expect(tokenRanges(cm()).length).toBeGreaterThan(0));
  const view = cm();
  const { from, to } = view.viewport;
  expect(to).toBeLessThan(view.state.doc.length);
  for (const range of tokenRanges(view)) {
    expect(range.from).toBeGreaterThanOrEqual(from);
    expect(range.to).toBeLessThanOrEqual(to);
  }
  await waitFor(() => expect(calls).toHaveLength(2));
  expect(calls[1].text).toBe(`a${text}`);
});

test("tokens_map_through_edits_until_the_answer", async () => {
  const calls = deferTokens();
  open("let x\n");
  await mount({}, { until: "let x\n" });
  await waitFor(() => expect(calls).toHaveLength(1));
  await act(async () => {
    calls[0].resolve(keywordFirst("let x\n"));
  });
  await waitFor(() => expect(keyword()?.textContent).toBe("let"));

  vi.useFakeTimers({ toFake: ["setTimeout", "clearTimeout"] });
  act(() => cm().dispatch({ changes: { from: 0, insert: "a " } }));
  expect(keyword()?.textContent).toBe("let");
  expect(cm().posAtDOM(keyword() as HTMLElement, 0)).toBe(2);
  await act(async () => {
    await vi.advanceTimersByTimeAsync(TOKENS_DELAY_MS - 1);
  });
  expect(calls).toHaveLength(1);
  await act(async () => {
    await vi.advanceTimersByTimeAsync(1);
  });
  expect(calls).toHaveLength(2);
  expect(calls[1].text).toBe("a let x\n");

  act(() => cm().dispatch({ changes: { from: 0, insert: "b " } }));
  await act(async () => {
    await vi.advanceTimersByTimeAsync(TOKENS_DELAY_MS * 3);
  });
  expect(calls).toHaveLength(2);
  vi.useRealTimers();

  await act(async () => {
    calls[1].resolve(keywordFirst("a let x\n"));
  });
  await waitFor(() => expect(keyword()?.textContent).toBe("let"));
  expect(cm().posAtDOM(keyword() as HTMLElement, 0)).toBe(4);
  expect(docText()).toBe("b a let x\n");
  await waitFor(() => expect(calls).toHaveLength(3));
  expect(calls[2].text).toBe("b a let x\n");
});
