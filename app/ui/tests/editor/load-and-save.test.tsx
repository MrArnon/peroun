import { EditorView } from "@codemirror/view";
import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as dirty from "../../src/editor/dirty";
import { MAX_EDIT_LINE_CHARS } from "../../src/editor/EditorView";
import * as editorApi from "../../src/editor/editorApi";
import { endsToWrite } from "../../src/editor/lineEnds";
import * as viewerApi from "../../src/viewer/viewerApi";
import { key } from "../helpers/editor";
import {
  alertWith,
  BASE,
  button,
  cm,
  dialogWith,
  docText,
  edit,
  editorText,
  forgetEditors,
  handle,
  mount,
  PATH,
  repoFile,
  resetMocks,
  SAVED,
  save,
  statusStrip,
  stripText,
} from "./support";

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
});

const open = (text: string, over: Parameters<typeof editorText>[1] = {}) =>
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText(text, over));
const dirtyCalls = (value: boolean) =>
  vi.mocked(dirty.setDirty).mock.calls.filter(([p, d]) => p === PATH && d === value).length;

function undoUntil(text: string) {
  for (let i = 0; i < 10 && docText() !== text; i++) {
    act(() => {
      key(cm(), "z", { mod: true });
    });
  }
}

test("opens_the_text_with_its_base", async () => {
  open("a\nb\n");
  await mount({}, { until: "a\nb\n" });
  expect(editorApi.editorOpen).toHaveBeenCalledWith("fake-edit-1");
  const strip = await stripText();
  expect(strip).toContain("Ln 1, Col 1");
  expect(strip).toContain("LF");
  expect(strip).toContain("UTF-8");
  expect(strip).toContain("TypeScript");
});

test("edits_mark_the_file_unsaved", async () => {
  open("a\nb\n");
  await mount({}, { until: "a\nb\n" });
  edit("c");
  edit("d");
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(true));
  expect(dirtyCalls(true)).toBe(1);

  undoUntil("a\nb\n");
  expect(docText()).toBe("a\nb\n");
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(false));
  expect(vi.mocked(dirty.setDirty).mock.calls.at(-1)).toEqual([PATH, false]);
});

test("save_sends_text_base_and_line_ends", async () => {
  open("a\nb\n");
  await mount({}, { until: "a\nb\n" });
  edit("c");
  let handled = true;
  act(() => {
    handled = key(cm(), "s", { mod: true });
  });
  expect(handled).toBe(false);
  expect(editorApi.editorSave).not.toHaveBeenCalled();

  expect(await save()).toBe(true);
  expect(editorApi.editorSave).toHaveBeenCalledTimes(1);
  expect(editorApi.editorSave).toHaveBeenCalledWith("fake-edit-1", "a\nb\nc", BASE.hash, "lf");
  expect(docText()).toBe("a\nb\nc");
  cleanup();
  forgetEditors();

  vi.mocked(editorApi.editorSave).mockClear();
  open("x\ny\n", { lineEnds: "crlf" });
  await mount({}, { until: "x\ny\n" });
  edit("z");
  expect(await save()).toBe(true);
  expect(editorApi.editorSave).toHaveBeenCalledWith("fake-edit-1", "x\ny\nz", BASE.hash, "crlf");
  expect(docText()).toBe("x\ny\nz");
});

test("saved_answer_updates_the_base", async () => {
  const file = repoFile();
  open("alpha\n");
  await mount({ file }, { until: "alpha\n" });
  await waitFor(() => expect(viewerApi.gitFileDiffFull).toHaveBeenCalled());
  const asked = vi.mocked(viewerApi.gitFileDiffFull).mock.calls.length;
  expect(viewerApi.gitFileDiffFull).toHaveBeenCalledWith("/fake/repo", "src/alpha.txt");

  edit("beta\n");
  expect(await save(file.path)).toBe(true);
  expect(dirty.isDirty(file.path)).toBe(false);
  expect(await stripText()).toContain("Saved");
  await waitFor(() =>
    expect(vi.mocked(viewerApi.gitFileDiffFull).mock.calls.length).toBeGreaterThan(asked),
  );

  edit("gamma\n");
  expect(await save(file.path)).toBe(true);
  expect(vi.mocked(editorApi.editorSave).mock.calls.at(-1)).toEqual([
    file.id,
    "alpha\nbeta\ngamma\n",
    SAVED.hash,
    "lf",
  ]);
});

test("mixed_line_ends_ask_once", async () => {
  expect(endsToWrite("mixed", null)).toBeNull();
  expect(endsToWrite("mixed", "crlf")).toBe("crlf");
  expect(endsToWrite("mixed", "lf")).toBe("lf");
  expect(endsToWrite("lf", null)).toBe("lf");
  expect(endsToWrite("crlf", null)).toBe("crlf");
  expect(endsToWrite("none", null)).toBe("lf");
  expect(endsToWrite("crlf", "lf")).toBe("lf");

  open("a\nb\n", { lineEnds: "mixed" });
  await mount({}, { until: "a\nb\n" });
  edit("c");
  let saving: Promise<boolean> = Promise.resolve(false);
  act(() => {
    saving = handle().save();
  });
  const box = await dialogWith("This file mixes line ends. Save with LF or CRLF?");
  expect(box).toHaveAttribute("role", "alertdialog");
  expect(button("LF", box)).toBeInTheDocument();
  expect(button("Cancel", box)).toBeInTheDocument();
  expect(editorApi.editorSave).not.toHaveBeenCalled();
  fireEvent.click(button("CRLF", box));
  let saved = false;
  await act(async () => {
    saved = await saving;
  });
  expect(saved).toBe(true);
  expect(editorApi.editorSave).toHaveBeenCalledWith("fake-edit-1", "a\nb\nc", BASE.hash, "crlf");

  edit("d");
  expect(await save()).toBe(true);
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(vi.mocked(editorApi.editorSave).mock.calls.at(-1)?.[3]).toBe("crlf");
});

