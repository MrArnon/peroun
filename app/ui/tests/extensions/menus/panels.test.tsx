import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PanelProps } from "../../../src/extensions/ExtensionsView";
import { MarketplacesPanel } from "../../../src/extensions/marketplaces/MarketplacesPanel";
import { PluginsPanel } from "../../../src/extensions/plugins/PluginsPanel";
import { resetApi } from "../../workspace/helpers";
import {
  freshFolder,
  jobResults,
  listResult,
  ext as mcpExt,
  resetExtApi as resetMcpApi,
  server,
} from "../mcp/mocks";
import { checkNow, rowOf as mcpRowOf, openMenu, renderPanel } from "../mcp/render";
import {
  fakeJobs,
  handlers,
  list,
  ok,
  plugin,
  ext as pluginExt,
  resetExtApi as resetPluginApi,
} from "../plugins/helpers";

// One file drives panels whose tests mock the same module with different fakes.
const route = vi.hoisted(() => ({ panel: "plugins" as "plugins" | "mcp" }));

vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => {
  const plugins = await import("../plugins/helpers");
  const mcp = await import("../mcp/mocks");
  plugins.createExtApiMock();
  mcp.createExtApiMock();
  return new Proxy(
    {},
    {
      get: (_t, name: string) => {
        if (name === "then" || name === "__esModule") return undefined;
        return (...args: unknown[]) =>
          (route.panel === "mcp" ? mcp.ext : plugins.ext)[name]?.(...args);
      },
      has: (_t, name: string) => name in (route.panel === "mcp" ? mcp.ext : plugins.ext),
    },
  );
});

beforeEach(() => {
  resetApi();
  resetPluginApi();
  resetMcpApi();
  route.panel = "plugins";
});

afterEach(cleanup);

const rowAround = (button: HTMLElement, text: string) => {
  const li = button.closest("li");
  if (li) return li as HTMLElement;
  let node: HTMLElement = button;
  while (node.parentElement && !(node.textContent ?? "").includes(text)) node = node.parentElement;
  return node;
};

const expectMenuOutside = (row: HTMLElement, root: HTMLElement) => {
  const menu = screen.getByRole("menu");
  expect(row.contains(menu)).toBe(false);
  expect(root.contains(menu)).toBe(false);
  expect(menu.parentElement).toHaveClass("ext-menu-layer");
  return menu;
};

const lastCall = (mock: { mock: { calls: unknown[][] } }) =>
  mock.mock.calls[mock.mock.calls.length - 1];

test("every_panel_menu_leaves_its_row", async () => {
  const jobs = fakeJobs();
  const props = (folder: string | null): PanelProps => ({
    folder,
    jobs: jobs as unknown as PanelProps["jobs"],
    visible: true,
    onOpenTerminal: vi.fn(),
  });

  handlers.extPlugins = () => ok(list([plugin("alpha")]));
  let view = render(<PluginsPanel {...props("/work/alpha")} />);
  let button = await screen.findByRole("button", { name: "More actions for alpha" });
  let row = rowAround(button, "alpha");
  fireEvent.click(button);
  expectMenuOutside(row, view.container);
  fireEvent.click(screen.getByRole("menuitem", { name: "Uninstall…" }));
  const dialog = await screen.findByRole("dialog", { name: "Uninstall alpha?" });
  fireEvent.click(within(dialog).getByRole("button", { name: "Uninstall" }));
  await waitFor(() => expect(pluginExt.extPluginAction).toHaveBeenCalledTimes(1));
  expect(lastCall(pluginExt.extPluginAction)[0]).toEqual({
    action: "uninstall",
    id: "alpha@market",
    scope: "user",
    folder: "/work/alpha",
  });
  cleanup();

  handlers.extMarketplaces = () =>
    ok([{ name: "example-market", source: "owner/repo", kind: "gitHub", plugins: 3 }]);
  view = render(<MarketplacesPanel {...props(null)} />);
  button = await screen.findByRole("button", { name: "More actions for example-market" });
  row = rowAround(button, "example-market");
  fireEvent.click(button);
  expectMenuOutside(row, view.container);
  fireEvent.click(screen.getByRole("menuitem", { name: "Remove…" }));
  await waitFor(() => expect(pluginExt.extMarketplaceAction).toHaveBeenCalledTimes(1));
  expect(lastCall(pluginExt.extMarketplaceAction)[0]).toEqual({
    action: "remove",
    name: "example-market",
  });
  cleanup();

  route.panel = "mcp";
  const folder = freshFolder("menus");
  jobResults.set(
    "job-list",
    listResult([server("srv-row", "connected", { scope: null, inKeychain: true })]),
  );
  const panel = renderPanel({ folder });
  await checkNow("srv-row");
  row = mcpRowOf("srv-row");
  const menu = await openMenu("srv-row");
  expect(menu).toBe(expectMenuOutside(row, panel.container));
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Remove…" }));
  const confirm = await screen.findByRole("alertdialog", { name: "Remove srv-row?" });
  fireEvent.click(within(confirm).getByRole("button", { name: "Remove" }));
  await waitFor(() =>
    expect(mcpExt.extMcpRemove).toHaveBeenCalledWith("srv-row", null, folder, true),
  );
});
