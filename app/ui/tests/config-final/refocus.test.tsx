import { cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { hook, overview } from "../config-view/fixtures";
import { configMocks, resetConfigApi } from "../config-view/mocks";
import { openTab, renderView, waitRead } from "../config-view/render";
import { resetApi } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/config/configApi", async () =>
  (await import("../config-view/mocks")).createConfigApiMock(),
);
vi.mock("react-virtuoso", async () => (await import("../helpers/virtuoso")).mockVirtuoso());

const PREVIEW = {
  previewId: "fake-preview-1",
  label: "settings.json",
  path: "/home/fake/.agent/settings.json",
  diff: { hunks: [], binary: false, tooLarge: false },
  problems: [],
  warnings: [],
  commands: [],
  reach: { sessions: 0, restart: 0, categories: [] },
};

beforeEach(() => {
  resetApi();
  resetConfigApi();
  localStorage.clear();
});
afterEach(cleanup);

test("a hook turned off keeps focus on its switch though its row is new", async () => {
  configMocks.configOverview.mockResolvedValue(
    overview({ hooks: [hook("cfg-1/hooks.Stop.0", "user", "Stop", "fake-stop-hook")] }),
  );
  configMocks.configHookSetOn = vi.fn().mockResolvedValue(PREVIEW);
  configMocks.configSave = vi.fn().mockResolvedValue({ kind: "saved", itemId: "cfg-1" });
  await renderView();
  await waitRead();
  const panel = await openTab("Hooks");
  const name = "Hook runs: User Stop every";
  const toggle = within(panel).getByRole("switch", { name });
  toggle.focus();
  fireEvent.click(toggle);

  configMocks.configOverview.mockResolvedValue(
    overview({
      hooks: [hook("cfg-1/off-0123456789abcdef", "user", "Stop", "fake-stop-hook", { on: false })],
    }),
  );
  const dialog = await screen.findByRole("dialog", { name: /^Review changes to/ });
  fireEvent.click(await within(dialog).findByRole("button", { name: "Save" }));
  await waitRead(2);
  await waitFor(() => {
    const now = screen.getByRole("switch", { name });
    expect(now).toHaveAttribute("aria-checked", "false");
    expect(document.activeElement).toBe(now);
  });
});
