import type { Tooltip } from "@codemirror/view";
import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeAll, beforeEach, expect, test, vi } from "vitest";
import type { Target } from "../../src/api";
import { goToDefinition } from "../../src/editor/lsp/definition";
import { hoverAt } from "../../src/editor/lsp/hover";
import { stubLayout } from "../helpers/editor";
import {
  DOC_ID,
  FOLDER,
  lspDoc,
  mocked,
  mountEditor,
  offset,
  resetApi,
  untilCalled,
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

const target = (path: string, line: number, character: number): Target => ({
  path,
  range: { start: { line, character }, end: { line, character: character + 4 } },
  known: true,
});

async function ready() {
  mocked("lspOpen").mockResolvedValue(lspDoc("ready"));
  const mounted = await mountEditor();
  await waitFor(() => expect(mocked("lspOpen")).toHaveBeenCalled());
  return mounted;
}

test("hover_renders_markdown_as_text", async () => {
  mocked("lspHover").mockResolvedValue({ markdown: "**bold** <img src=x>", range: null });
  const { view } = await ready();
  let tip: Tooltip | null = null;
  await waitFor(async () => {
    tip = await hoverAt(view, 2);
    expect(tip).not.toBeNull();
  });
  expect(mocked("lspHover")).toHaveBeenCalledWith(DOC_ID, { line: 0, character: 2 });
  const shown = (tip as unknown as Tooltip).create(view);
  document.body.append(shown.dom);
  act(() => shown.mount?.(view));
  await waitFor(() => expect(shown.dom.querySelector("strong")).toHaveTextContent("bold"));
  expect(shown.dom.textContent).toContain("<img src=x>");
  expect(shown.dom.querySelector("img")).toBeNull();
  expect(document.querySelector("img")).toBeNull();
  shown.dom.remove();

  mocked("lspHover").mockResolvedValue(null);
  await expect(hoverAt(view, 2)).resolves.toBeNull();
});

test("definition_moves_in_the_file", async () => {
  const { view, file, props } = await ready();
  mocked("lspDefinition").mockResolvedValue([target(file.path, 1, 2)]);
  await untilCalled(() => goToDefinition(view, 2), mocked("lspDefinition"));
  expect(mocked("lspDefinition")).toHaveBeenCalledWith(DOC_ID, { line: 0, character: 2 });
  await waitFor(() => expect(view.state.selection.main.head).toBe(offset(view, 1, 2)));
  expect(props.openFile).not.toHaveBeenCalled();
});

test("definition_opens_other_files_at_the_line", async () => {
  const { view, props } = await ready();
  mocked("lspDefinition").mockResolvedValue([target(`${FOLDER}/other.py`, 7, 2)]);
  await untilCalled(() => goToDefinition(view, 13), mocked("lspDefinition"));
  await waitFor(() =>
    expect(props.openFile).toHaveBeenCalledWith(`${FOLDER}/other.py`, {
      line: 8,
      column: 3,
      edit: true,
    }),
  );
  expect(view.state.selection.main.head).toBe(0);
});

test("several_targets_show_a_list", async () => {
  const { view, props } = await ready();
  mocked("lspDefinition").mockResolvedValue([
    target(`${FOLDER}/one.py`, 1, 0),
    target(`${FOLDER}/pkg/two.py`, 4, 0),
  ]);
  await untilCalled(() => goToDefinition(view, 2), mocked("lspDefinition"));
  const list = await screen.findByRole("listbox");
  const options = within(list).getAllByRole("option");
  expect(options).toHaveLength(2);
  expect(options[0]).toHaveTextContent(/one\.py/);
  expect(options[0]).toHaveTextContent(/2/);
  expect(options[1]).toHaveTextContent(/two\.py/);
  expect(options[1]).toHaveTextContent(/5/);
  const titled = options[1].closest("[title]") ?? options[1].querySelector("[title]");
  expect(titled?.getAttribute("title")).toBe("pkg/two.py");
  expect(props.openFile).not.toHaveBeenCalled();
  await act(async () => fireEvent.click(options[1]));
  expect(props.openFile).toHaveBeenCalledWith(`${FOLDER}/pkg/two.py`, {
    line: 5,
    column: 1,
    edit: true,
  });
});

test("no_definition_says_so", async () => {
  const { view, props } = await ready();
  mocked("lspDefinition").mockResolvedValue([]);
  await untilCalled(() => goToDefinition(view, 2), mocked("lspDefinition"));
  expect(await screen.findByText("No definition found")).toBeInTheDocument();
  expect(props.openFile).not.toHaveBeenCalled();
  expect(view.state.selection.main.head).toBe(0);
});
