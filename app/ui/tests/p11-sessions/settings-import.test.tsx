import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SettingsView } from "../../src/workspace/SettingsView";
import { HIDDEN_SESSIONS_KEY, storedIds } from "../p10-sessions/fixtures";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";
import { KEPT_KEY, keptIds, REFUSED, SHOW_GROUP, store } from "./fixtures";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/workspace/otherFolders", () => {
  throw new Error("fake chunk load failure");
});
await import("../../src/api");

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  cleanup();
  localStorage.clear();
});

test("a_part_that_cannot_load_keeps_the_list", async () => {
  store(HIDDEN_SESSIONS_KEY, ["t1", "g1"]);
  store(KEPT_KEY, ["t1", "g1"]);
  render(<SettingsView />);
  fireEvent.click(screen.getByRole("button", { name: SHOW_GROUP }));
  expect(await screen.findByText(REFUSED)).toBeVisible();
  expect(screen.getByRole("button", { name: SHOW_GROUP })).toBeVisible();
  expect(storedIds()).toEqual(["t1", "g1"]);
  expect(keptIds()).toEqual(["t1", "g1"]);
});
