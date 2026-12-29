import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as editorApi from "../../src/editor/editorApi";
import { clearDirty, findItem, ROOT, resetMocks, settle } from "../explorer/helpers";
import {
  answerFileOps,
  contextChoose,
  disk,
  enter,
  fieldNamed,
  mountTree,
  NEW_FILE,
  onPlatform,
  typeInto,
} from "./support";

vi.hoisted(() => {
  vi.spyOn(navigator, "platform", "get").mockReturnValue("Win32");
  vi.spyOn(navigator, "userAgent", "get").mockReturnValue("Mozilla/5.0 (Windows NT 10.0; Fake)");
});

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");

beforeEach(() => {
  onPlatform("windows");
  resetMocks();
  answerFileOps();
});

afterEach(() => {
  cleanup();
  clearDirty();
});

const invalid = (field: HTMLElement) => field.getAttribute("aria-invalid") === "true";

test("name_field_checks_as_you_type", async () => {
  disk();
  mountTree();
  await findItem("src");
  await contextChoose("src", NEW_FILE);
  const field = await fieldNamed("New file name");

  const refused = [
    "CON",
    "con",
    "Con.txt",
    "PRN",
    "AUX.md",
    "NUL",
    "COM1",
    "com9.log",
    "LPT1",
    "LPT9.txt",
    "a<b",
    "a>b",
    'a"b',
    "a:b",
    "a|b",
    "a?b",
    "a*b",
    "trailing.",
    "trailing ",
    "a".repeat(256),
    ".git",
  ];
  for (const name of refused) {
    typeInto(field, name);
    await waitFor(() => expect(invalid(field), JSON.stringify(name)).toBe(true));
    expect(field, JSON.stringify(name)).toHaveAccessibleDescription(/\S/);
    enter(field);
    await settle();
    expect(editorApi.filesCreate, JSON.stringify(name)).not.toHaveBeenCalled();
  }

  for (const name of ["CONSOLE.txt", "a".repeat(255), "COM10", "notes.v2.md"]) {
    typeInto(field, name);
    await waitFor(() => expect(invalid(field), JSON.stringify(name)).toBe(false));
  }

  typeInto(field, "notes.v2.md");
  enter(field);
  await waitFor(() =>
    expect(editorApi.filesCreate).toHaveBeenCalledWith(ROOT, "src", "notes.v2.md", "file"),
  );
});
