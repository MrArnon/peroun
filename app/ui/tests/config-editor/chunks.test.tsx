import { act, cleanup, fireEvent } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as dirty from "../../src/editor/dirty";
import * as editorApi from "../../src/editor/editorApi";
import { edit, editorText, forgetEditors, handle, resetMocks } from "../editor/support";
import {
  buttonIn,
  CONFIG_PATH,
  configFile,
  mountTab,
  PLAIN_PATH,
  plainFile,
  preview,
  reviewDialog,
} from "./support";

const loads = vi.hoisted(() => ({
  api: 0,
  diff: 0,
  check: null as null | ((...a: unknown[]) => unknown),
}));

vi.mock("../../src/api");
vi.mock("../../src/viewer/viewerApi");
vi.mock("../../src/editor/editorApi");
vi.mock("../../src/editor/dirty", { spy: true });
vi.mock("../../src/viewer/tokens/tokenize", async (importOriginal) => ({
  ...(await importOriginal<typeof import("../../src/viewer/tokens/tokenize")>()),
  tokenize: vi.fn(),
}));
vi.mock("../../src/config/configApi", async (importOriginal) => {
  loads.api++;
  const actual = await importOriginal<Record<string, unknown>>();
  const out: Record<string, unknown> = {};
  for (const [name, value] of Object.entries(actual)) {
    out[name] = typeof value === "function" ? vi.fn() : value;
  }
  out.configCheck = vi.fn((...args: unknown[]) => loads.check?.(...args));
  return out;
});
vi.mock("../../src/config/ConfigDiff", async (importOriginal) => {
  loads.diff++;
  return importOriginal<object>();
});

vi.setConfig({ testTimeout: 20_000 });

beforeEach(() => {
  resetMocks();
  loads.check = () => Promise.resolve(preview());
});

afterEach(() => {
  cleanup();
  forgetEditors();
  dirty.drop(CONFIG_PATH);
  dirty.drop(PLAIN_PATH);
});

test("editor_loads_no_config_chunk_for_ordinary_files", async () => {
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText("alpha\n"));
  await mountTab(plainFile(), false, "alpha\n");
  edit("beta\n");
  await act(async () => {
    expect(await handle(PLAIN_PATH).save()).toBe(true);
  });
  expect(editorApi.editorSave).toHaveBeenCalledTimes(1);
  expect(loads.api).toBe(0);
  expect(loads.diff).toBe(0);
  cleanup();
  forgetEditors();

  // The same counters see the parts load for a config tab.
  vi.mocked(editorApi.editorOpen).mockResolvedValue(editorText("---\nname: reviewer\n---\n"));
  await mountTab(configFile(), true, "---\nname: reviewer\n---\n");
  edit("fake body");
  let pending: Promise<boolean> = Promise.resolve(false);
  act(() => {
    pending = handle(CONFIG_PATH).save();
  });
  const dialog = await reviewDialog();
  expect(loads.api).toBe(1);
  expect(loads.diff).toBe(1);
  fireEvent.click(buttonIn(dialog, "Cancel"));
  await act(async () => {
    expect(await pending).toBe(false);
  });
  expect(editorApi.editorSave).toHaveBeenCalledTimes(1);
});
