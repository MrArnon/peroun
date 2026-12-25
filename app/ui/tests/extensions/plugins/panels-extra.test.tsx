import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PanelProps } from "../../../src/extensions/ExtensionsView";
import { MarketplacesPanel } from "../../../src/extensions/marketplaces/MarketplacesPanel";
import { PluginsPanel } from "../../../src/extensions/plugins/PluginsPanel";
import { keyed, plural } from "../../../src/extensions/plugins/text";
import { mocks, resetApi } from "../../workspace/helpers";
import {
  available,
  ext,
  type FakeJobs,
  fail,
  fakeJobs,
  handlers,
  list,
  ok,
  plugin,
  resetExtApi,
  toasted,
} from "./helpers";

vi.mock("../../../src/api", async () => (await import("../../workspace/helpers")).createApiMock());
vi.mock("../../../src/extensions/api", async () => (await import("./helpers")).createExtApiMock());

let jobs: FakeJobs;

beforeEach(() => {
  resetApi();
  resetExtApi();
  jobs = fakeJobs();
});

afterEach(cleanup);

const props = (over: Partial<PanelProps> = {}): PanelProps => ({
  folder: "/work/alpha",
  jobs: jobs as unknown as PanelProps["jobs"],
  visible: true,
  onOpenTerminal: vi.fn(),
  ...over,
});

const tick = () => act(async () => {});

test("plural_and_keys", () => {
  expect(plural(1, "plugin", "plugins")).toBe("1 plugin");
  expect(plural(1200, "token", "tokens")).toBe("1,200 tokens");
  expect(keyed(["a", "a", "b"], (s) => s).map((k) => k.key)).toEqual(["a", "a\u00001", "b"]);
});

test("action_failures_toast", async () => {
  handlers.extPlugins = () => ok(list([plugin("alpha"), plugin("beta")]));
  handlers.extPluginAction = (req: { id: string }) =>
    req.id === "alpha@market" ? fail("declined", "No") : fail("failed", "It broke");
  render(<PluginsPanel {...props()} />);

  fireEvent.click(await screen.findByRole("switch", { name: "alpha" }));
  await waitFor(() => expect(toasted(jobs, "Cancelled")).toBe(true));
  fireEvent.click(screen.getByRole("switch", { name: "beta" }));
  await waitFor(() => expect(toasted(jobs, "It broke", "error")).toBe(true));
  expect(screen.queryByText(/Open sessions keep their plugins/)).toBeNull();
});

test("managed_details_have_no_update_or_uninstall", async () => {
  handlers.extPlugins = () =>
    ok(list([plugin("org", { scope: "managed", errors: ["Broken", "Also broken"] })]));
  render(<PluginsPanel {...props()} />);
  fireEvent.click(await screen.findByRole("button", { name: "org" }));
  await screen.findByRole("heading", { name: "org" });
  expect(screen.getByText(/set by your organisation/)).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Update" })).toBeNull();
  expect(screen.queryByRole("button", { name: "Uninstall…" })).toBeNull();
  const problems = screen.getByRole("list", { name: "Problems" });
  expect(within(problems).getAllByRole("listitem")).toHaveLength(2);
});

test("details_close_when_plugin_goes", async () => {
  let plugins = [plugin("alpha")];
  handlers.extPlugins = () => ok(list(plugins));
  render(<PluginsPanel {...props()} />);
  fireEvent.click(await screen.findByRole("button", { name: "alpha" }));
  await screen.findByRole("heading", { name: "alpha" });
  plugins = [];
  act(() => {
    for (const call of ext.onExtChanged.mock.calls) call[0]({ what: "plugins" });
  });
  await waitFor(() => expect(screen.queryByRole("heading", { name: "alpha" })).toBeNull());
  await waitFor(() => expect(screen.getByLabelText("Search plugins")).toHaveFocus());
});

