import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../../src/api";
import * as dirty from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import { guessIndent } from "../../src/editor/indent";
import * as viewerApi from "../../src/viewer/viewerApi";
import {
  cm,
  ctx,
  DISK,
  del,
  diff,
  docText,
  edit,
  editorText,
  forgetEditors,
  handle,
  hunk,
  mount,
  PATH,
  repoFile,
  resetMocks,
  SAVED,
  stampOf,
  statusStrip,
  stripText,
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
const all = (selector: string) => [...document.querySelectorAll<HTMLElement>(selector)];
const styleText = () =>
  [...document.querySelectorAll("style")].map((s) => s.textContent ?? "").join("\n") +
  [...(document.adoptedStyleSheets ?? [])]
    .flatMap((sheet) => [...sheet.cssRules].map((r) => r.cssText))
    .join("\n");

function deferred<T>() {
  let resolve: (value: T) => void = () => {};
  const promise = new Promise<T>((r) => {
    resolve = r;
  });
  return { promise, resolve };
}

test("buttons_and_marks_take_their_colours_from_tokens", async () => {
  open("a\u202Eb\n");
  await mount({}, { until: "a\u202Eb\n" });
  const css = styleText().replace(/\s+/g, "");
  expect(css).toMatch(/\.cm-button\{[^}]*background-color:var\(--surface-1-bg\)/);
  expect(css).toMatch(/\.cm-button\{[^}]*background-image:none/);
  expect(css).toMatch(/\.cm-button\{[^}]*color:var\(--surface-1-fg\)/);
  const mark = await waitFor(() => {
    const found = all(".cm-content .text-control")[0];
    expect(found).toBeDefined();
    return found;
  });
  expect(mark).toHaveTextContent("<U+202E>");
  expect(mark).not.toHaveClass("cm-specialChar");
});

test("hidden_removed_rows_stay_hidden_after_a_reload", async () => {
  const text = "a\nb\n";
  vi.mocked(viewerApi.gitFileDiffFull).mockResolvedValue(
    diff([hunk([ctx("a", 1, 1), del("gone", 2), ctx("b", 3, 2)], "@@ -1,3 +1,2 @@")]),
  );
  open(text);
  const mounted = await mount({ file: repoFile() }, { until: text });
  await waitFor(() => expect(all(".cm-removed-row").length).toBeGreaterThan(0));
  const toggle = screen.getByRole("button", { name: /^Hide removed lines/ });
  fireEvent.click(toggle);
  await waitFor(() => expect(all(".cm-removed-row")).toHaveLength(0));

  vi.mocked(viewerApi.viewerStat).mockResolvedValue(stampOf(DISK));
  open("a\nb\nc\n", { base: DISK });
  mounted.rerender({ reloadKey: 1 });
  await waitFor(() => expect(docText()).toBe("a\nb\nc\n"));
  await waitFor(() => expect(viewerApi.gitFileDiffFull).toHaveBeenCalledTimes(2));
  await act(async () => {});
  expect(toggle).toHaveAttribute("aria-pressed", "true");
  expect(all(".cm-removed-row")).toHaveLength(0);
});

test("line_end_menu_focuses_the_chosen_item_and_closes_outside", async () => {
  open("a\nb\n", { lineEnds: "crlf" });
  await mount({}, { until: "a\nb\n" });
  await stripText();
  fireEvent.click(within(statusStrip()).getByRole("button", { name: /CRLF/ }));
  const menu = await screen.findByRole("menu");
  await waitFor(() =>
    expect(document.activeElement).toBe(within(menu).getByRole("menuitemradio", { name: "CRLF" })),
  );
  act(() => {
    screen.getByRole("button", { name: "Done" }).focus();
  });
  await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
});

test("position_is_left_out_of_the_live_region", async () => {
  await mount({}, { until: "a\nb\n" });
  const position = within(statusStrip()).getByText(/Ln 1, Col 1/);
  expect(position).toHaveAttribute("aria-live", "off");
});

test("a_save_in_flight_at_unmount_updates_the_parked_state", async () => {
  open("kept\n");
  const mounted = await mount({}, { until: "kept\n" });
  edit("more\n");
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(true));
  const answer = deferred<Awaited<ReturnType<typeof editorApi.editorSave>>>();
  vi.mocked(editorApi.editorSave).mockReturnValueOnce(answer.promise);
  const saving = handle().save();
  await waitFor(() => expect(editorApi.editorSave).toHaveBeenCalled());
  mounted.unmount();
  expect(dirty.isParked(PATH)).toBe(true);
  await act(async () => {
    answer.resolve({ kind: "saved", base: SAVED });
    expect(await saving).toBe(true);
  });
  expect(dirty.isDirty(PATH)).toBe(false);
  expect(dirty.isParked(PATH)).toBe(false);

  vi.mocked(editorApi.editorOpen).mockClear();
  open("kept\nmore\n", { base: SAVED });
  await mount({}, { until: "kept\nmore\n" });
  expect(editorApi.editorOpen).toHaveBeenCalled();
});

