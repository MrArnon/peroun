import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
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

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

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

test("a failed write leaves no focus target for a later list change", async () => {
  render(
    <>
      <button type="button">Elsewhere</button>
      <SettingsView />
    </>,
  );
  const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("full");
  });
  fireEvent.click(screen.getByRole("button", { name: "Show beta" }));
  expect(screen.getByRole("button", { name: "Show beta" })).toBeInTheDocument();
  setItem.mockRestore();

  const elsewhere = screen.getByRole("button", { name: "Elsewhere" });
  elsewhere.focus();
  act(() => {
    localStorage.setItem("peroun.hiddenGroups", JSON.stringify(["alpha", "gamma"]));
    window.dispatchEvent(new StorageEvent("storage", { key: "peroun.hiddenGroups" }));
  });
  expect(screen.queryByRole("button", { name: "Show beta" })).not.toBeInTheDocument();
  expect(elsewhere).toHaveFocus();
});

test("the no-folder row is told apart from a folder named like it", () => {
  localStorage.setItem("peroun.hiddenGroups", JSON.stringify(["Other sessions", "(no folder)"]));
  render(<SettingsView />);
  const [folder, noFolder] = screen.getAllByRole("button", { name: "Show Other sessions" });
  expect(folder).not.toHaveAttribute("aria-describedby");
  expect(noFolder).toHaveAccessibleDescription("Sessions without a folder");
});