test("folder_change_hides_available", async () => {
  handlers.extPlugins = (_f: string | null, withAvailable: boolean) =>
    ok(list([], withAvailable ? [available("formatter")] : []));
  const view = render(<PluginsPanel {...props()} />);
  fireEvent.click(await screen.findByRole("button", { name: "Show available plugins" }));
  await screen.findByRole("button", { name: "Install formatter" });
  view.rerender(<PluginsPanel {...props({ folder: "/work/beta" })} />);
  expect(await screen.findByRole("button", { name: "Show available plugins" })).toBeVisible();
  expect(screen.queryByRole("button", { name: "Install formatter" })).toBeNull();
});

test("install_menu_keyboard", async () => {
  handlers.extPlugins = (_f: string | null, withAvailable: boolean) =>
    ok(list([], withAvailable ? [available("formatter")] : []));
  render(<PluginsPanel {...props()} />);
  fireEvent.click(await screen.findByRole("button", { name: "Show available plugins" }));
  const button = await screen.findByRole("button", { name: "Install formatter" });
  fireEvent.keyDown(button, { key: "ArrowDown" });
  const menu = await screen.findByRole("menu", { name: "Install formatter" });
  expect(screen.getByRole("menuitem", { name: "For you, everywhere" })).toHaveFocus();
  fireEvent.keyDown(menu, { key: "End" });
  expect(screen.getByRole("menuitem", { name: "For you, in this folder" })).toHaveFocus();
  fireEvent.keyDown(menu, { key: "ArrowDown" });
  fireEvent.keyDown(menu, { key: "ArrowUp" });
  fireEvent.keyDown(menu, { key: "Home" });
  fireEvent.keyDown(menu, { key: "Escape" });
  await waitFor(() => expect(button).toHaveFocus());
  expect(screen.queryByRole("menu")).toBeNull();
  fireEvent.keyDown(button, { key: "ArrowUp" });
  fireEvent.keyDown(await screen.findByRole("menu"), { key: "Enter" });
  await waitFor(() => expect(ext.extPluginAction).toHaveBeenCalledTimes(1));
  expect(ext.extPluginAction.mock.calls[0][0]).toMatchObject({ scope: "local" });
});

test("reload_reports_list_failure", async () => {
  handlers.extPlugins = () => ok(list([plugin("alpha", { enabled: false })]));
  mocks.agentList.mockRejectedValue("No sessions");
  render(<PluginsPanel {...props()} />);
  fireEvent.click(await screen.findByRole("switch", { name: "alpha" }));
  fireEvent.click(await screen.findByRole("button", { name: "Reload open sessions" }));
  await waitFor(() => expect(toasted(jobs, "No sessions", "error")).toBe(true));
  expect(screen.getByRole("button", { name: "Reload open sessions" })).toBeInTheDocument();
});

test("marketplace_list_and_update_errors", async () => {
  handlers.extMarketplaces = () => fail("timeout", "Timed out");
  render(<MarketplacesPanel {...props()} />);
  expect(await screen.findByRole("alert")).toHaveTextContent("Timed out");
  expect(toasted(jobs, "Timed out", "error")).toBe(true);
  expect(screen.queryByRole("button", { name: "Update all" })).toBeNull();

  cleanup();
  handlers.extMarketplaces = () =>
    ok([{ name: "m", source: "owner/repo", kind: "gitHub", plugins: 2 }]);
  handlers.extMarketplaceAction = () => fail("failed", "Update failed");
  const view = render(<MarketplacesPanel {...props({ visible: false })} />);
  await tick();
  expect(ext.extMarketplaces).toHaveBeenCalledTimes(1);
  view.rerender(<MarketplacesPanel {...props()} />);
  fireEvent.click(await screen.findByRole("button", { name: "Update m" }));
  await waitFor(() => expect(toasted(jobs, "Update failed", "error")).toBe(true));
  expect(screen.getByText(/· 2 plugins$/)).toBeInTheDocument();
});
