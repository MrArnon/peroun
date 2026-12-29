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
  settle,
} from "../explorer/helpers";
import {
  answerFileOps,
  DELETE,
  disk,
  fieldNamed,
  keyOn,
  mountTree,
  NEW_FILE,
  NEW_FOLDER,
  onPlatform,
  pressEsc,
  queryField,
  RENAME,
} from "./support";

vi.hoisted(() => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue("MacIntel");
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue("Mozilla/5.0 (Macintosh; Fake)");
});

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => {
  onPlatform("mac");
  resetMocks();
  answerFileOps();
});

afterEach(() => {
  cleanup();
  clearDirty();
});

test("keys_have_no_single_letter", async () => {
  disk();
  mountTree();
  await openFolder("src");
  await findItem("beta.ts");

  fireEvent.contextMenu(item("src"));
  const menu = await screen.findByRole("menu");
  const hints: [RegExp, string][] = [
    [NEW_FILE, "⌥⌘N"],
    [NEW_FOLDER, "⇧⌥⌘N"],
    [RENAME, "F2"],
  ];
  for (const [label, hint] of hints) {
    expect((await within(menu).findByRole("menuitem", { name: label })).textContent).toContain(
      hint,
    );
  }
  const deleteText =
    (await within(menu).findByRole("menuitem", { name: DELETE })).textContent ?? "";
  expect(deleteText).toMatch(/⌘⌫|Delete.*Delete/);
  fireEvent.keyDown(menu, { key: "Escape", code: "Escape" });
  await waitFor(() => expect(screen.queryByRole("menu")).toBeNull());

  // Option makes N a dead key, so only the code names the letter.
  await select("beta.ts");
  keyOn(item("beta.ts"), "Dead", "KeyN", { alt: true, meta: true });
  pressEsc(await fieldNamed("New file name"));
  await waitFor(() => expect(queryField("New file name")).toBeNull());

  await select("beta.ts");
  keyOn(item("beta.ts"), "Dead", "KeyN", { alt: true, meta: true, shift: true });
  pressEsc(await fieldNamed("New folder name"));
  await waitFor(() => expect(queryField("New folder name")).toBeNull());

  await select("beta.ts");
  keyOn(item("beta.ts"), "n", "KeyN", { meta: true });
  await settle();
  expect(queryField("New file name")).toBeNull();

  await select("alpha.ts");
  keyOn(item("alpha.ts"), "Backspace", "Backspace", { meta: true });
  await waitFor(() => expect(editorApi.filesDelete).toHaveBeenCalledWith(ROOT, "src/alpha.ts"));

  await select("alpha.ts");
  keyOn(item("alpha.ts"), "Backspace", "Backspace");
  await settle();
  expect(editorApi.filesDelete).toHaveBeenCalledTimes(1);
  expect(editorApi.filesCreate).not.toHaveBeenCalled();
});
