import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PanelProps } from "../../../src/extensions/ExtensionsView";
import { MarketplacesPanel } from "../../../src/extensions/marketplaces/MarketplacesPanel";
import { PluginsPanel } from "../../../src/extensions/plugins/PluginsPanel";
import { resetApi } from "../../workspace/helpers";
import {
  available,
  deferred,
  ext,
  type FakeJobs,
  fakeJobs,
  handlers,
  isDisabled,
  list,
  ok,
  plugin,
  resetExtApi,
  rowOf,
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

// Holds every job that started the named wrapper until the gate opens.
const hold = (wrapper: string) => {
  const gate = deferred<void>();
  const base = jobs.run.getMockImplementation();
  if (!base) throw new Error("no run implementation");
  jobs.run.mockImplementation(async (start) => {
    const before = ext[wrapper].mock.calls.length;
    const o = await base(start);
    if (ext[wrapper].mock.calls.length > before) await gate.promise;
    return o;
  });
  return gate;
};

const status = () =>
  screen.getAllByRole("status").find((el) => el.classList.contains("plg-status")) as HTMLElement;

test("plugin_update_shows_progress_and_runs_once", async () => {
  handlers.extPlugins = () => ok(list([plugin("alpha")]));
  const gate = hold("extPluginAction");
  render(<PluginsPanel {...props()} />);

  fireEvent.click(await screen.findByRole("button", { name: "More actions for alpha" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Update" }));
  await waitFor(() => expect(ext.extPluginAction).toHaveBeenCalledTimes(1));

  const row = rowOf("alpha");
  expect(row).not.toHaveAttribute("aria-busy");
  expect(within(row).getByText("Updating…")).toBeInTheDocument();
  expect(status()).toHaveTextContent("Updating alpha…");
  const toggle = screen.getByRole("switch", { name: "alpha" });
  expect(toggle).not.toHaveAttribute("aria-busy");
  expect(isDisabled(toggle)).toBe(true);
  fireEvent.click(toggle);

  fireEvent.click(screen.getByRole("button", { name: "More actions for alpha" }));
  const again = screen.getByRole("menuitem", { name: "Updating…" });
  expect(isDisabled(again)).toBe(true);
  fireEvent.click(again);
  fireEvent.keyDown(again, { key: "Escape" });
  await tick();
  expect(ext.extPluginAction).toHaveBeenCalledTimes(1);

  await act(async () => gate.resolve());
  await waitFor(() => expect(within(rowOf("alpha")).queryByText("Updating…")).toBeNull());
  expect(status()).toHaveTextContent("");
  expect(isDisabled(screen.getByRole("switch", { name: "alpha" }))).toBe(false);
  fireEvent.click(screen.getByRole("button", { name: "More actions for alpha" }));
  expect(isDisabled(screen.getByRole("menuitem", { name: "Update" }))).toBe(false);
});

test("install_shows_progress_and_runs_once", async () => {
  handlers.extPlugins = (_folder: string | null, withAvailable: boolean) =>
    ok(list([], withAvailable ? [available("formatter")] : []));
  const gate = hold("extPluginAction");
  render(<PluginsPanel {...props()} />);

  fireEvent.click(await screen.findByRole("button", { name: "Show available plugins" }));
  fireEvent.click(await screen.findByRole("button", { name: "Install formatter" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "For you, everywhere" }));
  await waitFor(() => expect(ext.extPluginAction).toHaveBeenCalledTimes(1));

  const button = screen.getByRole("button", { name: "Installing formatter…" });
  expect(button).toHaveAttribute("aria-busy", "true");
  expect(isDisabled(button)).toBe(true);
  expect(status()).toHaveTextContent("Installing formatter…");
  fireEvent.click(button);
  fireEvent.keyDown(button, { key: "Enter" });
  expect(screen.queryByRole("menu")).toBeNull();
  await tick();
  expect(ext.extPluginAction).toHaveBeenCalledTimes(1);

  await act(async () => gate.resolve());
  expect(await screen.findByRole("button", { name: "Install formatter" })).not.toHaveAttribute(
    "aria-busy",
  );
});

test("details_update_shows_progress_and_runs_once", async () => {
  handlers.extPlugins = () => ok(list([plugin("alpha")]));
  const gate = hold("extPluginAction");
  render(<PluginsPanel {...props()} />);

  fireEvent.click(await screen.findByRole("button", { name: "alpha" }));
  fireEvent.click(await screen.findByRole("button", { name: "Update" }));
  await waitFor(() => expect(ext.extPluginAction).toHaveBeenCalledTimes(1));
  const busy = screen.getByRole("button", { name: "Updating…" });
  expect(busy).toHaveAttribute("aria-busy", "true");
  expect(isDisabled(busy)).toBe(true);
  expect(isDisabled(screen.getByRole("button", { name: "Uninstall…" }))).toBe(true);
  fireEvent.click(busy);
  fireEvent.click(screen.getByRole("button", { name: "Uninstall…" }));
  await tick();
  expect(ext.extPluginAction).toHaveBeenCalledTimes(1);
  expect(screen.queryByRole("dialog")).toBeNull();

  await act(async () => gate.resolve());
  expect(await screen.findByRole("button", { name: "Update" })).not.toHaveAttribute("aria-busy");
});

test("marketplace_actions_show_progress_and_run_once", async () => {
  handlers.extMarketplaces = () =>
    ok([{ name: "tools", source: "example/tools", kind: "gitHub", plugins: 2 }]);
  const gate = hold("extMarketplaceAction");
  render(<MarketplacesPanel {...props()} />);

  fireEvent.click(await screen.findByRole("button", { name: "Update tools" }));
  await waitFor(() => expect(ext.extMarketplaceAction).toHaveBeenCalledTimes(1));
  const updating = screen.getByRole("button", { name: "Updating tools…" });
  expect(updating).toHaveAttribute("aria-busy", "true");
  expect(isDisabled(updating)).toBe(true);
  expect(status()).toHaveTextContent("Updating tools…");
  fireEvent.click(updating);
  fireEvent.click(screen.getByRole("button", { name: "More actions for tools" }));
  const remove = screen.getByRole("menuitem", { name: "Remove…" });
  expect(isDisabled(remove)).toBe(true);
  fireEvent.click(remove);

  fireEvent.click(screen.getByRole("button", { name: "Update all" }));
  const all = screen.getByRole("button", { name: "Updating all…" });
  expect(all).toHaveAttribute("aria-busy", "true");
  fireEvent.click(all);
  await tick();
  expect(ext.extMarketplaceAction).toHaveBeenCalledTimes(2);
  expect(status()).toHaveTextContent("Updating all marketplaces…");

  await act(async () => gate.resolve());
  expect(await screen.findByRole("button", { name: "Update tools" })).not.toHaveAttribute(
    "aria-busy",
  );
  expect(screen.getByRole("button", { name: "Update all" })).not.toHaveAttribute("aria-busy");
});

test("marketplace_remove_shows_progress", async () => {
  handlers.extMarketplaces = () =>
    ok([{ name: "tools", source: "example/tools", kind: "gitHub", plugins: 2 }]);
  const gate = hold("extMarketplaceAction");
  render(<MarketplacesPanel {...props()} />);

  fireEvent.click(await screen.findByRole("button", { name: "More actions for tools" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Remove…" }));
  await waitFor(() => expect(ext.extMarketplaceAction).toHaveBeenCalledTimes(1));
  expect(status()).toHaveTextContent("Removing tools…");
  fireEvent.click(screen.getByRole("button", { name: "More actions for tools" }));
  const removing = screen.getByRole("menuitem", { name: "Removing…" });
  expect(isDisabled(removing)).toBe(true);
  fireEvent.click(removing);
  expect(isDisabled(screen.getByRole("button", { name: "Update tools" }))).toBe(true);
  fireEvent.click(screen.getByRole("button", { name: "Update tools" }));
  await tick();
  expect(ext.extMarketplaceAction).toHaveBeenCalledTimes(1);
  await act(async () => gate.resolve());
});

test("running_toggle_is_the_only_busy_control", async () => {
  handlers.extPlugins = () => ok(list([plugin("alpha")]));
  const gate = hold("extPluginAction");
  render(<PluginsPanel {...props()} />);

  const toggle = await screen.findByRole("switch", { name: "alpha" });
  act(() => toggle.focus());
  fireEvent.click(toggle);
  await waitFor(() => expect(ext.extPluginAction).toHaveBeenCalledTimes(1));
  expect(toggle).toHaveAttribute("aria-busy", "true");
  expect(isDisabled(toggle)).toBe(true);
  expect(document.activeElement).toBe(toggle);
  expect(rowOf("alpha")).not.toHaveAttribute("aria-busy");
  fireEvent.click(toggle);
  await tick();
  expect(ext.extPluginAction).toHaveBeenCalledTimes(1);
  await act(async () => gate.resolve());
  await waitFor(() => expect(toggle).not.toHaveAttribute("aria-busy"));
});
