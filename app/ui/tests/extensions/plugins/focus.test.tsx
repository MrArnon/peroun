import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PanelProps } from "../../../src/extensions/ExtensionsView";
import { MarketplacesPanel } from "../../../src/extensions/marketplaces/MarketplacesPanel";
import { PluginsPanel } from "../../../src/extensions/plugins/PluginsPanel";
import { resetApi } from "../../workspace/helpers";
import {
  available,
  emitChanged,
  type FakeJobs,
  fakeJobs,
  handlers,
  list,
  type Marketplace,
  ok,
  type Plugin,
  plugin,
  resetExtApi,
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

const uninstall = async (name: string) => {
  fireEvent.click(await screen.findByRole("button", { name: `More actions for ${name}` }));
  fireEvent.click(screen.getByRole("menuitem", { name: "Uninstall…" }));
  fireEvent.click(await screen.findByRole("button", { name: "Uninstall" }));
  await tick();
};

const market = (name: string): Marketplace => ({
  name,
  source: `example/${name}`,
  kind: "gitHub",
  plugins: null,
});

test("install_moves_focus_to_installed", async () => {
  let installed: Plugin[] = [];
  handlers.extPlugins = (_folder: string | null, withAvailable: boolean) =>
    ok(list(installed, withAvailable ? [available("formatter"), available("linter")] : []));
  render(<PluginsPanel {...props()} />);

  fireEvent.click(await screen.findByRole("button", { name: "Show available plugins" }));
  fireEvent.click(await screen.findByRole("button", { name: "Install formatter" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "For you, everywhere" }));
  await tick();
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Install formatter" }));

  installed = [plugin("formatter", { id: "formatter@example-market" })];
  emitChanged("plugins");
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: "Install formatter" })).toBeNull(),
  );
  expect(document.activeElement).toHaveTextContent("Installed");
  expect(document.activeElement).toHaveAttribute("data-installed", "formatter@example-market");
});

test("uninstall_moves_focus_to_next_then_previous_then_heading", async () => {
  let installed = [plugin("alpha"), plugin("beta"), plugin("gamma")];
  handlers.extPlugins = () => ok(list(installed));
  render(<PluginsPanel {...props()} />);

  await uninstall("beta");
  expect(document.activeElement).toBe(
    screen.getByRole("button", { name: "More actions for beta" }),
  );
  installed = [plugin("alpha"), plugin("gamma")];
  emitChanged("plugins");
  await waitFor(() => expect(screen.queryByRole("button", { name: "beta" })).toBeNull());
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "gamma" }));

  await uninstall("gamma");
  installed = [plugin("alpha")];
  emitChanged("plugins");
  await waitFor(() => expect(screen.queryByRole("button", { name: "gamma" })).toBeNull());
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "alpha" }));

  await uninstall("alpha");
  installed = [];
  emitChanged("plugins");
  await waitFor(() => expect(screen.queryByRole("button", { name: "alpha" })).toBeNull());
  expect(document.activeElement).toBe(screen.getByRole("heading", { name: "Installed · 0" }));
});

test("uninstall_leaves_focus_the_user_moved", async () => {
  let installed = [plugin("alpha"), plugin("beta")];
  handlers.extPlugins = () => ok(list(installed));
  render(<PluginsPanel {...props()} />);

  await uninstall("alpha");
  const search = screen.getByRole("searchbox", { name: "Search plugins" });
  act(() => search.focus());
  installed = [plugin("beta")];
  emitChanged("plugins");
  await waitFor(() => expect(screen.queryByRole("button", { name: "alpha" })).toBeNull());
  expect(document.activeElement).toBe(search);
});

test("marketplace_remove_moves_focus_to_a_neighbour", async () => {
  let markets = [market("tools"), market("extra")];
  handlers.extMarketplaces = () => ok(markets);
  render(<MarketplacesPanel {...props()} />);

  const remove = async (name: string) => {
    fireEvent.click(await screen.findByRole("button", { name: `More actions for ${name}` }));
    fireEvent.click(screen.getByRole("menuitem", { name: "Remove…" }));
    await tick();
  };

  await remove("tools");
  markets = [market("extra")];
  emitChanged("marketplaces");
  await waitFor(() => expect(screen.queryByRole("button", { name: "Update tools" })).toBeNull());
  expect(document.activeElement).toBe(screen.getByRole("button", { name: "Update extra" }));

  await remove("extra");
  markets = [];
  emitChanged("marketplaces");
  await waitFor(() => expect(screen.queryByRole("button", { name: "Update extra" })).toBeNull());
  expect(document.activeElement).toBe(screen.getByRole("heading", { name: "Marketplaces · 0" }));
});
