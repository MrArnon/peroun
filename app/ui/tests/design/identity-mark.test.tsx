import { cleanup, render, screen } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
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
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
});

test("brand_mark_renders_with_title", async () => {
  const { Icon } = await import("../../src/ui/icons");
  const { container } = render(<Icon name="brand" title="Peroun" />);
  const mark = screen.getByRole("img", { name: "Peroun" });
  expect(mark.tagName.toLowerCase()).toBe("svg");
  expect(mark.querySelector("title")?.textContent).toBe("Peroun");
  expect(container.querySelectorAll("svg").length).toBeGreaterThanOrEqual(1);
  expect(mark.children.length).toBeGreaterThan(1);
});

test("empty_state_shows_brand_mark", async () => {
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  render(<App />);
  expect(await screen.findByRole("heading", { name: "No sessions open" })).toBeInTheDocument();
  expect(screen.getByRole("img", { name: "Peroun" })).toBeInTheDocument();
});
