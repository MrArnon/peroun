import { cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { SaveOutcome } from "../../src/api";
import * as dirty from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import {
  BASE,
  edit,
  editorText,
  forgetEditors,
  mount,
  PATH,
  resetMocks,
  save,
} from "../editor/support";

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/editor/dirty", { spy: true });
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn(),
}));

beforeEach(() => {
  resetMocks();
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText("a\nb\n"));
});

afterEach(() => {
  cleanup();
  forgetEditors();
});

const bodyText = () => document.body.textContent ?? "";

test("before_save_gates_the_save", async () => {
  const refuse = vi.fn().mockResolvedValue(false);
  await mount({ beforeSave: refuse }, { until: "a\nb\n" });
  edit("c");
  expect(await save()).toBe(false);
  expect(refuse).toHaveBeenCalledTimes(1);
  expect(refuse).toHaveBeenCalledWith("a\nb\nc", "lf");
  expect(editorApi.editorSave).not.toHaveBeenCalled();
  expect(dirty.isDirty(PATH)).toBe(true);
  cleanup();
  forgetEditors();

  const allow = vi.fn().mockResolvedValue(true);
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText("x\ny\n", { lineEnds: "crlf" }));
  await mount({ beforeSave: allow }, { until: "x\ny\n" });
  edit("z");
  expect(await save()).toBe(true);
  expect(allow).toHaveBeenCalledWith("x\ny\nz", "crlf");
  expect(editorApi.editorSave).toHaveBeenCalledTimes(1);
  expect(editorApi.editorSave).toHaveBeenCalledWith("fake-edit-1", "x\ny\nz", BASE.hash, "crlf");
  expect(dirty.isDirty(PATH)).toBe(false);
  cleanup();
  forgetEditors();

  vi.mocked(editorApi.editorSave).mockClear();
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText("a\nb\n"));
  await mount({}, { until: "a\nb\n" });
  edit("d");
  expect(await save()).toBe(true);
  expect(editorApi.editorSave).toHaveBeenCalledTimes(1);
  expect(editorApi.editorSave).toHaveBeenCalledWith("fake-edit-1", "a\nb\nd", BASE.hash, "lf");
});

test("invalid_and_cancelled_outcomes_are_not_saved", async () => {
  const invalid = {
    kind: "invalid",
    problems: [
      { path: "permissions.allow.0", message: "Fake first problem" },
      { path: "permissions.allow.1", message: "Fake second problem" },
    ],
  } as unknown as SaveOutcome;
  vi.mocked(editorApi.editorSave).mockResolvedValue(invalid);
  await mount({}, { until: "a\nb\n" });
  edit("c");
  expect(await save()).toBe(false);
  await waitFor(() => expect(bodyText()).toMatch(/Not saved: .*Fake first problem/));
  expect(bodyText()).not.toContain("Fake second problem");
  expect(dirty.isDirty(PATH)).toBe(true);
  cleanup();
  forgetEditors();

  vi.mocked(editorApi.editorSave).mockResolvedValue({ kind: "cancelled" } as SaveOutcome);
  await mount({}, { until: "a\nb\n" });
  edit("c");
  expect(await save()).toBe(false);
  await waitFor(() => expect(bodyText()).toMatch(/Not saved(?!:)/));
  expect(dirty.isDirty(PATH)).toBe(true);
});
