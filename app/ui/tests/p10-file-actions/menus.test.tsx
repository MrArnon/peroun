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
  settle,
} from "../explorer/helpers";
import {
  answerFileOps,
  contextChoose,
  DELETE,
  disk,
  enter,
  fieldNamed,
  MOVE_TO,
  mountTree,
  NEW_FILE,
  NEW_FOLDER,
  onPlatform,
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

async function menuOf(label: string) {
  fireEvent.contextMenu(item(label));
  return await screen.findByRole("menu");
}

async function closeMenu(menu: HTMLElement) {
  fireEvent.keyDown(menu, { key: "Escape", code: "Escape" });
  await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());
}

test("menus_offer_new_rename_move_delete", async () => {
  disk();
  mountTree();
  await findItem("src");

  const folderMenu = await menuOf("src");
  for (const choice of [NEW_FILE, NEW_FOLDER, RENAME, MOVE_TO, DELETE]) {
    expect(await within(folderMenu).findByRole("menuitem", { name: choice })).toBeInTheDocument();
  }
  await closeMenu(folderMenu);

  await openFolder("src");
  await findItem("beta.ts");
  const fileMenu = await menuOf("beta.ts");
  for (const choice of [RENAME, MOVE_TO, DELETE]) {
    expect(await within(fileMenu).findByRole("menuitem", { name: choice })).toBeInTheDocument();
  }
  expect(within(fileMenu).queryByRole("menuitem", { name: NEW_FILE })).toBeNull();
  expect(within(fileMenu).queryByRole("menuitem", { name: NEW_FOLDER })).toBeNull();
  await closeMenu(fileMenu);

  await contextChoose("src", NEW_FOLDER);
  const inner = await fieldNamed("New folder name");
  typeInto(inner, "inner");
  enter(inner);
  await waitFor(() =>
    expect(editorApi.filesCreate).toHaveBeenCalledWith(ROOT, "src", "inner", "folder"),
  );
  await settle();

  fireEvent.click(screen.getByRole("button", { name: /^New file/ }));
  const atRoot = await fieldNamed("New file name");
  typeInto(atRoot, "notes.md");
  enter(atRoot);
  await waitFor(() =>
    expect(editorApi.filesCreate).toHaveBeenCalledWith(ROOT, "", "notes.md", "file"),
  );
  await settle();

  fireEvent.click(screen.getByRole("button", { name: /^New folder/ }));
  const folderAtRoot = await fieldNamed("New folder name");
  typeInto(folderAtRoot, "docs");
  enter(folderAtRoot);
  await waitFor(() =>
    expect(editorApi.filesCreate).toHaveBeenCalledWith(ROOT, "", "docs", "folder"),
  );
  expect(editorApi.filesCreate).toHaveBeenCalledTimes(3);
  expect(editorApi.filesRename).not.toHaveBeenCalled();
  expect(editorApi.filesDelete).not.toHaveBeenCalled();
});
