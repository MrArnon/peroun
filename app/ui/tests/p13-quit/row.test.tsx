import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";
import { p13Api, QUIT_GUARD_KEY, QUIT_GUARD_ROW } from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");
const { SettingsView } = await import("../../src/workspace/SettingsView");

const FOLDED = "peroun.settingsFolded";

beforeEach(() => {
  resetApi();
  p13Api();
  localStorage.clear();
  localStorage.setItem(FOLDED, "[]");
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const row = () => screen.findByRole("checkbox", { name: QUIT_GUARD_ROW });

test("the_row_stores_the_switch", async () => {
  render(<SettingsView />);
  const box = await row();
  expect(box).toBeChecked();
  expect(localStorage.getItem(QUIT_GUARD_KEY) ?? "1").toBe("1");

  fireEvent.click(box);
  expect(box).not.toBeChecked();
  expect(localStorage.getItem(QUIT_GUARD_KEY)).toBe("0");

  fireEvent.click(box);
  expect(box).toBeChecked();
  expect(localStorage.getItem(QUIT_GUARD_KEY)).toBe("1");

  fireEvent.click(box);
  cleanup();
  render(<SettingsView />);
  expect(await row()).not.toBeChecked();

  cleanup();
  localStorage.setItem(QUIT_GUARD_KEY, "1");
  render(<SettingsView />);
  expect(await row()).toBeChecked();
});