test("line_end_switch", async () => {
  open("a\nb\n", { lineEnds: "crlf" });
  await mount({}, { until: "a\nb\n" });
  await stripText();
  fireEvent.click(within(statusStrip()).getByRole("button", { name: /CRLF/ }));
  const menu = await screen.findByRole("menu");
  expect(within(menu).getByText("CRLF")).toBeInTheDocument();
  fireEvent.click(within(menu).getByText("LF"));
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(true));
  expect(dirtyCalls(true)).toBe(1);

  expect(await save()).toBe(true);
  expect(editorApi.editorSave).toHaveBeenCalledWith("fake-edit-1", "a\nb\n", BASE.hash, "lf");
});

test("hidden_mixed_file_does_not_ask", async () => {
  open("a\nb\n", { lineEnds: "mixed" });
  await mount({ visible: false }, { until: "a\nb\n" });
  edit("c");
  expect(await save()).toBe(false);
  expect(screen.queryByRole("alertdialog")).toBeNull();
  expect(screen.queryByText("This file mixes line ends. Save with LF or CRLF?")).toBeNull();
  expect(editorApi.editorSave).not.toHaveBeenCalled();
  expect(handle().blocked()).toBe("sample.ts mixes line ends; open it to choose");
});

test("read_only_states_say_why", async () => {
  const reason = "Fake read-only reason for this test";
  open("a\nb\n", { writable: false, readOnly: reason });
  await mount({}, { until: "a\nb\n" });
  expect((await alertWith(reason)).textContent).toContain(reason);
  const view = cm();
  expect(view.state.readOnly).toBe(true);
  expect(view.state.facet(EditorView.editable)).toBe(false);

  act(() => {
    view.focus();
    key(view, "Enter");
    key(view, "Tab");
    key(view, "/", { mod: true });
    key(view, "s", { mod: true });
  });
  expect(docText()).toBe("a\nb\n");
  expect(editorApi.editorSave).not.toHaveBeenCalled();
  for (const [name, fn] of Object.entries(editorApi)) {
    if (name !== "editorOpen" && vi.isMockFunction(fn)) expect(fn, name).not.toHaveBeenCalled();
  }
  expect(dirty.isDirty(PATH)).toBe(false);
});

test("very_long_lines_are_not_edited", async () => {
  expect(MAX_EDIT_LINE_CHARS).toBe(1_000_000);
  const long = "x".repeat(MAX_EDIT_LINE_CHARS + 1);
  open(`short\n${long}\n`);
  const { props: given } = await mount({}, { library: false });
  expect(await screen.findByText(/Lines too long to edit here/)).toBeInTheDocument();
  expect(document.querySelector(".cm-editor")).toBeNull();
  fireEvent.click(screen.getByRole("button", { name: /^View/ }));
  expect(given.onMode).toHaveBeenCalledWith("file");
});

test("done_returns_to_the_viewer", async () => {
  open("a\nb\n");
  const first = await mount({}, { until: "a\nb\n" });
  fireEvent.click(button(/^Done/));
  expect(first.props.onMode).toHaveBeenCalledWith("file");
  cleanup();
  forgetEditors();

  open("a\nb\n");
  const second = await mount({}, { until: "a\nb\n" });
  edit("c");
  fireEvent.click(button(/^Done/));
  let box = await dialogWith("Save changes to sample.ts?");
  expect(button("Save", box)).toBeInTheDocument();
  expect(button("Don't Save", box)).toBeInTheDocument();
  expect(second.props.onMode).not.toHaveBeenCalled();
  fireEvent.click(button("Cancel", box));
  await waitFor(() => expect(screen.queryByText("Save changes to sample.ts?")).toBeNull());
  expect(second.props.onMode).not.toHaveBeenCalled();
  expect(docText()).toBe("a\nb\nc");

  fireEvent.click(button(/^Done/));
  box = await dialogWith("Save changes to sample.ts?");
  fireEvent.click(button("Don't Save", box));
  await waitFor(() => expect(second.props.onMode).toHaveBeenCalledWith("file"));
  expect(editorApi.editorSave).not.toHaveBeenCalled();
});

test("agent_busy_line", async () => {
  open("a\nb\n");
  const mounted = await mount({}, { until: "a\nb\n" });
  expect(screen.queryByText(/The agent is working in this folder/)).toBeNull();
  mounted.rerender({ agentBusy: true });
  expect(await screen.findByText(/The agent is working in this folder/)).toBeInTheDocument();
});

test("link_line_and_column", async () => {
  const text = `${Array.from({ length: 20 }, (_, i) => `row number ${i + 1}`).join("\n")}\n`;
  open(text);
  await mount({ line: 12, column: 5 }, { until: text });
  const view = cm();
  const target = view.state.doc.line(12);
  await waitFor(() => expect(view.state.selection.main.head).toBe(target.from + 4));
  expect(await stripText()).toContain("Ln 12, Col 5");
  await waitFor(() =>
    expect(
      [...document.querySelectorAll(".line-target")].some(
        (el) => el.textContent === "row number 12",
      ),
    ).toBe(true),
  );
});
