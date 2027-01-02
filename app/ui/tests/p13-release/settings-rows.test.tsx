import "@testing-library/jest-dom/vitest";
import { cleanup, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import {
  body,
  click,
  expectFolded,
  KEY,
  NAMES,
  renderSettings,
  toggle,
} from "../p12-settings/helpers";
import { installPowerMocks } from "../p13-awake/power";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";

vi.mock("../../src/ui/platform", () => ({ osName: () => "mac" }));
vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

beforeEach(() => {
  resetApi();
  installPowerMocks();
  localStorage.clear();
  localStorage.removeItem("peroun.settingsFolded");
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

test("settings_rows_of_four_lanes", async () => {
  expect(localStorage.getItem(KEY)).toBeNull();
  await renderSettings();
  expectFolded(NAMES);

  click(toggle("Sessions"));
  const sessions = within(body("Sessions"));
  for (const name of [
    "Keep the computer awake while sessions work",
    "Let the display sleep",
    "Ask before quitting while sessions work",
  ]) {
    expect(await sessions.findByRole("checkbox", { name }), name).toBeChecked();
  }
  expect(sessions.getByRole("button", { name: "Forget unsent drafts" })).toBeInTheDocument();

  click(toggle("Notifications"));
  const group = within(body("Notifications")).getByRole("group", { name: "Play a sound" });
  for (const name of ["Needs you", "Finished", "Failed"]) {
    expect(within(group).getByRole("checkbox", { name }), name).toBeInTheDocument();
  }
  expectFolded(NAMES.filter((n) => n !== "Sessions" && n !== "Notifications"));
});
