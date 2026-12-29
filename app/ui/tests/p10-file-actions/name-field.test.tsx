import { cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as editorApi from "../../src/editor/editorApi";
import {
  clearDirty,
  file,
  findItem,
  item,
  openFolder,
  queryItem,
  ROOT,
  resetMocks,
  select,
  settle,
} from "../explorer/helpers";
import {
  abs,
  answerFileOps,
  bodyText,
  contextChoose,
  disk,
  enter,
  fieldNamed,
  listedUnder,
  MOVE_TO,
  mountTree,
  NEW_FILE,
  NEW_FOLDER,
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

const invalid = (field: HTMLElement) => field.getAttribute("aria-invalid") === "true";

async function expectRefused(field: HTMLElement, name: string) {
  typeInto(field, name);
  await waitFor(() => expect(invalid(field), JSON.stringify(name)).toBe(true));
  expect(field).toHaveAccessibleDescription(/\S/);
  enter(field);
  await settle();
  expect(editorApi.filesCreate, JSON.stringify(name)).not.toHaveBeenCalled();
  expect(field).toBeInTheDocument();
}

async function expectAccepted(field: HTMLElement, name: string) {
  typeInto(field, name);
  await waitFor(() => expect(invalid(field), JSON.stringify(name)).toBe(false));
}

const isBefore = (a: Element, b: Element) =>
  Boolean(a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING);

test("name_field_checks_as_you_type", async () => {
  disk();
  mountTree();
  await openFolder("src");
  await findItem("alpha.ts");
  await contextChoose("src", NEW_FILE);
  const field = await fieldNamed("New file name");
  expect(isBefore(item("src"), field)).toBe(true);
  expect(isBefore(field, item("alpha.ts"))).toBe(true);

  await expectAccepted(field, "a".repeat(255));
  await expectRefused(field, "a".repeat(256));
  await expectAccepted(field, `${"é".repeat(127)}a`);
  await expectRefused(field, "é".repeat(128));
  for (const name of [".", "..", "a/b", "a\\b", "a\u0001b", "a\u0000b", ".git", ".GIT"]) {
    await expectRefused(field, name);
  }
  await expectAccepted(field, "CON");
  await expectAccepted(field, "a<b>.txt");
  await expectAccepted(field, "trailing.");

  typeInto(field, "");
  enter(field);
  await settle();
  expect(editorApi.filesCreate).not.toHaveBeenCalled();

  await expectAccepted(field, "fine.ts");
  enter(field);
  await waitFor(() =>
    expect(editorApi.filesCreate).toHaveBeenCalledWith(ROOT, "src", "fine.ts", "file"),
  );
  expect(editorApi.filesCreate).toHaveBeenCalledTimes(1);
});

test("enter_creates_and_opens_a_new_file", async () => {
  const levels = disk();
  vi.mocked(editorApi.filesCreate).mockImplementation((_cwd, rel, name) => {
    levels[rel] = [...(levels[rel] ?? []), file(name)];
    return Promise.resolve({ kind: "done", from: null, to: abs(`${rel}/${name}`) });
  });
  const { props } = mountTree();
  await openFolder("src");
  await findItem("beta.ts");
  const before = listedUnder("src");

  await contextChoose("src", NEW_FILE);
  const field = await fieldNamed("New file name");
  typeInto(field, "gamma.ts");
  enter(field);

  await waitFor(() =>
    expect(editorApi.filesCreate).toHaveBeenCalledWith(ROOT, "src", "gamma.ts", "file"),
  );
  await waitFor(() => expect(listedUnder("src")).toBeGreaterThan(before));
  await waitFor(() => expect(item("gamma.ts")).toHaveAttribute("aria-selected", "true"));
  await waitFor(() =>
    expect(props.openFile).toHaveBeenCalledWith(abs("src/gamma.ts"), { edit: true }),
  );
  expect(props.openFile).toHaveBeenCalledTimes(1);
  expect(queryField("New file name")).toBeNull();

  vi.mocked(editorApi.filesCreate).mockImplementation((_cwd, rel, name) => {
    levels[rel] = [...(levels[rel] ?? []), { name, kind: "folder", inside: true, repo: false }];
    levels[`${rel}/${name}`] = [];
    return Promise.resolve({ kind: "done", from: null, to: abs(`${rel}/${name}`) });
  });
  await contextChoose("src", NEW_FOLDER);
  const folderField = await fieldNamed("New folder name");
  typeInto(folderField, "parts");
  enter(folderField);
  await waitFor(() =>
    expect(editorApi.filesCreate).toHaveBeenLastCalledWith(ROOT, "src", "parts", "folder"),
  );
  await waitFor(() => expect(item("parts")).toHaveAttribute("aria-selected", "true"));
  await settle();
  expect(props.openFile).toHaveBeenCalledTimes(1);
});

test("escape_cancels", async () => {
  disk();
  const { onRetarget } = mountTree();
  await openFolder("src");
  await findItem("beta.ts");

  await contextChoose("src", NEW_FILE);
  const created = await fieldNamed("New file name");
  typeInto(created, "gamma.ts");
  pressEsc(created);
  await waitFor(() => expect(queryField("New file name")).toBeNull());

  await contextChoose("src", NEW_FOLDER);
  const folder = await fieldNamed("New folder name");
  typeInto(folder, "parts");
  fireEvent.blur(folder);
  await waitFor(() => expect(queryField("New folder name")).toBeNull());

  await contextChoose("beta.ts", RENAME);
  const renamed = await fieldNamed("New name for beta.ts");
  typeInto(renamed, "delta.ts");
  pressEsc(renamed);
  await waitFor(() => expect(queryField("New name for beta.ts")).toBeNull());
  expect(item("beta.ts")).toBeInTheDocument();

  await contextChoose("beta.ts", RENAME);
  const left = await fieldNamed("New name for beta.ts");
  typeInto(left, "delta.ts");
  fireEvent.blur(left);
  await waitFor(() => expect(queryField("New name for beta.ts")).toBeNull());

  await settle();
  expect(editorApi.filesCreate).not.toHaveBeenCalled();
  expect(editorApi.filesRename).not.toHaveBeenCalled();
  expect(onRetarget).not.toHaveBeenCalled();
  expect(queryItem("gamma.ts")).toBeNull();
  expect(queryItem("delta.ts")).toBeNull();
});

test("rename_selects_up_to_the_last_dot", async () => {
  disk();
  mountTree();
  await openFolder("src");
  await findItem("archive.tar.gz");

  const cases: [string, number][] = [
    ["beta.ts", 4],
    ["archive.tar.gz", 11],
    [".env", 4],
    ["src", 3],
    ["README.md", 6],
  ];
  for (const [name, end] of cases) {
    await contextChoose(name, RENAME);
    const field = (await fieldNamed(`New name for ${name}`)) as HTMLInputElement;
    expect(field.value).toBe(name);
    await waitFor(() => expect(document.activeElement).toBe(field));
    await waitFor(() => expect([field.selectionStart, field.selectionEnd]).toEqual([0, end]));
    pressEsc(field);
    await waitFor(() => expect(queryField(`New name for ${name}`)).toBeNull());
  }

  disk({ "": [{ name: "lib.v2", kind: "folder", inside: true, repo: false }], "lib.v2": [] });
  cleanup();
  mountTree();
  await findItem("lib.v2");
  await contextChoose("lib.v2", RENAME);
  const folder = (await fieldNamed("New name for lib.v2")) as HTMLInputElement;
  await waitFor(() => expect([folder.selectionStart, folder.selectionEnd]).toEqual([0, 6]));
});

test("core_refusals_show_in_place", async () => {
  disk();
  const { onRetarget } = mountTree();
  await openFolder("src");
  await findItem("beta.ts");

  const exists = "Fake refusal: an item with this name is already here";
  vi.mocked(editorApi.filesCreate).mockRejectedValue(exists);
  await contextChoose("src", NEW_FILE);
  const created = await fieldNamed("New file name");
  typeInto(created, "alpha.ts");
  enter(created);
  await waitFor(() => expect(bodyText()).toContain(exists));
  const kept = await fieldNamed("New file name");
  expect((kept as HTMLInputElement).value).toBe("alpha.ts");
  expect(kept).toHaveAccessibleDescription(expect.stringContaining(exists));
  pressEsc(kept);
  await waitFor(() => expect(queryField("New file name")).toBeNull());

  const config = "Fake refusal: change this file in another view";
  vi.mocked(editorApi.filesRename).mockRejectedValue(config);
  await contextChoose("beta.ts", RENAME);
  const renamed = await fieldNamed("New name for beta.ts");
  typeInto(renamed, "settings.json");
  enter(renamed);
  await waitFor(() => expect(bodyText()).toContain(config));
  const still = await fieldNamed("New name for beta.ts");
  expect((still as HTMLInputElement).value).toBe("settings.json");
  expect(still).toHaveAccessibleDescription(expect.stringContaining(config));
  expect(editorApi.filesRename).toHaveBeenCalledWith(ROOT, "src/beta.ts", "src/settings.json");
  expect(onRetarget).not.toHaveBeenCalled();
});

test("focus_returns_to_the_tree", async () => {
  const levels = disk();
  vi.mocked(editorApi.filesRename).mockImplementation((_cwd, from, to) => {
    levels.src = levels.src.map((e) => (e.name === "beta.ts" ? file("delta.ts") : e));
    return Promise.resolve({ kind: "done", from: abs(from), to: abs(to) });
  });
  mountTree();
  await openFolder("src");
  await findItem("beta.ts");

  await select("beta.ts");
  await contextChoose("beta.ts", RENAME);
  pressEsc(await fieldNamed("New name for beta.ts"));
  await waitFocusOn("beta.ts");

  await contextChoose("src", NEW_FILE);
  pressEsc(await fieldNamed("New file name"));
  await waitFocusOn("src");

  await contextChoose("alpha.ts", MOVE_TO);
  const dialog = await screen.findByRole("dialog");
  fireEvent.keyDown(dialog, { key: "Escape", code: "Escape" });
  await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
  await waitFocusOn("alpha.ts");

  await contextChoose("alpha.ts", /^Delete/);
  await waitFor(() => expect(editorApi.filesDelete).toHaveBeenCalled());
  await waitFocusOn("alpha.ts");

  await contextChoose("beta.ts", RENAME);
  const field = await fieldNamed("New name for beta.ts");
  typeInto(field, "delta.ts");
  enter(field);
  await findItem("delta.ts");
  await waitFocusOn("delta.ts");
});
