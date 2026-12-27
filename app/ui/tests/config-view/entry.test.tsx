import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import { configMocks, resetConfigApi } from "./mocks";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/extensions/api", async () =>
  (await import("../extensions/shell/helpers")).createExtApiMock(),
);
vi.mock("../../src/config/configApi", async () => (await import("./mocks")).createConfigApiMock());

beforeEach(() => {
  resetApi();
  resetConfigApi();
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

test("activity_item_opens_the_view", async () => {
  const App = ((await import("../../src/App")) as { default: ComponentType }).default;
  render(<App />);
  await waitFor(() => expect(mocks.agentList).toHaveBeenCalled());
  await act(async () => {});
  expect(configMocks.configOverview).not.toHaveBeenCalled();

  fireEvent.click(activity().getByRole("button", { name: "Agent configuration" }));
  const sidebar = within(screen.getByRole("complementary", { name: "Agent configuration" }));
  expect(await sidebar.findByRole("tab", { name: "Settings" })).toBeInTheDocument();
  await waitFor(() => expect(configMocks.configOverview).toHaveBeenCalledWith(null));
  await act(async () => {});
  expect(configMocks.configOverview).toHaveBeenCalledTimes(1);
});
