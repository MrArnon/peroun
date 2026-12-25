import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PanelProps } from "../../../src/extensions/ExtensionsView";
import { PluginsPanel } from "../../../src/extensions/plugins/PluginsPanel";
import { resetApi } from "../../workspace/helpers";
import {
  type AvailablePlugin,
  available,
  callsOf,
  ext,
  type FakeJobs,
  fakeJobs,
  handlers,
  list,
  ok,
  type Plugin,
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

const serve = (avail: AvailablePlugin[], installed: Plugin[] = []) => {
  handlers.extPlugins = (_folder: string | null, withAvailable: boolean) =>
    ok(list(installed, withAvailable ? avail : []));
};

const showAvailable = async () => {
  fireEvent.click(await screen.findByRole("button", { name: "Show available plugins" }));
  return screen.findByRole("list", { name: "Available plugins" });
};

const availableList = () => screen.getByRole("list", { name: "Available plugins" });

const detailButtons = () => within(availableList()).queryAllByRole("button", { name: / details$/ });

const marketSelect = () => screen.getByRole("combobox", { name: "Marketplace" });

const choose = (label: string | RegExp) => {
  const select = marketSelect();
  const option = within(select).getByRole("option", { name: label }) as HTMLOptionElement;
  fireEvent.change(select, { target: { value: option.value } });
};

const search = (value: string) =>
  fireEvent.change(screen.getByLabelText("Search plugins"), { target: { value } });

// A native button turns Enter into a click; jsdom does not, so this does it for the browser.
const pressEnter = (el: HTMLElement) => {
  act(() => el.focus());
  fireEvent.keyDown(el, { key: "Enter", code: "Enter" });
  if (el.isConnected) fireEvent.click(el);
  if (el.isConnected) fireEvent.keyUp(el, { key: "Enter", code: "Enter" });
};

const noDetails = () => {
  expect(screen.queryByRole("button", { name: "Back to plugins" })).toBeNull();
  expect(screen.queryByRole("heading", { name: "formatter" })).toBeNull();
};

const FORMATTER = available("formatter", {
  id: "formatter@alpha-market",
  marketplace: "alpha-market",
  description: "Formats files after each edit",
});

test("available_row_is_compact", async () => {
  serve([FORMATTER]);
  render(<PluginsPanel {...props()} />);
  await showAvailable();

  const nameButton = await within(availableList()).findByRole("button", {
    name: "formatter details",
  });
  const row = rowOf("formatter details");
  expect(availableList().contains(row)).toBe(true);
  expect(within(row).getByText("from alpha-market")).toBeInTheDocument();
  const description = within(row).getByText("Formats files after each edit");
  expect(description.closest(".plg-clamp")).not.toBeNull();
  const install = within(row).getByRole("button", { name: "Install formatter" });

  const line = nameButton.closest(".plg-avail-line");
  expect(line).not.toBeNull();
  expect(line?.contains(install)).toBe(true);
  expect(row.contains(line)).toBe(true);
});

test("thousands_of_rows_render_a_window", async () => {
  const markets = ["market-a", "market-b", "market-c"];
  const many = Array.from({ length: 5000 }, (_, i) => {
    const name = `plugin-${String(i + 1).padStart(4, "0")}`;
    const marketplace = markets[i % markets.length];
    return available(name, { id: `${name}@${marketplace}`, marketplace, description: "Synthetic" });
  });
  serve(many);
  render(<PluginsPanel {...props()} />);
  await showAvailable();

  expect(await screen.findByRole("heading", { name: "Available · 5,000" })).toBeInTheDocument();
  const rows = availableList().querySelectorAll("li").length;
  expect(rows).toBeGreaterThan(0);
  expect(rows).toBeLessThan(100);

  search("plugin-4999");
  expect(await screen.findByRole("heading", { name: "Available · 1" })).toBeInTheDocument();
  await waitFor(() => expect(detailButtons()).toHaveLength(1));
  expect(detailButtons()[0]).toHaveAccessibleName("plugin-4999 details");
  expect(availableList().querySelectorAll("li")).toHaveLength(1);
});

test("search_matches_name_id_marketplace_and_description", async () => {
  serve(
    [
      available("Zetaform", {
        id: "first@one-market",
        marketplace: "one-market",
        description: "Formats code",
      }),
      available("bravo", {
        id: "bravo-zeta@one-market",
        marketplace: "one-market",
        description: "Formats code",
      }),
      available("charlie", {
        id: "charlie@zeta-market",
        marketplace: "zeta-market",
        description: "Formats code",
      }),
      available("delta", {
        id: "delta@one-market",
        marketplace: "one-market",
        description: "Adds zeta helpers",
      }),
      available("echo", {
        id: "echo@one-market",
        marketplace: "one-market",
        description: "Formats code",
      }),
    ],
    [
      plugin("india", { id: "india@zeta-tools", marketplace: "zeta-tools" }),
      plugin("juliet", { id: "juliet@plain-tools", marketplace: "plain-tools" }),
    ],
  );
  render(<PluginsPanel {...props()} />);
  await showAvailable();
  await within(availableList()).findByRole("button", { name: "echo details" });

  search("ZETA");
  await waitFor(() => expect(screen.queryByRole("button", { name: "echo details" })).toBeNull());
  for (const name of ["Zetaform", "bravo", "charlie", "delta"]) {
    expect(
      within(availableList()).getByRole("button", { name: `${name} details` }),
    ).toBeInTheDocument();
  }
  const installed = screen.getByRole("list", { name: "Installed plugins" });
  expect(within(installed).getByRole("button", { name: "india" })).toBeInTheDocument();
  expect(within(installed).queryByRole("button", { name: "juliet" })).toBeNull();
});

test("marketplace_filter_narrows_the_list", async () => {
  serve([
    available("one", { id: "one@beta-market", marketplace: "beta-market" }),
    available("two", { id: "two@beta-market", marketplace: "beta-market" }),
    available("three", { id: "three@alpha-market", marketplace: "alpha-market" }),
  ]);
  render(<PluginsPanel {...props()} />);
  await showAvailable();
  await within(availableList()).findByRole("button", { name: "three details" });
  await tick();
  const loads = callsOf("extPlugins").length;

  const options = within(marketSelect())
    .getAllByRole("option")
    .map((option) => option.textContent);
  expect(options).toEqual(["All marketplaces", "alpha-market (1)", "beta-market (2)"]);

  choose("beta-market (2)");
  expect(await screen.findByRole("heading", { name: "Available · 2" })).toBeInTheDocument();
  await waitFor(() => expect(detailButtons()).toHaveLength(2));
  expect(screen.queryByRole("button", { name: "three details" })).toBeNull();

  search("two");
  await waitFor(() => expect(detailButtons()).toHaveLength(1));
  expect(detailButtons()[0]).toHaveAccessibleName("two details");
  expect(await screen.findByRole("heading", { name: "Available · 1" })).toBeInTheDocument();

  search("");
  choose("All marketplaces");
  await waitFor(() => expect(detailButtons()).toHaveLength(3));
  expect(await screen.findByRole("heading", { name: "Available · 3" })).toBeInTheDocument();

  await tick();
  expect(callsOf("extPlugins")).toHaveLength(loads);
  expect(callsOf("extPlugins").filter(([, withAvailable]) => withAvailable)).toHaveLength(1);
});

test("filter_resets_when_its_marketplace_is_gone", async () => {
  serve([
    available("one", { id: "one@beta-market", marketplace: "beta-market" }),
    available("three", { id: "three@alpha-market", marketplace: "alpha-market" }),
  ]);
  render(<PluginsPanel {...props()} />);
  await showAvailable();
  await within(availableList()).findByRole("button", { name: "three details" });

  choose("beta-market (1)");
  await waitFor(() => expect(detailButtons()).toHaveLength(1));
  expect(marketSelect()).toHaveDisplayValue("beta-market (1)");

  serve([
    available("three", { id: "three@alpha-market", marketplace: "alpha-market" }),
    available("four", { id: "four@alpha-market", marketplace: "alpha-market" }),
  ]);
  fireEvent.click(screen.getByRole("button", { name: "Refresh available plugins" }));
  await waitFor(() => expect(marketSelect()).toHaveDisplayValue("All marketplaces"));
  await waitFor(() => expect(detailButtons()).toHaveLength(2));
  expect(screen.getByRole("button", { name: "three details" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "four details" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "one details" })).toBeNull();
});

test("row_or_name_opens_details", async () => {
  serve([FORMATTER]);
  render(<PluginsPanel {...props()} />);
  await showAvailable();
  await within(availableList()).findByRole("button", { name: "formatter details" });

  fireEvent.click(within(rowOf("formatter details")).getByText("Formats files after each edit"));
  expect(await screen.findByRole("region", { name: "formatter" })).toBeInTheDocument();

  fireEvent.click(screen.getByRole("button", { name: "Back to plugins" }));
  const nameButton = await screen.findByRole("button", { name: "formatter details" });
  expect(screen.queryByRole("region", { name: "formatter" })).toBeNull();

  pressEnter(nameButton);
  expect(await screen.findByRole("region", { name: "formatter" })).toBeInTheDocument();
});

test("clicks_on_install_or_its_menu_do_not_open_details", async () => {
  serve([
    FORMATTER,
    available("linter", {
      id: "linter@alpha-market",
      marketplace: "alpha-market",
      installed: true,
    }),
  ]);
  render(<PluginsPanel {...props()} />);
  await showAvailable();
  await within(availableList()).findByRole("button", { name: "formatter details" });

  fireEvent.click(screen.getByRole("button", { name: "Install formatter" }));
  expect(screen.getByRole("menu", { name: "Install formatter" })).toBeInTheDocument();
  await tick();
  noDetails();

  fireEvent.click(screen.getByRole("menuitem", { name: "For you, everywhere" }));
  await waitFor(() =>
    expect(ext.extPluginAction).toHaveBeenCalledWith(
      expect.objectContaining({ action: "install", id: "formatter@alpha-market", scope: "user" }),
    ),
  );
  await tick();
  noDetails();

  fireEvent.click(within(rowOf("linter details")).getByText("Installed"));
  await tick();
  expect(screen.queryByRole("button", { name: "Back to plugins" })).toBeNull();
  expect(screen.queryByRole("heading", { name: "linter" })).toBeNull();
});

test("one_scroll_area", async () => {
  serve([FORMATTER]);
  render(<PluginsPanel {...props()} />);
  const listEl = await showAvailable();

  const root = listEl.closest(".plg-scroll") as HTMLElement | null;
  expect(root).not.toBeNull();
  expect(root?.style.height).toBe("");
  expect(root?.style.maxHeight).toBe("");
  expect(listEl.closest(".plg-panel")).not.toBeNull();
});
