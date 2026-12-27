// @ts-expect-error the UI's types leave out Node.js
import { readFileSync } from "node:fs";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { Suspense } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { VIEWS } from "../../src/viewer/kinds";
import NotebookView from "../../src/viewer/notebook/NotebookView";
import { languageFor } from "../../src/viewer/tokens/languages";
import { notebookRead } from "../../src/viewer/viewerApi";
import { code, FILE, mount, notebook, props, textHost } from "./helpers";
import { codeBlock, list, resetList, setRange, topIndex } from "./mocks";

vi.mock("../../src/viewer/viewerApi", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/viewerApi")>()),
  notebookRead: vi.fn(),
}));
vi.mock("../../src/viewer/tokens/CodeBlock", async () => ({
  CodeBlock: (await import("./mocks")).CodeBlockMock,
}));
vi.mock("../../src/viewer/tokens/languages", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/languages")>()),
  languageFor: vi.fn((hint: string | null) => hint),
}));
vi.mock("react-virtuoso", async () => ({ Virtuoso: (await import("./mocks")).FakeVirtuoso }));

beforeEach(() => {
  resetList();
  codeBlock.mockClear();
  vi.mocked(notebookRead).mockReset();
  vi.mocked(languageFor).mockClear();
});
afterEach(cleanup);

test("cells_in_order_with_labels", async () => {
  const { articles } = await mount(
    notebook([
      { kind: "markdown", source: "Fake heading text", attachments: {} },
      code([], 3),
      { kind: "raw", source: "fake raw text" },
      code([], null),
    ]),
  );
  expect(notebookRead).toHaveBeenCalledWith(FILE.id);
  expect(articles).toHaveLength(4);
  expect(screen.getAllByRole("article", { name: /^Markdown cell \d+$/ })).toEqual([articles[0]]);
  expect(screen.getAllByRole("article", { name: /^Code cell \d+$/ })).toEqual([
    articles[1],
    articles[3],
  ]);
  expect(screen.getAllByRole("article", { name: /^Raw cell \d+$/ })).toEqual([articles[2]]);
  expect(within(articles[0]).getByText("Fake heading text")).toBeInTheDocument();
  expect(within(articles[1]).getByText("In [3]")).toBeInTheDocument();
  expect(within(articles[3]).getByText("In [ ]")).toBeInTheDocument();
  expect(textHost(articles[2], "fake raw text")?.closest("pre")).not.toBeNull();
});

test("markdown_cells_with_attachments", async () => {
  const { articles } = await mount(
    notebook([
      {
        kind: "markdown",
        source: "![a](attachment:alpha.png)",
        attachments: { "alpha.png": { mediaType: "image/png", dataBase64: "ZmFrZS1hbHBoYQ==" } },
      },
    ]),
  );
  const img = within(articles[0]).getByRole("img", { name: "a" });
  expect(img).toHaveAttribute("src", "data:image/png;base64,ZmFrZS1hbHBoYQ==");
});

test("code_is_highlighted_in_the_notebook_language", async () => {
  await mount(notebook([code([], 1)], { language: "python" }));
  await waitFor(() =>
    expect(codeBlock).toHaveBeenCalledWith(
      expect.objectContaining({ text: "print('fake')", language: "python" }),
    ),
  );
  expect(languageFor).toHaveBeenCalledWith("python");
  cleanup();
  codeBlock.mockClear();
  await mount(notebook([code([], 1)], { language: null }));
  await waitFor(() =>
    expect(codeBlock).toHaveBeenCalledWith(
      expect.objectContaining({ text: "print('fake')", language: null }),
    ),
  );
  expect(codeBlock).not.toHaveBeenCalledWith(expect.objectContaining({ language: "python" }));
});

function collapseToggle(): HTMLElement {
  const name = "Collapse outputs";
  return (
    screen.queryByRole("button", { name }) ??
    screen.queryByRole("checkbox", { name }) ??
    screen.getByRole("switch", { name })
  );
}

test("collapse_outputs", async () => {
  const { articles } = await mount(
    notebook([
      code([
        { kind: "text", stream: "stdout", text: "fake collapsible text\n" },
        { kind: "image", mediaType: "image/png", dataBase64: "ZmFrZS1wbmc=" },
      ]),
    ]),
  );
  expect(textHost(articles[0], "fake collapsible text")).not.toBeNull();
  fireEvent.click(collapseToggle());
  const cell = screen.getByRole("article", { name: /^Code cell \d+$/ });
  await waitFor(() => expect(textHost(cell, "fake collapsible text")).toBeNull());
  expect(within(cell).queryByRole("img", { name: "Output image" })).toBeNull();
  expect(within(cell).getByText("2 outputs hidden")).toBeInTheDocument();
  expect(textHost(cell, "print('fake')")).not.toBeNull();
  fireEvent.click(collapseToggle());
  const again = screen.getByRole("article", { name: /^Code cell \d+$/ });
  await waitFor(() => expect(textHost(again, "fake collapsible text")).not.toBeNull());
  expect(within(again).queryByText("2 outputs hidden")).toBeNull();
});

const CUT = /^Parts of this notebook are too large to show here\.?$/;

test("truncated_notebook_says_so", async () => {
  await mount(notebook([code([], 1)], { truncated: true }));
  expect(screen.getByText(CUT)).toBeInTheDocument();
  cleanup();
  await mount(notebook([code([], 1)], { truncated: false }));
  expect(screen.queryByText(CUT)).toBeNull();
});

test("reload_keeps_the_first_cell", async () => {
  const cells = Array.from({ length: 30 }, (_, i) => ({
    kind: "raw" as const,
    source: `fake raw cell ${i}`,
  }));
  const { rerender } = await mount(notebook(cells));
  expect(topIndex(list.renders.at(-1)) ?? 0).toBe(0);
  // The fake list listens for range changes from an effect; let it run first.
  await act(async () => {});
  act(() => setRange(12, 20));
  await waitFor(() => expect(textHost(document.body, "fake raw cell 12")).not.toBeNull());
  vi.mocked(notebookRead).mockResolvedValue(notebook(cells.map((c) => ({ ...c }))));
  const before = list.renders.length;
  rerender(<NotebookView {...props(1)} />);
  await waitFor(() => expect(notebookRead).toHaveBeenCalledTimes(2));
  await waitFor(() => {
    expect(list.renders.length).toBeGreaterThan(before);
    expect(topIndex(list.renders.at(-1))).toBe(12);
  });
});

test("notebook_view_is_lazy", async () => {
  const lazyType = (VIEWS.notebook as unknown as { $$typeof: symbol }).$$typeof;
  expect(lazyType).toBe(Symbol.for("react.lazy"));
  const source: string = readFileSync(
    new URL(import.meta.url.replace(/tests\/notebook-viewer\/[^/]+$/, "src/viewer/kinds.ts")),
    "utf8",
  );
  expect(source).toMatch(/import\(\s*["']\.\/notebook\/NotebookView(?:\.tsx)?["']\s*\)/);
  expect(source).not.toMatch(
    /(?:^|\n)\s*(?:import(?!\s+type\b)|export)\b[^;]*?from\s*["'][^"']*notebook\/NotebookView(?:\.tsx?)?["']/,
  );
  vi.mocked(notebookRead).mockResolvedValue(notebook([code([], 7)]));
  const Lazy = VIEWS.notebook;
  render(
    <Suspense fallback={<p>fake loading</p>}>
      <Lazy {...props(0)} />
    </Suspense>,
  );
  expect(await screen.findByText("In [7]")).toBeInTheDocument();
  expect(notebookRead).toHaveBeenCalledWith(FILE.id);
});
