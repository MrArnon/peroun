import "@testing-library/jest-dom/vitest";
import { cleanup, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { body, click, renderSettings, toggle } from "../p12-settings/helpers";
import { installPowerMocks } from "../p13-awake/power";
import { MISSING } from "../p13-node/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

beforeEach(() => {
  resetApi();
  installPowerMocks();
  mocks.nodeStatus = vi.fn().mockResolvedValue(MISSING);
  mocks.agentsList = vi.fn().mockResolvedValue({ agents: [], notice: null });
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

test("the_node_panel_in_settings", async () => {
  await renderSettings();
  click(toggle("Agents"));
  const agents = body("Agents");
  const panel = await within(agents).findByRole("region", { name: "Node.js is needed" });
  const first = await within(agents).findByText("Default agent");
  expect(
    panel.compareDocumentPosition(first) & Node.DOCUMENT_POSITION_FOLLOWING,
    "the panel sits above the agents",
  ).toBeTruthy();
  expect(mocks.nodeStatus).toHaveBeenCalledWith(false);

  click(toggle("Connections"));
  click(await within(body("Connections")).findByRole("button", { name: "New profile" }));
  await waitFor(() => expect(screen.getByRole("form", { name: "New profile" })).toBeVisible());
  expect(within(agents).getByRole("region", { name: "Node.js is needed" })).toBe(panel);
});
