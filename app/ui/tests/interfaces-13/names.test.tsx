import "@testing-library/jest-dom/vitest";
import { cleanup, render, screen } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SettingsView } from "../../src/workspace/SettingsView";
import { installMatchMedia, tauri } from "../theme/harness";
import { resetApi } from "../workspace/helpers";
import { install13 } from "./helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

beforeEach(() => {
  resetApi();
  install13();
  localStorage.clear();
  localStorage.setItem("peroun.settingsFolded", "[]");
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  Element.prototype.scrollIntoView = vi.fn();
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

// A name given by aria-label reads the same under every jsdom, whatever the content's name.
test("names_under_jsdom_26_are_unchanged", () => {
  localStorage.setItem(
    "peroun.hiddenGroups",
    JSON.stringify(["alpha", "beta", "Other sessions", "(no folder)"]),
  );
  render(<SettingsView />);
  for (const name of ["Show alpha", "Show beta"]) {
    const button = screen.getByRole("button", { name });
    expect(button).toHaveAttribute("aria-label", name);
  }
  const others = screen.getAllByRole("button", { name: "Show Other sessions" });
  expect(others).toHaveLength(2);
  for (const button of others) expect(button).toHaveAttribute("aria-label", "Show Other sessions");
});
