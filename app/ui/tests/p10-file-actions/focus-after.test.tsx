import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as editorApi from "../../src/editor/editorApi";
import {
  clearDirty,
  dir,
  file,
  findItem,
  item,
  openFolder,
  queryItem,
  resetMocks,
  settle,
} from "../explorer/helpers";
import {
  abs,
  answerFileOps,
  bodyText,
  contextChoose,
  DELETE,
  disk,
  enter,
  expectFocusOn,
  fieldNamed,
  type Levels,
  MOVE_TO,
  mountTree,
  NEW_FILE,
  onPlatform,
  pressEsc,
  queryField,
  RENAME,
  typeInto,
  waitFocusOn,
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

const parentOf = (rel: string) => (rel.includes("/") ? rel.slice(0, rel.lastIndexOf("/")) : "");
const nameOf = (rel: string) => rel.slice(rel.lastIndexOf("/") + 1);

function moveOnDisk(levels: Levels) {
  vi.mocked(editorApi.filesRename).mockImplementation((_cwd, from, to) => {
    const moved = levels[parentOf(from)].find((e) => e.name === nameOf(from));
    if (!moved) return Promise.reject("Fake: nothing to move");
    levels[parentOf(from)] = levels[parentOf(from)].filter((e) => e !== moved);
    levels[parentOf(to)] = [...(levels[parentOf(to)] ?? []), { ...moved, name: nameOf(to) }];
    return Promise.resolve({ kind: "done", from: abs(from), to: abs(to) });
  });
}

async function moveWithList(from: string, to: string) {
  await contextChoose(from, MOVE_TO);
  const dialog = await screen.findByRole("dialog");
  const filter = within(dialog).getByRole("searchbox");
  typeInto(filter, to);
  enter(filter);
}

test("a_move_into_a_closed_folder_opens_it_and_focuses_the_item", async () => {
  const levels = disk({
    "": [dir("lib"), dir("src")],
    lib: [dir("inner")],
    "lib/inner": [file("keep.ts")],
    src: [file("app.ts")],
  });
  moveOnDisk(levels);
  mountTree();
  await openFolder("src");
  await findItem("app.ts");
  await contextChoose("app.ts", MOVE_TO);
  const dialog = await screen.findByRole("dialog");
  const filter = within(dialog).getByRole("searchbox");
  typeInto(filter, "lib");
  fireEvent.keyDown(filter, { key: "ArrowRight", code: "ArrowRight" });
  await within(dialog).findByRole("option", { name: "lib/inner" });
  typeInto(filter, "inner");
  enter(filter);

  await findItem("keep.ts");
  await waitFor(() => expect(item("app.ts")).toHaveAttribute("aria-selected", "true"));
  await waitFocusOn("app.ts");
  expect(item("lib")).toHaveAttribute("aria-expanded", "true");
});

test("a_done_delete_focuses_the_next_item_or_the_one_above", async () => {
  const levels = disk({
    "": [dir("src"), file("z.md")],
    src: [file("alpha.ts"), file("beta.ts")],
  });
  vi.mocked(editorApi.filesDelete).mockImplementation((_cwd, rel) => {
    levels[parentOf(rel)] = levels[parentOf(rel)].filter((e) => e.name !== nameOf(rel));
    return Promise.resolve({ kind: "done", from: null, to: abs(rel) });
  });
  mountTree();
  await openFolder("src");
  await findItem("alpha.ts");

  await contextChoose("alpha.ts", DELETE);
  await waitFor(() => expect(queryItem("alpha.ts")).toBeNull());
  await waitFocusOn("beta.ts");

  await contextChoose("z.md", DELETE);
  await waitFor(() => expect(queryItem("z.md")).toBeNull());
  await waitFocusOn("beta.ts");
});

test("a_refused_move_from_the_list_focuses_the_item", async () => {
  disk({ "": [dir("lib"), dir("src")], lib: [], src: [file("app.ts")] });
  vi.mocked(editorApi.filesRename).mockRejectedValue("Fake: the target is taken");
  mountTree();
  await openFolder("src");
  await findItem("app.ts");

  await moveWithList("app.ts", "lib");
  await waitFor(() => expect(bodyText()).toContain("Fake: the target is taken"));
  await waitFocusOn("app.ts");
});

test("a_waiting_focus_request_yields_to_the_owner", async () => {
  const levels = disk({ "": [dir("src"), file("README.md")], src: [] });
  mountTree();
  await openFolder("src");
  await contextChoose("src", NEW_FILE);
  const field = await fieldNamed("New file name");
  typeInto(field, "late.ts");
  enter(field);
  await waitFor(() => expect(queryField("New file name")).toBeNull());
  await settle();

  const readme = item("README.md");
  fireEvent.pointerDown(readme, { button: 0 });
  fireEvent.click(readme);
  readme.focus();
  levels.src = [file("late.ts")];
  fireEvent.click(screen.getByRole("button", { name: "Refresh" }));
  await findItem("late.ts");
  await settle();
  expectFocusOn("README.md");
});

test("escape_in_the_toolbar_field_focuses_its_button", async () => {
  disk();
  mountTree();
  await findItem("src");
  const button = screen.getByRole("button", { name: "New file" });
  fireEvent.click(button);
  pressEsc(await fieldNamed("New file name"));
  await waitFor(() => expect(document.activeElement).toBe(button));
});

test("leaving_the_field_keeps_focus_where_it_went", async () => {
  disk();
  mountTree();
  await openFolder("src");
  await findItem("beta.ts");
  await contextChoose("beta.ts", RENAME);
  const field = await fieldNamed("New name for beta.ts");
  const refresh = screen.getByRole("button", { name: "Refresh" });
  refresh.focus();
  fireEvent.blur(field, { relatedTarget: refresh });
  await waitFor(() => expect(queryField("New name for beta.ts")).toBeNull());
  await settle();
  expect(document.activeElement).toBe(refresh);
});

test("an_empty_name_says_so_and_an_unchanged_one_cancels", async () => {
  disk();
  mountTree();
  await openFolder("src");
  await findItem("beta.ts");

  await contextChoose("src", NEW_FILE);
  const field = await fieldNamed("New file name");
  enter(field);
  await waitFor(() => expect(field).toHaveAccessibleDescription("A name cannot be empty"));
  expect(editorApi.filesCreate).not.toHaveBeenCalled();
  pressEsc(field);

  await contextChoose("beta.ts", RENAME);
  enter(await fieldNamed("New name for beta.ts"));
  await waitFor(() => expect(queryField("New name for beta.ts")).toBeNull());
  await waitFocusOn("beta.ts");
  expect(editorApi.filesRename).not.toHaveBeenCalled();
});

test("tab_stays_in_the_move_list", async () => {
  disk();
  mountTree();
  await openFolder("src");
  await findItem("beta.ts");
  await contextChoose("beta.ts", MOVE_TO);
  const dialog = await screen.findByRole("dialog");
  const filter = within(dialog).getByRole("searchbox");
  expect(fireEvent.keyDown(filter, { key: "Tab", code: "Tab" })).toBe(false);
  expect(screen.getByRole("dialog")).toBeInTheDocument();
});

test("the_name_field_is_a_group_in_the_tree", async () => {
  disk();
  mountTree();
  await openFolder("src");
  await contextChoose("src", NEW_FILE);
  const field = await fieldNamed("New file name");
  const owner = field.closest('[role="tree"] > *');
  expect(owner?.tagName).toBe("FIELDSET");
});
