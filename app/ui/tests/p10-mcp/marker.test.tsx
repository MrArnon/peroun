import { act, cleanup, fireEvent, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as watch from "../../src/workspace/mcpWatch";
import { lastPanelProps, resetExtApi, resetPanels } from "../extensions/shell/helpers";
import { installMatchMedia, tauri } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";
import {
  activity,
  closed,
  expectMarker,
  marker,
  markerName,
  mcpTab,
  ready,
  renderApp,
  sections,
  selectedTab,
  sidebar,
  tabs,
} from "./app";
import { answerAfterReconnect, readyRows, SERVER } from "./harness";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
vi.mock("../../src/extensions/api", async () =>
  (await import("../extensions/shell/helpers")).createExtApiMock(),
);
vi.mock("../../src/extensions/plugins/PluginsPanel", async () =>
  (await import("../extensions/shell/helpers")).panelMock("PluginsPanel", "plugins"),
);
vi.mock("../../src/extensions/mcp/McpPanel", async () =>
  (await import("../extensions/shell/helpers")).panelMock("McpPanel", "mcp"),
);
vi.mock("../../src/extensions/marketplaces/MarketplacesPanel", async () =>
  (await import("../extensions/shell/helpers")).panelMock("MarketplacesPanel", "marketplaces"),
);
vi.mock("../../src/workspace/mcpRecheck", () => ({
  startRecheck: () => ({ recheckAll: () => {}, stop: () => {} }),
}));

const ALPHA = "/work/alpha";
const BETA = "/work/beta";
const keys = ["k1", "k2", "k3", "kA", "kB"];

beforeEach(() => {
  resetApi();
  resetExtApi();
  resetPanels();
  mocks.agentMcpStatus = vi.fn(() => new Promise(() => {}));
  mocks.agentList.mockResolvedValue([live("k1", ALPHA, "ready"), live("k2", BETA, "ready")]);
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  for (const key of keys) watch.dropSession(key);
  cleanup();
  vi.restoreAllMocks();
});

const NO_PROBLEM = "Plugins and MCP";

const tabNamed = async (name: string) => within(await sections()).getByRole("tab", { name });

test("the_tooltip_names_the_servers", async () => {
  await renderApp();
  expectMarker(NO_PROBLEM);

  ready("k1", ALPHA, [{ name: "notes-server", status: "failed" }]);
  expectMarker("Plugins and MCP: notes-server failed in 1 session");
  closed("k1");
  expectMarker(NO_PROBLEM);

  ready("k1", ALPHA, [{ name: "docs-server", status: "needs-auth" }]);
  ready("k2", BETA, [{ name: "docs-server", status: "needs-auth" }]);
  expectMarker("Plugins and MCP: docs-server needs sign-in in 2 sessions");
  closed("k1");
  closed("k2");

  // Three names, all shown.
  ready("k1", ALPHA, [
    { name: "alpha-server", status: "failed" },
    { name: "bravo-server", status: "failed" },
    { name: "charlie-server", status: "needs-auth" },
    { name: "search-server", status: "connected" },
  ]);
  ready("k2", BETA, [{ name: "charlie-server", status: "needs-auth" }]);
  const name3 = markerName();
  expect(name3.startsWith("Plugins and MCP: ")).toBe(true);
  expect(name3).toContain("alpha-server failed in 1 session");
  expect(name3).toContain("bravo-server failed in 1 session");
  expect(name3).toContain("charlie-server needs sign-in in 2 sessions");
  expect(name3).not.toContain("search-server");
  expect(name3).not.toMatch(/more/);
  expectMarker(name3);

  // A fourth: three names, then the rest counted.
  ready("k2", BETA, [
    { name: "charlie-server", status: "needs-auth" },
    { name: "delta-server", status: "needs-auth" },
  ]);
  const name4 = markerName();
  expectMarker(name4);
  expect(name4.startsWith("Plugins and MCP: ")).toBe(true);
  expect(name4).toContain("alpha-server failed in 1 session");
  expect(name4).toContain("bravo-server failed in 1 session");
  expect(name4).toContain("charlie-server needs sign-in in 2 sessions");
  expect(name4).not.toContain("delta-server");
  expect(name4).toMatch(/and 1 more$/);
});

test("the_marker_opens_the_mcp_tab", async () => {
  await renderApp();
  ready("k1", ALPHA, readyRows("A"));
  fireEvent.click(marker());
  expect(sidebar()).toBeInTheDocument();
  const picked = await waitFor(async () => {
    const tab = await selectedTab();
    expect(tab).toBe(await mcpTab());
    return tab;
  });
  expect(picked.textContent).toMatch(/^MCP/);
  await waitFor(() => expect(lastPanelProps("mcp")?.visible).toBe(true));
  expect(within(sidebar()).getAllByRole("tabpanel")).toHaveLength(1);
  expect(within(sidebar()).getByRole("tabpanel")).toHaveTextContent("mcp panel");
});

test("opening_the_view_otherwise_keeps_the_tab", async () => {
  await renderApp();

  // No marker: the view opens as the owner left it.
  fireEvent.click(marker());
  await waitFor(async () => expect(await selectedTab()).toBe((await tabs())[0]));
  fireEvent.click(await tabNamed("Marketplaces"));
  expect(await selectedTab()).toBe(await tabNamed("Marketplaces"));
  fireEvent.click(marker());
  expect(screen.queryByRole("complementary", { name: "Plugins and MCP" })).toBeNull();
  fireEvent.click(marker());
  await waitFor(async () => expect(await selectedTab()).toBe(await tabNamed("Marketplaces")));

  // A problem that arrives while the view is open leaves the owner's tab.
  ready("k1", ALPHA, readyRows("A"));
  expect(await selectedTab()).toBe(await tabNamed("Marketplaces"));
  fireEvent.click(marker());
  expect(screen.queryByRole("complementary", { name: "Plugins and MCP" })).toBeNull();

  // Opened by the marker: the MCP tab, once.
  fireEvent.click(marker());
  await waitFor(async () => expect(await selectedTab()).toBe(await mcpTab()));
  fireEvent.click(await tabNamed("Plugins"));
  ready("k2", BETA, [{ name: "notes-server", status: "failed" }]);
  expect(await selectedTab()).toBe(await tabNamed("Plugins"));

  // The problems go; opened again, the view keeps the owner's last pick.
  closed("k1");
  closed("k2");
  expectMarker(NO_PROBLEM);
  fireEvent.click(marker());
  fireEvent.click(marker());
  await waitFor(async () => expect(await selectedTab()).toBe(await tabNamed("Plugins")));
});

test("the_mcp_tab_names_its_count", async () => {
  await renderApp();
  fireEvent.click(marker());
  const tab = await mcpTab();
  expect(tab).toHaveAccessibleName("MCP servers");

  ready("k1", ALPHA, [{ name: "docs-server", status: "failed" }]);
  await waitFor(async () =>
    expect(await mcpTab()).toHaveAccessibleName(/^MCP( servers)?, 1 problem$/),
  );
  ready("k2", BETA, [{ name: "docs-server", status: "failed" }]);
  expect(await mcpTab()).toHaveAccessibleName(/^MCP( servers)?, 1 problem$/);
  ready("k2", BETA, [
    { name: "docs-server", status: "failed" },
    { name: "tracker-server", status: "needs-auth" },
  ]);
  expect(await mcpTab()).toHaveAccessibleName(/^MCP( servers)?, 2 problems$/);

  closed("k1");
  closed("k2");
  expect(await mcpTab()).toHaveAccessibleName("MCP servers");
});

test("the_marker_clears_when_all_reconnect", async () => {
  await renderApp();
  ready("kA", ALPHA, readyRows("A"));
  ready("kB", BETA, readyRows("B"));
  expectMarker(`Plugins and MCP: ${SERVER} failed in 2 sessions`);
  fireEvent.click(marker());
  await waitFor(async () => expect(await mcpTab()).toHaveAccessibleName(/1 problem$/));

  // The reconnect in A answers connected; B keeps the server failed.
  act(() => watch.setFromStatus("kA", ALPHA, answerAfterReconnect("A")));
  expectMarker(`Plugins and MCP: ${SERVER} failed in 1 session`);
  act(() => watch.setFromStatus("kB", BETA, answerAfterReconnect("B")));
  expectMarker(`Plugins and MCP: ${SERVER} failed in 1 session`);

  // B reconnected too: the marker and the tab's count clear in the same update.
  act(() => watch.setFromStatus("kB", BETA, answerAfterReconnect("A")));
  expectMarker(NO_PROBLEM);
  expect(within(sidebar()).getAllByRole("tab")[1]).toHaveAccessibleName("MCP servers");
  expect(activity().getAllByRole("button", { name: /^Plugins and MCP/ })).toHaveLength(1);
});
