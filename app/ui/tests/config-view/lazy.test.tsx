import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

// Alone in its file: a mocked module is evaluated once per file.
const h = vi.hoisted(() => ({ view: 0, api: 0 }));

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/extensions/api", async () =>
  (await import("../extensions/shell/helpers")).createExtApiMock(),
);
vi.mock("../../src/config/configApi", async () => {
  h.api += 1;
  return (await import("./mocks")).createConfigApiMock();
});
vi.mock("../../src/config/ConfigView", async (importOriginal) => {
  h.view += 1;
  return await importOriginal();
});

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

const activity = () => within(screen.getByRole("navigation", { name: "Activity" }));
const press = (name: string) => fireEvent.click(activity().getByRole("button", { name }));

test("config_view_is_lazy", async () => {
  const App = ((await import("../../src/App")) as { default: ComponentType }).default;
  render(<App />);
  await waitFor(() => expect(mocks.agentList).toHaveBeenCalled());
  await act(async () => {});
  press("Settings");
  press("Sessions");
  await act(async () => {});
  expect(h.view).toBe(0);
  expect(h.api).toBe(0);

  press("Agent configuration");
  const sidebar = within(screen.getByRole("complementary", { name: "Agent configuration" }));
  expect(await sidebar.findByRole("tab", { name: "Settings" })).toBeInTheDocument();
  expect(h.view).toBe(1);
  expect(h.api).toBe(1);
});
