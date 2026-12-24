import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SettingsView } from "../../src/workspace/SettingsView";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  localStorage.setItem("peroun.hiddenGroups", JSON.stringify(["alpha", "beta", "gamma"]));
});

afterEach(cleanup);

test("showing one of several moves focus to the next, then the previous", () => {
  render(<SettingsView />);
  fireEvent.click(screen.getByRole("button", { name: "Show beta" }));
  expect(screen.getByRole("button", { name: "Show gamma" })).toHaveFocus();
  fireEvent.click(screen.getByRole("button", { name: "Show gamma" }));
  expect(screen.getByRole("button", { name: "Show alpha" })).toHaveFocus();
  fireEvent.click(screen.getByRole("button", { name: "Show alpha" }));
  expect(
    screen.getByRole("checkbox", { name: "Collapse repository groups by default" }),
  ).toHaveFocus();
  expect(screen.queryByRole("heading", { name: "Hidden repositories" })).not.toBeInTheDocument();
});
