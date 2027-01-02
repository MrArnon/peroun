import "@testing-library/jest-dom/vitest";
import { act, cleanup, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { unfoldSetting } from "../../src/workspace/settingsFolds";
import { expectFolded, IDS, KEY, NAMES, renderSettings, stored } from "../p12-settings/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";
import { installPowerMocks } from "./power";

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

test("unfold_setting_opens_one", async () => {
  await renderSettings();
  expectFolded(NAMES);

  act(() => unfoldSetting("sessions"));
  await waitFor(() => expectFolded(NAMES.filter((name) => name !== "Sessions")));
  expect(stored()).toEqual(IDS.filter((id) => id !== "sessions"));

  act(() => unfoldSetting("sessions"));
  expectFolded(NAMES.filter((name) => name !== "Sessions"));
  expect(stored()).toEqual(IDS.filter((id) => id !== "sessions"));
});
