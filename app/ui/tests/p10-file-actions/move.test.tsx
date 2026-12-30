import { cleanup, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as editorApi from "../../src/editor/editorApi";
import {
  clearDirty,
  dir,
  file,
  findItem,
  item,
  openFolder,
  ROOT,
  resetMocks,
  settle,
} from "../explorer/helpers";
import {
  dragLabel,
  installPointer,
  pointerMove,
  pointerUp,
  pressEscape,
  removePointer,
} from "../p9-tree-drag/pointer";
import { dragTo, dropAt } from "../p9-tree-drag/scene";
import {
  abs,
  contextChoose,
  disk,
  enter,
  type Levels,
  listedUnder,
  MOVE_TO,
  mountTree,
  onPlatform,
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
});

afterEach(() => {
  cleanup();
  clearDirty();
  removePointer();
});

const LIB_AT = { x: 150, y: 50 };
const SRC_AT = { x: 350, y: 50 };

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

async function scene() {
  const levels = disk({
    "": [dir("lib"), dir("src"), file("README.md")],
    src: [file("app.ts")],
    lib: [],
  });
  moveOnDisk(levels);
  const view = mountTree();
  await openFolder("lib");
  await openFolder("src");
  await findItem("app.ts");
  const rowText = (label: string) => within(item(label)).getAllByText(label)[0];
  let pressed: Element = document.body;
  installPointer((x) => {
    if (x < 100) return pressed;
    if (x >= 100 && x < 200) return rowText("lib");
    if (x >= 300 && x < 400) return rowText("src");
    return document.body;
  });
  const row = (label: string) => {
    pressed = rowText(label);
    return pressed;
  };
  return { ...view, levels, row };
}

const labelText = (name: string) => dragLabel(name)?.textContent ?? "";

test("a_drag_onto_a_folder_moves", async () => {
  const s = await scene();

  const app = s.row("app.ts");
  await dragTo(app, LIB_AT);
  expect(labelText("app.ts")).toContain("Move to lib");
  pointerMove(app, SRC_AT);
  await settle();
  expect(labelText("app.ts")).not.toContain("Move to");
  pointerUp(app, SRC_AT);
  await settle();
  expect(editorApi.filesRename).not.toHaveBeenCalled();

  const readme = s.row("README.md");
  await dragTo(readme, SRC_AT);
  expect(labelText("README.md")).toContain("Move to src");
  pressEscape(readme);
  await settle();
  expect(dragLabel("README.md")).toBeNull();
  pointerUp(readme, SRC_AT);
  await settle();
  expect(editorApi.filesRename).not.toHaveBeenCalled();
  expect(s.onRetarget).not.toHaveBeenCalled();

  const srcBefore = listedUnder("src");
  const libBefore = listedUnder("lib");
  await dropAt(s.row("app.ts"), LIB_AT);
  await waitFor(() =>
    expect(editorApi.filesRename).toHaveBeenCalledWith(ROOT, "src/app.ts", "lib/app.ts"),
  );
  await waitFor(() =>
    expect(s.onRetarget).toHaveBeenCalledWith(abs("src/app.ts"), abs("lib/app.ts")),
  );
  await waitFor(() => expect(listedUnder("src")).toBeGreaterThan(srcBefore));
  await waitFor(() => expect(listedUnder("lib")).toBeGreaterThan(libBefore));
  await waitFor(() => expect(item("app.ts")).toHaveAttribute("aria-selected", "true"));

  await dropAt(s.row("src"), LIB_AT);
  await waitFor(() =>
    expect(editorApi.filesRename).toHaveBeenLastCalledWith(ROOT, "src", "lib/src"),
  );
  await waitFor(() => expect(s.onRetarget).toHaveBeenLastCalledWith(abs("src"), abs("lib/src")));
  expect(editorApi.filesRename).toHaveBeenCalledTimes(2);
  expect(s.props.openFile).not.toHaveBeenCalled();
});

function filterField(dialog: HTMLElement): HTMLElement {
  return (
    within(dialog).queryByRole("searchbox") ??
    within(dialog).queryByRole("combobox") ??
    within(dialog).getByRole("textbox")
  );
}

const optionNames = (listbox: HTMLElement) =>
  within(listbox)
    .queryAllByRole("option")
    .map((o) => o.textContent ?? "");

test("move_to_lists_folders", async () => {
  const levels = disk({
    "": [dir("docs"), dir("lib"), dir("src"), file("README.md")],
    src: [file("app.ts")],
    lib: [dir("inner")],
    docs: [],
    "lib/inner": [],
  });
  moveOnDisk(levels);
  const { onRetarget } = mountTree();
  await openFolder("src");
  await findItem("app.ts");

  await contextChoose("app.ts", MOVE_TO);
  const dialog = await screen.findByRole("dialog");
  const listbox = within(dialog).getByRole("listbox");
  await waitFor(() => expect(optionNames(listbox).some((n) => /\bdocs\b/.test(n))).toBe(true));
  const names = optionNames(listbox);
  expect(names.some((n) => /\blib\b/.test(n))).toBe(true);
  expect(names.some((n) => /README\.md/.test(n))).toBe(false);
  expect(names.some((n) => /app\.ts/.test(n))).toBe(false);
  expect(listedUnder("lib/inner")).toBe(0);

  const filter = filterField(dialog);
  typeInto(filter, "do");
  await waitFor(() => expect(optionNames(listbox).every((n) => /docs/.test(n))).toBe(true));
  expect(optionNames(listbox).length).toBeGreaterThan(0);
  enter(filter);

  await waitFor(() =>
    expect(editorApi.filesRename).toHaveBeenCalledWith(ROOT, "src/app.ts", "docs/app.ts"),
  );
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await waitFor(() =>
    expect(onRetarget).toHaveBeenCalledWith(abs("src/app.ts"), abs("docs/app.ts")),
  );
  expect(editorApi.filesRename).toHaveBeenCalledTimes(1);
});
