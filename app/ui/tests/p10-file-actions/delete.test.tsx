import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { setDirty } from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import {
  clearDirty,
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
  bodyText,
  CANCELLED,
  contextChoose,
  DELETE,
  disk,
  keyOn,
  listedUnder,
  mountTree,
  onPlatform,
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
  vi.mocked(editorApi.filesDelete).mockResolvedValue(CANCELLED);
});

afterEach(() => {
  cleanup();
  clearDirty();
});

const UNSAVED = "beta.ts has unsaved changes; save or discard them first";

test("delete_stops_on_unsaved_text", async () => {
  disk();
  const { onRetarget } = mountTree();
  await openFolder("src");
  await findItem("beta.ts");
  setDirty(abs("src/beta.ts"), true);

  await contextChoose("src", DELETE);
  await waitFor(() => expect(bodyText()).toContain(UNSAVED));
  await settle();
  expect(editorApi.filesDelete).not.toHaveBeenCalled();

  await contextChoose("beta.ts", DELETE);
  await settle();
  expect(bodyText()).toContain(UNSAVED);
  expect(editorApi.filesDelete).not.toHaveBeenCalled();

  await select("beta.ts");
  keyOn(item("beta.ts"), "Delete", "Delete");
  await settle();
  expect(editorApi.filesDelete).not.toHaveBeenCalled();

  await contextChoose("alpha.ts", DELETE);
  await waitFor(() => expect(editorApi.filesDelete).toHaveBeenCalledWith(ROOT, "src/alpha.ts"));

  await contextChoose("lib", DELETE);
  await waitFor(() => expect(editorApi.filesDelete).toHaveBeenLastCalledWith(ROOT, "lib"));
  expect(editorApi.filesDelete).toHaveBeenCalledTimes(2);

  setDirty(abs("src/beta.ts"), false);
  await contextChoose("beta.ts", DELETE);
  await waitFor(() => expect(editorApi.filesDelete).toHaveBeenLastCalledWith(ROOT, "src/beta.ts"));
  expect(onRetarget).not.toHaveBeenCalled();
});

test("delete_cancelled_changes_nothing", async () => {
  const levels = disk();
  const { onRetarget } = mountTree();
  await openFolder("src");
  await findItem("beta.ts");
  await settle();
  const before = { src: listedUnder("src"), root: listedUnder("") };

  await contextChoose("beta.ts", DELETE);
  await waitFor(() => expect(editorApi.filesDelete).toHaveBeenCalledWith(ROOT, "src/beta.ts"));
  await settle();
  expect(listedUnder("src")).toBe(before.src);
  expect(listedUnder("")).toBe(before.root);
  expect(item("beta.ts")).toBeInTheDocument();
  expect(onRetarget).not.toHaveBeenCalled();

  vi.mocked(editorApi.filesDelete).mockImplementation((_cwd, rel) => {
    levels.src = levels.src.filter((e) => `src/${e.name}` !== rel);
    return Promise.resolve({ kind: "done", from: abs(rel), to: abs(rel) });
  });
  await contextChoose("beta.ts", DELETE);
  await waitFor(() => expect(listedUnder("src")).toBeGreaterThan(before.src));
  await waitFor(() => expect(queryItem("beta.ts")).toBeNull());
  expect(item("alpha.ts")).toBeInTheDocument();
  expect(onRetarget).not.toHaveBeenCalled();
});
