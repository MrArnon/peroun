import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as dirty from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import {
  alertWith,
  button,
  cm,
  confirmIn,
  DISK,
  dialogWith,
  edit,
  editorText,
  forgetEditors,
  handle,
  mount,
  PATH,
  resetMocks,
  SAVED,
  save,
} from "../editor/support";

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

test("a_conflicted_file_says_why_it_cannot_save", async () => {
  open("a\n");
  await mount({}, { until: "a\n" });
  edit("b\n");
  vi.mocked(editorApi.editorSave).mockResolvedValue({ kind: "conflict", disk: DISK });
  expect(await save()).toBe(false);
  expect(handle().blocked()).toBe("sample.ts changed on disk; open it to choose");
});

test("a_gone_file_says_why_it_cannot_save", async () => {
  open("a\n");
  const mounted = await mount({}, { until: "a\n" });
  edit("b\n");
  act(() => mounted.rerender({ gone: true }));
  expect(handle().blocked()).toBe("sample.ts is gone from disk; open it to copy the text");
});

test("a_read_only_file_says_why_it_cannot_save", async () => {
  open("a\n", { writable: false, readOnly: "Fake read-only reason" });
  await mount({}, { until: "a\n" });
  expect(handle().blocked()).toBe("sample.ts is read-only");
});

test("save_each_tries_every_path", async () => {
  const fail = { save: vi.fn(async () => false), discard: vi.fn(), blocked: () => null };
  const ok = { save: vi.fn(async () => true), discard: vi.fn(), blocked: () => null };
  const stopFail = dirty.registerEditor("/fake/first", fail);
  const stopOk = dirty.registerEditor("/fake/second", ok);
  await expect(dirty.saveEach(["/fake/first", "/fake/second", "/fake/none"])).resolves.toEqual([
    "/fake/first",
    "/fake/none",
  ]);
  expect(ok.save).toHaveBeenCalledTimes(1);
  stopFail();
  stopOk();
});

test("editor_marks_reach_the_core_without_the_guards", async () => {
  const { editorDirty } = await import("../../src/api");
  vi.mocked(editorDirty).mockClear();
  open("a\n");
  await mount({}, { until: "a\n" });
  edit("b\n");
  await waitFor(() => expect(editorDirty).toHaveBeenLastCalledWith(1));
  expect(dirty.isDirty(PATH)).toBe(true);
});

test("a_quit_nothing_answers_is_named_in_the_dirty_editor", async () => {
  open("a\n");
  await mount({}, { until: "a\n" });
  edit("b\n");
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(true));
  const refused = vi.mocked(dirty.onQuitRefused).mock.calls.at(-1)?.[0];
  if (!refused) throw new Error("the editor did not listen for refused quits");
  act(() => refused("Quit stopped to keep unsaved text in fake.ts"));
  expect(await alertWith("Quit stopped")).toBeInTheDocument();
});

test("a_quiet_save_of_a_shown_mixed_file_does_not_ask", async () => {
  open("a\nb\n", { lineEnds: "mixed" });
  await mount({}, { until: "a\nb\n" });
  edit("c");
  let saved = true;
  await act(async () => {
    saved = await handle().save(true);
  });
  expect(saved).toBe(false);
  expect(screen.queryByText("This file mixes line ends. Save with LF or CRLF?")).toBeNull();
  expect(editorApi.editorSave).not.toHaveBeenCalled();
  expect(handle().blocked()).toBe("sample.ts mixes line ends; choose LF or CRLF under its text");
});

test("a_utf16_column_inside_a_pair_lands_before_it", async () => {
  const text = "\u{1F600}\u{1F600}abc\n";
  open(text);
  await mount({ line: 1, column: 4 }, { until: text });
  await waitFor(() => expect(cm().state.selection.main.head).toBe(2));
});

test("a_search_hit_column_lands_on_the_match", async () => {
  const text = "\u{1F600}x = 1\n";
  open(text);
  await mount({ line: 1, column: text.indexOf("x") + 1 }, { until: text });
  await waitFor(() => expect(cm().state.selection.main.head).toBe(text.indexOf("x")));
});

function deferred<T>() {
  let resolve: (value: T) => void = () => {};
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

test("a_save_that_ends_after_a_remount_reaches_the_new_editor", async () => {
  open("kept\n");
  const first = await mount({}, { until: "kept\n" });
  edit("more\n");
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(true));
  const answer = deferred<Awaited<ReturnType<typeof editorApi.editorSave>>>();
  vi.mocked(editorApi.editorSave).mockReturnValueOnce(answer.promise);
  const saving = handle().save();
  await waitFor(() => expect(editorApi.editorSave).toHaveBeenCalled());
  first.unmount();
  await mount({}, { until: "kept\nmore\n" });
  expect(dirty.isDirty(PATH)).toBe(true);
  await act(async () => {
    answer.resolve({ kind: "saved", base: SAVED });
    expect(await saving).toBe(true);
  });
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(false));
  edit("again\n");
  await save();
  expect(vi.mocked(editorApi.editorSave).mock.calls.at(-1)?.[2]).toBe(SAVED.hash);
});

test("a_save_that_ends_after_two_remounts_reaches_the_last_editor", async () => {
  open("kept\n");
  const first = await mount({}, { until: "kept\n" });
  edit("more\n");
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(true));
  const answer = deferred<Awaited<ReturnType<typeof editorApi.editorSave>>>();
  vi.mocked(editorApi.editorSave).mockReturnValueOnce(answer.promise);
  const saving = handle().save();
  await waitFor(() => expect(editorApi.editorSave).toHaveBeenCalled());
  first.unmount();
  const second = await mount({}, { until: "kept\nmore\n" });
  second.unmount();
  await mount({}, { until: "kept\nmore\n" });
  await act(async () => {
    answer.resolve({ kind: "saved", base: SAVED });
    expect(await saving).toBe(true);
  });
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(false));
});

test("reloading_into_a_too_long_file_clears_the_mark", async () => {
  open("mine\n");
  await mount({}, { until: "mine\n" });
  edit("more\n");
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(true));
  vi.mocked(editorApi.editorSave).mockResolvedValueOnce({ kind: "conflict", disk: DISK });
  expect(await save()).toBe(false);
  const bar = await alertWith("The file changed on disk");
  open(`${"x".repeat(1_000_001)}\n`, { base: DISK });
  fireEvent.click(button("Reload", bar));
  confirmIn(await dialogWith("Drop your unsaved changes?"));
  expect(await screen.findByText(/Lines too long to edit here/)).toBeInTheDocument();
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(false));
});
