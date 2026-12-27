import { act, cleanup } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as editorApi from "../../src/editor/editorApi";
import {
  edit,
  editorText,
  forgetEditors,
  handle,
  mount,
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

test("a quiet save of a reviewed file asks nothing and says where to review", async () => {
  const gate = vi.fn().mockResolvedValue(true);
  await mount({ beforeSave: gate }, { until: "a\nb\n" });
  edit("c");
  let saved = true;
  await act(async () => {
    saved = await handle().save(true);
  });
  expect(saved).toBe(false);
  expect(gate).not.toHaveBeenCalled();
  expect(editorApi.editorSave).not.toHaveBeenCalled();
  expect(handle().blocked()).toBe("Review the changes to sample.ts in its tab");
});

test("a hidden reviewed file does not open its review", async () => {
  const gate = vi.fn().mockResolvedValue(true);
  const view = await mount({ beforeSave: gate }, { until: "a\nb\n" });
  edit("c");
  view.rerender({ visible: false });
  expect(await save()).toBe(false);
  expect(gate).not.toHaveBeenCalled();
  view.rerender({ visible: true });
  expect(await save()).toBe(true);
  expect(gate).toHaveBeenCalledTimes(1);
});
