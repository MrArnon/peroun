import "@testing-library/jest-dom/vitest";
import { cleanup } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  body,
  click,
  expectFolded,
  foldAll,
  IDS,
  KEY,
  NAMES,
  renderSettings,
  stored,
  toggle,
} from "../p12-settings/helpers";
import { installPowerMocks } from "../p13-awake/power";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

beforeEach(() => {
  resetApi();
  installPowerMocks();
  localStorage.clear();
  localStorage.removeItem(KEY);
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  Object.defineProperty(Element.prototype, "scrollIntoView", {
    configurable: true,
    writable: true,
    value: vi.fn(),
  });
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

test("a_first_start_folds_every_category", async () => {
  expect(localStorage.getItem(KEY)).toBeNull();
  await renderSettings();
  expectFolded(NAMES);
  for (const name of NAMES) {
    expect(toggle(name), name).toHaveAttribute("aria-expanded", "false");
    expect(body(name).children, `${name} renders no content`).toHaveLength(0);
  }
  expect(foldAll()).toHaveAccessibleName("Unfold all");
});

test("unfolding_one_stores_the_rest", async () => {
  await renderSettings();
  click(toggle("Sessions"));
  expectFolded(NAMES.filter((name) => name !== "Sessions"));
  expect(stored()).toEqual(IDS.filter((id) => id !== "sessions"));
});

test("an_empty_list_keeps_all_open", async () => {
  localStorage.setItem(KEY, "[]");
  await renderSettings();
  expectFolded([]);
  expect(foldAll()).toHaveAccessibleName("Fold all");
  expect(stored()).toEqual([]);
});
