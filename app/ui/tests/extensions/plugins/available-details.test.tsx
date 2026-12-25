import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import type { PanelProps } from "../../../src/extensions/ExtensionsView";
import { PluginsPanel } from "../../../src/extensions/plugins/PluginsPanel";
import { resetApi } from "../../workspace/helpers";
import {
  type AvailablePlugin,
  available,
  callsOf,
  emitChanged,
  ext,
  type FakeJobs,
  fakeJobs,
  handlers,
  list,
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

const serve = (avail: AvailablePlugin[], installed: Plugin[] = []) => {
  handlers.extPlugins = (_folder: string | null, withAvailable: boolean) =>
    ok(list(installed, withAvailable ? avail : []));
};

const availableList = () => screen.getByRole("list", { name: "Available plugins" });

const showAvailable = async () => {
  fireEvent.click(await screen.findByRole("button", { name: "Show available plugins" }));
  return screen.findByRole("list", { name: "Available plugins" });
};

const openDetails = async (name: string) => {
  fireEvent.click(await within(availableList()).findByRole("button", { name: `${name} details` }));
  return screen.findByRole("heading", { name });
};

const back = () => fireEvent.click(screen.getByRole("button", { name: "Back to plugins" }));

const LONG = `${"Synthetic text ".repeat(39)}end of the text`;

const formatter = (over: Partial<AvailablePlugin> = {}) =>
  available("formatter", {
    id: "formatter@alpha-market",
    marketplace: "alpha-market",
    version: "1.4.0",
    description: LONG,
    cost: { everyTurn: 1200, whenInvoked: 3400 },
    ...over,
  });

const renderWith = async (avail: AvailablePlugin[]) => {
  serve(avail);
  const view = render(<PluginsPanel {...props()} />);
  await showAvailable();
  return view;
};

test("details_show_the_full_text_and_cost", async () => {
  expect(LONG).toHaveLength(600);
  await renderWith([formatter()]);
  await openDetails("formatter");

  expect(screen.getByText("from alpha-market · 1.4.0")).toBeInTheDocument();
  expect(screen.getByText("formatter@alpha-market")).toBeInTheDocument();
  expect(screen.getByText(LONG)).toBeInTheDocument();
  expect(screen.getByText(/about 1,200 tokens every turn/)).toBeInTheDocument();
  expect(screen.getByText(/about 3,400 tokens when used/)).toBeInTheDocument();
  expect(screen.queryByText(/Shown after install/)).toBeNull();
  cleanup();

  await renderWith([formatter({ version: null })]);
  await openDetails("formatter");
  expect(screen.getByText("from alpha-market")).toBeInTheDocument();
  expect(screen.queryByText(/from alpha-market ·/)).toBeNull();
  cleanup();

  await renderWith([formatter({ cost: null })]);
  await openDetails("formatter");
  expect(screen.getByText(/Shown after install/)).toBeInTheDocument();
  expect(screen.queryByText(/tokens every turn/)).toBeNull();
  expect(screen.queryByText(/tokens when used/)).toBeNull();
});

test("details_open_without_a_command", async () => {
  await renderWith([formatter()]);
  await within(availableList()).findByRole("button", { name: "formatter details" });
  await tick();
  const loads = callsOf("extPlugins").length;

  await openDetails("formatter");
  await tick();
  back();
  await screen.findByRole("button", { name: "formatter details" });
  await tick();

  expect(callsOf("extPlugins")).toHaveLength(loads);
  expect(ext.extPluginDetails).not.toHaveBeenCalled();
});

test("install_from_details", async () => {
  let installed = false;
  handlers.extPlugins = (_folder: string | null, withAvailable: boolean) =>
    ok(
      list(
        installed ? [plugin("formatter", { id: "formatter@alpha-market" })] : [],
        withAvailable ? [formatter({ installed })] : [],
      ),
    );
  render(<PluginsPanel {...props()} />);
  await showAvailable();
  await openDetails("formatter");

  fireEvent.click(screen.getByRole("button", { name: "Install formatter" }));
  fireEvent.click(screen.getByRole("menuitem", { name: "For you, everywhere" }));
  await waitFor(() =>
    expect(ext.extPluginAction).toHaveBeenCalledWith(
      expect.objectContaining({ action: "install", id: "formatter@alpha-market", scope: "user" }),
    ),
  );
  await tick();

  installed = true;
  emitChanged("plugins");
  await waitFor(() =>
    expect(screen.queryByRole("button", { name: "Install formatter" })).toBeNull(),
  );
  expect(screen.getByRole("heading", { name: "formatter" })).toBeInTheDocument();
  expect(screen.getByText("Installed")).toBeInTheDocument();
  await waitFor(() => expect(document.activeElement).toHaveTextContent("Installed"));
  expect(document.activeElement).toHaveAttribute("data-installed", "formatter@alpha-market");
  expect(document.activeElement).toHaveAttribute("tabindex", "-1");
});

test("back_returns_to_the_row", async () => {
  const at = (name: string, marketplace: string) =>
    available(name, { id: `${name}@${marketplace}`, marketplace });
  await renderWith([
    at("formatter", "alpha-market"),
    at("linter", "alpha-market"),
    at("forum", "beta-market"),
    at("forge", "alpha-market"),
    at("fortune", "alpha-market"),
    at("fork-tools", "alpha-market"),
  ]);
  await within(availableList()).findByRole("button", { name: "fork-tools details" });

  const searchBox = screen.getByLabelText("Search plugins");
  fireEvent.change(searchBox, { target: { value: "for" } });
  const select = screen.getByRole("combobox", { name: "Marketplace" });
  const option = within(select).getByRole("option", {
    name: /^alpha-market \(\d+\)$/,
  }) as HTMLOptionElement;
  fireEvent.change(select, { target: { value: option.value } });
  expect(await screen.findByRole("heading", { name: "Available · 4" })).toBeInTheDocument();

  let rows: HTMLElement[] = [];
  await waitFor(() => {
    rows = within(availableList()).getAllByRole("button", { name: / details$/ });
    expect(rows).toHaveLength(4);
  });
  const name = ["formatter", "forge", "fortune", "fork-tools"].find(
    (candidate) =>
      within(availableList()).queryByRole("button", { name: `${candidate} details` }) === rows[2],
  );
  if (!name) throw new Error("third row is not a matching plugin");
  fireEvent.click(rows[2]);
  await screen.findByRole("heading", { name });

  back();
  const nameButton = await screen.findByRole("button", { name: `${name} details` });
  expect(screen.getByLabelText("Search plugins")).toHaveValue("for");
  expect(screen.getByRole("combobox", { name: "Marketplace" })).toHaveDisplayValue(
    /^alpha-market \(\d+\)$/,
  );
  expect(screen.getByRole("heading", { name: "Available · 4" })).toBeInTheDocument();
  await waitFor(() => expect(nameButton).toHaveFocus());
});

test("details_text_rendered_inert", async () => {
  const img = "<img src=x onerror=alert(1)>";
  const link = "[a](javascript:x)";
  const { container } = await renderWith([
    formatter({ description: img }),
    available("linker", {
      id: "linker@alpha-market",
      marketplace: "alpha-market",
      description: link,
    }),
  ]);
  await within(availableList()).findByRole("button", { name: "linker details" });

  expect(within(availableList()).getByText(img)).toBeInTheDocument();
  expect(within(availableList()).getByText(link)).toBeInTheDocument();
  expect(availableList().querySelector("img, a")).toBeNull();

  await openDetails("formatter");
  expect(screen.getByText(img)).toBeInTheDocument();
  expect(container.querySelector("img, a")).toBeNull();
  back();

  await openDetails("linker");
  expect(screen.getByText(link)).toBeInTheDocument();
  expect(container.querySelector("img, a")).toBeNull();
});
