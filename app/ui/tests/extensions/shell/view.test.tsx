import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import ExtensionsView from "../../../src/extensions/ExtensionsView";
import {
  extMocks,
  lastPanelProps,
  panelMounted,
  resetExtApi,
  resetPanels,
  type Section,
} from "./helpers";

vi.mock("../../../src/extensions/api", async () => (await import("./helpers")).createExtApiMock());
vi.mock("../../../src/extensions/plugins/PluginsPanel", async () =>
  (await import("./helpers")).panelMock("PluginsPanel", "plugins"),
);
vi.mock("../../../src/extensions/mcp/McpPanel", async () =>
  (await import("./helpers")).panelMock("McpPanel", "mcp"),
);
vi.mock("../../../src/extensions/marketplaces/MarketplacesPanel", async () =>
  (await import("./helpers")).panelMock("MarketplacesPanel", "marketplaces"),
);

const ALPHA = "/work/alpha";
const BETA = "/home/someone/projects/beta";
const BRANDS = /claude|anthropic/i;

beforeEach(() => {
  resetExtApi();
  resetPanels();
  extMocks.extFolders.mockResolvedValue([ALPHA, BETA]);
});

afterEach(cleanup);

const renderView = async () => {
  const onOpenTerminal = vi.fn();
  const onLiveStatus = vi.fn();
  const view = render(
    <ExtensionsView onOpenTerminal={onOpenTerminal} onLiveStatus={onLiveStatus} />,
  );
  await screen.findByRole("option", { name: "alpha" });
  return { ...view, onOpenTerminal, onLiveStatus };
};

const sections = () => screen.getByRole("tablist", { name: "Plugins and MCP sections" });
const tab = (name: string) => within(sections()).getByRole("tab", { name });

const onlyVisible = (section: Section) => {
  const all: Section[] = ["plugins", "mcp", "marketplaces"];
  expect(lastPanelProps(section)?.visible, section).toBe(true);
  for (const other of all.filter((s) => s !== section)) {
    if (panelMounted[other]) expect(lastPanelProps(other)?.visible, other).toBe(false);
  }
};

test("folder_selector_lists_known_folders", async () => {
  const { container } = await renderView();
  expect(extMocks.extFolders).toHaveBeenCalled();
  const select = screen.getByRole("combobox", { name: "Folder" }) as HTMLSelectElement;
  const options = within(select).getAllByRole("option") as HTMLOptionElement[];
  expect(options.map((o) => o.textContent)).toEqual(["Everywhere", "alpha", "beta"]);
  const alpha = within(select).getByRole("option", { name: "alpha" }) as HTMLOptionElement;
  const beta = within(select).getByRole("option", { name: "beta" }) as HTMLOptionElement;
  expect(alpha).toHaveAttribute("title", ALPHA);
  expect(beta).toHaveAttribute("title", BETA);
  expect(options[0].selected).toBe(true);

  expect(lastPanelProps("plugins")?.folder).toBeNull();
  onlyVisible("plugins");

  act(() => {
    fireEvent.change(select, { target: { value: beta.value } });
  });
  expect(lastPanelProps("plugins")?.folder).toBe(BETA);
  onlyVisible("plugins");

  act(() => {
    fireEvent.change(select, { target: { value: alpha.value } });
  });
  expect(lastPanelProps("plugins")?.folder).toBe(ALPHA);

  fireEvent.click(tab("MCP servers"));
  expect(lastPanelProps("mcp")?.folder).toBe(ALPHA);
  expect(typeof lastPanelProps("mcp")?.onLiveStatus).toBe("function");
  onlyVisible("mcp");

  act(() => {
    fireEvent.change(select, { target: { value: options[0].value } });
  });
  expect(lastPanelProps("mcp")?.folder).toBeNull();

  expect(container.textContent ?? "").not.toMatch(BRANDS);
  for (const el of container.querySelectorAll("[aria-label],[title]")) {
    expect(el.getAttribute("aria-label") ?? "").not.toMatch(BRANDS);
    expect(el.getAttribute("title") ?? "").not.toMatch(BRANDS);
  }
});

test("tabs_follow_aria_pattern", async () => {
  await renderView();
  const tabs = within(sections()).getAllByRole("tab");
  const [plugins, mcp, marketplaces] = [tab("Plugins"), tab("MCP servers"), tab("Marketplaces")];
  expect(tabs).toEqual([plugins, mcp, marketplaces]);
  const selected = () => tabs.map((t) => t.getAttribute("aria-selected"));

  expect(selected()).toEqual(["true", "false", "false"]);
  expect(screen.getAllByRole("tabpanel")).toHaveLength(1);
  expect(screen.getByRole("tabpanel", { name: "Plugins" })).toHaveTextContent("plugins panel");
  onlyVisible("plugins");

  act(() => plugins.focus());
  fireEvent.keyDown(plugins, { key: "ArrowRight" });
  expect(selected()).toEqual(["false", "true", "false"]);
  expect(document.activeElement).toBe(mcp);
  expect(screen.getByRole("tabpanel", { name: "MCP servers" })).toHaveTextContent("mcp panel");
  expect(screen.getAllByRole("tabpanel")).toHaveLength(1);
  onlyVisible("mcp");

  fireEvent.keyDown(mcp, { key: "ArrowRight" });
  expect(selected()).toEqual(["false", "false", "true"]);
  expect(document.activeElement).toBe(marketplaces);
  onlyVisible("marketplaces");

  fireEvent.keyDown(marketplaces, { key: "ArrowRight" });
  expect(selected()).toEqual(["true", "false", "false"]);
  expect(document.activeElement).toBe(plugins);
  onlyVisible("plugins");

  fireEvent.keyDown(plugins, { key: "End" });
  expect(selected()).toEqual(["false", "false", "true"]);
  expect(document.activeElement).toBe(marketplaces);

  fireEvent.keyDown(marketplaces, { key: "ArrowLeft" });
  expect(selected()).toEqual(["false", "true", "false"]);
  expect(document.activeElement).toBe(mcp);

  fireEvent.keyDown(mcp, { key: "Home" });
  expect(selected()).toEqual(["true", "false", "false"]);
  expect(document.activeElement).toBe(plugins);
  expect(screen.getByRole("tabpanel", { name: "Plugins" })).toBeInTheDocument();
  expect(screen.queryByRole("tabpanel", { name: "Marketplaces" })).not.toBeInTheDocument();
  onlyVisible("plugins");

  fireEvent.click(marketplaces);
  expect(selected()).toEqual(["false", "false", "true"]);
  expect(screen.getByRole("tabpanel", { name: "Marketplaces" })).toHaveTextContent(
    "marketplaces panel",
  );
  onlyVisible("marketplaces");
});
