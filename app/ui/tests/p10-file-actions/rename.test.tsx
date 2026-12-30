import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as editorApi from "../../src/editor/editorApi";
import {
  clearDirty,
  findItem,
  item,
  openFolder,
  queryItem,
  ROOT,
  resetMocks,
  settle,
} from "../explorer/helpers";
import {
  abs,
  contextChoose,
  disk,
  enter,
  fieldNamed,
  listedUnder,
  mountTree,
  onPlatform,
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
});

afterEach(() => {
  cleanup();
  clearDirty();
});

test("rename_retargets_open_tabs", async () => {
  const levels = disk();
  vi.mocked(editorApi.filesRename).mockImplementation((_cwd, from, to) => {
    const name = (rel: string) => rel.slice(rel.lastIndexOf("/") + 1);
    const parent = (rel: string) => (rel.includes("/") ? rel.slice(0, rel.lastIndexOf("/")) : "");
    const moved = levels[parent(from)].find((e) => e.name === name(from));
    if (!moved) return Promise.reject("Fake: nothing to rename");
    levels[parent(from)] = levels[parent(from)].filter((e) => e !== moved);
    levels[parent(to)] = [...levels[parent(to)], { ...moved, name: name(to) }];
    if (levels[from]) {
      levels[to] = levels[from];
      delete levels[from];
    }
    return Promise.resolve({ kind: "done", from: abs(from), to: abs(to) });
  });
  const { onRetarget, props } = mountTree();
  await openFolder("src");
  await findItem("beta.ts");
  const before = listedUnder("src");

  await contextChoose("beta.ts", RENAME);
  const field = await fieldNamed("New name for beta.ts");
  typeInto(field, "gamma.ts");
  enter(field);

  await waitFor(() =>
    expect(editorApi.filesRename).toHaveBeenCalledWith(ROOT, "src/beta.ts", "src/gamma.ts"),
  );
  await waitFor(() => expect(onRetarget).toHaveBeenCalledTimes(1));
  expect(onRetarget).toHaveBeenCalledWith(abs("src/beta.ts"), abs("src/gamma.ts"));
  await waitFor(() => expect(listedUnder("src")).toBeGreaterThan(before));
  await waitFor(() => expect(item("gamma.ts")).toHaveAttribute("aria-selected", "true"));
  expect(queryItem("beta.ts")).toBeNull();
  expect(queryField("New name for beta.ts")).toBeNull();

  await contextChoose("gamma.ts", RENAME);
  const same = await fieldNamed("New name for gamma.ts");
  typeInto(same, "Gamma.ts");
  enter(same);
  await waitFor(() =>
    expect(editorApi.filesRename).toHaveBeenLastCalledWith(ROOT, "src/gamma.ts", "src/Gamma.ts"),
  );
  await waitFor(() => expect(onRetarget).toHaveBeenCalledTimes(2));
  expect(onRetarget).toHaveBeenLastCalledWith(abs("src/gamma.ts"), abs("src/Gamma.ts"));

  const rootBefore = listedUnder("");
  await contextChoose("src", RENAME);
  const folder = await fieldNamed("New name for src");
  typeInto(folder, "code");
  enter(folder);
  await waitFor(() => expect(editorApi.filesRename).toHaveBeenLastCalledWith(ROOT, "src", "code"));
  await waitFor(() => expect(onRetarget).toHaveBeenCalledTimes(3));
  expect(onRetarget).toHaveBeenLastCalledWith(abs("src"), abs("code"));
  await waitFor(() => expect(listedUnder("")).toBeGreaterThan(rootBefore));
  await waitFor(() => expect(item("code")).toHaveAttribute("aria-selected", "true"));
  expect(queryItem("src")).toBeNull();

  await settle();
  expect(props.openFile).not.toHaveBeenCalled();
  expect(editorApi.filesCreate).not.toHaveBeenCalled();
  expect(editorApi.filesDelete).not.toHaveBeenCalled();
});