test("a_parked_save_lets_the_next_mount_read_the_disk", async () => {
  open("kept\n");
  const mounted = await mount({}, { until: "kept\n" });
  edit("more\n");
  await waitFor(() => expect(dirty.isDirty(PATH)).toBe(true));
  mounted.unmount();
  expect(await handle().save()).toBe(true);
  expect(dirty.isParked(PATH)).toBe(false);
  expect(dirty.isDirty(PATH)).toBe(false);

  vi.mocked(editorApi.editorOpen).mockClear();
  open("kept\nmore\n", { base: SAVED });
  await mount({}, { until: "kept\nmore\n" });
  expect(editorApi.editorOpen).toHaveBeenCalled();
  vi.mocked(editorApi.editorSave).mockClear();
  edit("again\n");
  expect(await handle().save()).toBe(true);
  expect(editorApi.editorSave).toHaveBeenCalledWith(
    "fake-edit-1",
    "kept\nmore\nagain\n",
    SAVED.hash,
    "lf",
  );
  expect(api.viewerOpen).toHaveBeenCalledTimes(1);
});

test("one_level_of_indentation_is_guessed", () => {
  expect(guessIndent("a:\n  b\nc:\n  d\n")).toBe("  ");
  expect(guessIndent("a:\n        b\nc:\n        d\n")).toBe("        ");
});

test("columns_count_characters", async () => {
  const text = "\u{1F600}x\n";
  open(text);
  await mount({}, { until: text });
  act(() => {
    const view = cm();
    view.dispatch({ selection: { anchor: 3 } });
  });
  await waitFor(() => expect(statusStrip()).toHaveTextContent("Ln 1, Col 3"));
});

test("link_column_counts_utf16_units", async () => {
  const text = "\u{1F600}\u{1F600}abc\n";
  open(text);
  await mount({ line: 1, column: 6 }, { until: text });
  await waitFor(() => expect(cm().state.selection.main.head).toBe(5));
});

test("lone_cr_line_ends_are_lines_for_the_length_limit", async () => {
  open("x\r".repeat(600_000), { lineEnds: "mixed" });
  await mount({});
  expect(screen.queryByText(/Lines too long to edit here/)).toBeNull();
});

test("dialogs_keep_tab_inside_and_give_focus_back", async () => {
  await mount({}, { until: "a\nb\n" });
  edit("c");
  const done = screen.getByRole("button", { name: "Done" });
  act(() => done.focus());
  fireEvent.click(done);
  const box = await screen.findByRole("alertdialog");
  const buttons = within(box).getAllByRole("button");
  await waitFor(() => expect(document.activeElement).toBe(within(box).getByText("Cancel")));
  fireEvent.keyDown(document.activeElement as HTMLElement, { key: "Tab" });
  expect(document.activeElement).toBe(buttons[0]);
  fireEvent.keyDown(document.activeElement as HTMLElement, { key: "Tab", shiftKey: true });
  expect(document.activeElement).toBe(buttons[buttons.length - 1]);
  fireEvent.keyDown(document.activeElement as HTMLElement, { key: "Escape" });
  await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
  expect(document.activeElement).toBe(done);
});

test("toolbar_has_one_tab_stop_and_arrow_keys", async () => {
  await mount({}, { until: "a\nb\n" });
  const bar = screen.getByRole("toolbar", { name: "Editor" });
  const buttons = within(bar).getAllByRole("button");
  await waitFor(() => expect(buttons.filter((b) => b.tabIndex === 0)).toHaveLength(1));
  act(() => buttons[0].focus());
  fireEvent.keyDown(buttons[0], { key: "ArrowRight" });
  expect(document.activeElement).toBe(buttons[1]);
  expect(buttons[1].tabIndex).toBe(0);
  expect(buttons[0].tabIndex).toBe(-1);
  fireEvent.keyDown(buttons[1], { key: "End" });
  expect(document.activeElement).toBe(buttons[buttons.length - 1]);
});

test("keys_hint_opens_from_the_keyboard", async () => {
  await mount({}, { until: "a\nb\n" });
  const keys = screen.getByRole("button", { name: "Keys" });
  expect(keys).toHaveAttribute("aria-expanded", "false");
  fireEvent.click(keys);
  expect(keys).toHaveAttribute("aria-expanded", "true");
  expect(screen.getByText(/moves focus out of the text/)).toBeVisible();
});
