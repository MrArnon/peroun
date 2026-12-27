import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as configApi from "../../src/config/configApi";
import * as dirty from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import {
  alertWith,
  BASE,
  cm,
  docText,
  edit,
  editorText,
  forgetEditors,
  handle,
  resetMocks,
} from "../editor/support";
import {
  buttonIn,
  CONFIG_PATH,
  configFile,
  isDisabled,
  LINKS_OUT_LINE,
  MANAGED_LINE,
  mountTab,
  PLAIN_PATH,
  plainFile,
  preview,
  reviewDialog,
} from "./support";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/config/configApi");
vi.mock("../../src/editor/dirty", { spy: true });
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn(),
}));

vi.setConfig({ testTimeout: 20_000 });

beforeEach(() => {
  resetMocks();
  for (const value of Object.values(configApi as unknown as Record<string, unknown>)) {
    if (vi.isMockFunction(value)) value.mockReset();
  }
  vi.mocked(configApi.configCheck).mockResolvedValue(preview());
});

afterEach(() => {
  cleanup();
  forgetEditors();
  dirty.drop(CONFIG_PATH);
  dirty.drop(PLAIN_PATH);
});

const open = (text: string, over: Parameters<typeof editorText>[1] = {}) =>
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText(text, over));

// What ⌘S and Save All call: the registered editor's save, left pending while the review is open.
function startSave(path: string) {
  let pending: Promise<boolean> = Promise.resolve(false);
  act(() => {
    pending = handle(path).save();
  });
  return async () => {
    let saved = false;
    await act(async () => {
      saved = await pending;
    });
    return saved;
  };
}

const EDITED = "---\nname: reviewer\n---\nfake body";

async function editedConfigTab() {
  open("---\nname: reviewer\n---\n");
  await mountTab(configFile(), true, "---\nname: reviewer\n---\n");
  edit("fake body");
  await waitFor(() => expect(dirty.isDirty(CONFIG_PATH)).toBe(true));
}

test("config_save_reviews_first", async () => {
  await editedConfigTab();
  const finish = startSave(CONFIG_PATH);

  await waitFor(() =>
    expect(configApi.configCheck).toHaveBeenCalledWith(configFile().id, EDITED, "lf"),
  );
  const dialog = await reviewDialog();
  expect(within(dialog).getAllByText(/reviewer\.md/).length).toBeGreaterThan(0);
  expect(editorApi.editorSave).not.toHaveBeenCalled();

  fireEvent.click(buttonIn(dialog, "Save"));
  expect(await finish()).toBe(true);
  expect(editorApi.editorSave).toHaveBeenCalledTimes(1);
  expect(editorApi.editorSave).toHaveBeenCalledWith(configFile().id, EDITED, BASE.hash, "lf");
  expect(configApi.configCheck).toHaveBeenCalledTimes(1);
  expect(vi.mocked(configApi.configCheck).mock.invocationCallOrder[0]).toBeLessThan(
    vi.mocked(editorApi.editorSave).mock.invocationCallOrder[0],
  );
  await waitFor(() => expect(dirty.isDirty(CONFIG_PATH)).toBe(false));
});

test("problems_stop_the_save", async () => {
  vi.mocked(configApi.configCheck).mockResolvedValue(
    preview({
      problems: [{ path: "description", message: "Fake problem: description is missing" }],
    }),
  );
  await editedConfigTab();
  const finish = startSave(CONFIG_PATH);

  const dialog = await reviewDialog();
  expect(
    await within(dialog).findByText(/Fake problem: description is missing/),
  ).toBeInTheDocument();
  const save = buttonIn(dialog, "Save");
  expect(isDisabled(save)).toBe(true);
  fireEvent.click(save);

  fireEvent.click(buttonIn(dialog, "Cancel"));
  expect(await finish()).toBe(false);
  expect(editorApi.editorSave).not.toHaveBeenCalled();
  expect(dirty.isDirty(CONFIG_PATH)).toBe(true);
});

test("cancel_in_the_review_keeps_the_text", async () => {
  await editedConfigTab();
  act(() => {
    cm().dispatch({ selection: { anchor: 5 } });
  });
  const finish = startSave(CONFIG_PATH);

  const dialog = await reviewDialog();
  fireEvent.click(buttonIn(dialog, "Cancel"));
  expect(await finish()).toBe(false);
  await waitFor(() => expect(screen.queryByRole("dialog")).not.toBeInTheDocument());

  expect(editorApi.editorSave).not.toHaveBeenCalled();
  expect(docText()).toBe(EDITED);
  expect(cm().state.selection.main.head).toBe(5);
  expect(dirty.isDirty(CONFIG_PATH)).toBe(true);
});

test("ordinary_files_save_as_before", async () => {
  open("alpha\n");
  await mountTab(plainFile(), false, "alpha\n");
  edit("beta\n");
  const finish = startSave(PLAIN_PATH);
  expect(await finish()).toBe(true);

  expect(editorApi.editorSave).toHaveBeenCalledTimes(1);
  expect(editorApi.editorSave).toHaveBeenCalledWith(
    plainFile().id,
    "alpha\nbeta\n",
    BASE.hash,
    "lf",
  );
  expect(configApi.configCheck).not.toHaveBeenCalled();
  expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
});

test("read_only_reasons_show", async () => {
  for (const line of [MANAGED_LINE, LINKS_OUT_LINE]) {
    open("{}\n", { writable: false, readOnly: line });
    await mountTab(configFile(), true, "{}\n");
    expect(await alertWith(line)).toBeInTheDocument();
    expect(screen.queryByRole("dialog")).not.toBeInTheDocument();
    cleanup();
    forgetEditors();
    dirty.drop(CONFIG_PATH);
  }
  expect(configApi.configCheck).not.toHaveBeenCalled();
});
