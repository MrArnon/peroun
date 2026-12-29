import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as editorApi from "../../src/editor/editorApi";
import {
  clearDirty,
  findItem,
  item,
  openFolder,
  ROOT,
  resetMocks,
  select,
  selected,
  settle,
} from "../explorer/helpers";
import {
  answerFileOps,
  DELETE,
  disk,
  enter,
  fieldNamed,
  keyOn,
  mountTree,
  NEW_FILE,
  NEW_FOLDER,
  onPlatform,
  pressEsc,
  queryField,
  RENAME,
  typeInto,
} from "./support";

vi.hoisted(() => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue("Linux x86_64");
});

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => {
  onPlatform("linux");
  resetMocks();
  answerFileOps();
});

afterEach(() => {
  cleanup();
  clearDirty();
});

const anyField = () => screen.queryAllByRole("textbox");

const hintOf = (menuItem: HTMLElement, label: RegExp) =>
  (menuItem.textContent ?? "").replace(label, "").trim();

test("keys_have_no_single_letter", async () => {
  disk();
  mountTree();
  await openFolder("src");
  await findItem("beta.ts");

  fireEvent.contextMenu(item("src"));
  const menu = await screen.findByRole("menu");
  const hints: [RegExp, string][] = [
    [NEW_FILE, "Alt+N"],
    [NEW_FOLDER, "Alt+Shift+N"],
    [RENAME, "F2"],
    [DELETE, "Delete"],
  ];
  for (const [label, hint] of hints) {
    const el = await within(menu).findByRole("menuitem", { name: label });
    expect(el.textContent).toContain(hint);
  }
  for (const el of within(menu).getAllByRole("menuitem")) {
    const rest = hintOf(el, /^[^…]*…|^Delete/);
    expect(rest).not.toMatch(/^[\p{L}\p{N}]$/u);
  }
  fireEvent.keyDown(menu, { key: "Escape", code: "Escape" });
  await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());

  await select("beta.ts");
  for (const [key, code] of [
    ["n", "KeyN"],
    ["N", "KeyN"],
    ["r", "KeyR"],
    ["d", "KeyD"],
    ["m", "KeyM"],
  ]) {
    keyOn(selected() ?? item("beta.ts"), key, code, { shift: key === "N" });
    await settle();
    expect(anyField()).toHaveLength(0);
    expect(screen.queryByRole("dialog")).toBeNull();
  }
  expect(editorApi.filesDelete).not.toHaveBeenCalled();
  expect(editorApi.filesCreate).not.toHaveBeenCalled();

  await select("beta.ts");
  keyOn(item("beta.ts"), "R", "KeyR", { shift: true });
  await waitFor(() => expect(selected()).toBe(item("README.md")));

  await select("beta.ts");
  keyOn(item("beta.ts"), "n", "KeyN", { alt: true });
  const beside = await fieldNamed("New file name");
  typeInto(beside, "gamma.ts");
  enter(beside);
  await waitFor(() =>
    expect(editorApi.filesCreate).toHaveBeenCalledWith(ROOT, "src", "gamma.ts", "file"),
  );
  await settle();

  await select("beta.ts");
  keyOn(item("beta.ts"), "N", "KeyN", { alt: true, shift: true });
  const folderField = await fieldNamed("New folder name");
  pressEsc(folderField);
  await waitFor(() => expect(queryField("New folder name")).toBeNull());

  await select("beta.ts");
  keyOn(item("beta.ts"), "F2", "F2");
  const rename = await fieldNamed("New name for beta.ts");
  pressEsc(rename);
  await waitFor(() => expect(queryField("New name for beta.ts")).toBeNull());

  await select("alpha.ts");
  keyOn(item("alpha.ts"), "Delete", "Delete");
  await waitFor(() => expect(editorApi.filesDelete).toHaveBeenCalledWith(ROOT, "src/alpha.ts"));

  keyOn(document.body, "n", "KeyN", { alt: true });
  keyOn(document.body, "F2", "F2");
  keyOn(document.body, "Delete", "Delete");
  await settle();
  expect(anyField()).toHaveLength(0);
  expect(editorApi.filesDelete).toHaveBeenCalledTimes(1);
  expect(editorApi.filesRename).not.toHaveBeenCalled();
  expect(editorApi.filesCreate).toHaveBeenCalledTimes(1);
});
