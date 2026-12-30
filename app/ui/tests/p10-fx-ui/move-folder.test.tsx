import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as editorApi from "../../src/editor/editorApi";
import {
  clearDirty,
  dir,
  file,
  findItem,
  OTHER,
  openFolder,
  ROOT,
  resetMocks,
} from "../explorer/helpers";
import { contextChoose, disk, MOVE_TO, mountTree, onPlatform } from "../p10-file-actions/support";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => {
  onPlatform("linux");
  resetMocks();
  disk({ "": [dir("docs"), dir("src")], src: [file("index.ts")], docs: [] });
});

afterEach(() => {
  cleanup();
  clearDirty();
});

const MOVE = /^Move index\.ts to/;

async function openMove() {
  const view = mountTree();
  await openFolder("src");
  await findItem("index.ts");
  await contextChoose("index.ts", MOVE_TO);
  return { view, dialog: await screen.findByRole("dialog", { name: MOVE }) };
}

test("move_to_closes_when_the_folder_changes", async () => {
  const { view } = await openMove();
  await act(async () => view.rerender({ folder: OTHER }));
  expect(screen.queryByRole("dialog", { name: MOVE })).toBeNull();
  await act(async () => {});
  expect(editorApi.filesRename).not.toHaveBeenCalled();
});

test("move_to_stays_closed_after_coming_back", async () => {
  const { view } = await openMove();
  await act(async () => view.rerender({ folder: OTHER }));
  await act(async () => view.rerender({ folder: ROOT }));
  expect(screen.queryByRole("dialog", { name: MOVE })).toBeNull();
});

test("move_to_closes_on_a_press_outside", async () => {
  await openMove();
  fireEvent.pointerDown(document.body);
  expect(screen.queryByRole("dialog", { name: MOVE })).toBeNull();
  await act(async () => {});
  expect(editorApi.filesRename).not.toHaveBeenCalled();
});
