import { act, cleanup, fireEvent, screen, waitFor } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as watch from "../../src/workspace/mcpWatch";
import { resetExtApi, resetPanels } from "../extensions/shell/helpers";
import { closed, ready, renderApp } from "../p10-mcp/app";
import { installMatchMedia, tauri } from "../theme/harness";
import { live, mocks, resetApi } from "../workspace/helpers";
import {
  button,
  closeMenu,
  drawn,
  flip,
  item,
  KEY,
  menuGone,
  nav,
  noButton,
  openOn,
  stored,
  VIEWS,
} from "./bar";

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
const PLUGINS = "Plugins and MCP";
const NOTE = "Shown while it has a problem";
const ALL = VIEWS.map(([, name]) => name);

beforeEach(() => {
  resetApi();
  resetExtApi();
  resetPanels();
  mocks.agentMcpStatus = vi.fn(() => new Promise(() => {}));
  mocks.agentList.mockResolvedValue([live("k1", ALPHA, "ready"), live("k2", BETA, "ready")]);
  localStorage.clear();
  window.dispatchEvent(new StorageEvent("storage", { key: KEY }));
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
});

afterEach(() => {
  for (const key of ["k1", "k2"]) watch.dropSession(key);
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
  window.dispatchEvent(new StorageEvent("storage", { key: KEY }));
});

const failing = (key: string, cwd: string) =>
  ready(key, cwd, [{ name: "notes-server", status: "failed" }]);

test("plugins_shows_while_it_has_a_problem", async () => {
  await renderApp();
  await flip(PLUGINS);
  await waitFor(() => noButton(PLUGINS));
  expect(stored()).toEqual(["extensions"]);

  failing("k1", ALPHA);
  const marker = await waitFor(() => button("Plugins and MCP: notes-server failed in 1 session"));
  expect(drawn()).toEqual(ALL);
  expect(marker).toBeVisible();

  // A second session with the same problem keeps it shown; the last one clearing hides it.
  failing("k2", BETA);
  await waitFor(() => button("Plugins and MCP: notes-server failed in 2 sessions"));
  closed("k1");
  await waitFor(() => button("Plugins and MCP: notes-server failed in 1 session"));
  closed("k2");
  await waitFor(() => noButton(PLUGINS));
  expect(drawn()).toEqual(ALL.filter((n) => n !== PLUGINS));
  expect(stored()).toEqual(["extensions"]);

  // A needs-sign-in server counts as a problem too.
  ready("k1", ALPHA, [{ name: "docs-server", status: "needs-auth" }]);
  await waitFor(() => button("Plugins and MCP: docs-server needs sign-in in 1 session"));
  closed("k1");
  await waitFor(() => noButton(PLUGINS));
});

test("the_plugins_item_notes_its_problem", async () => {
  await renderApp();

  // Shown, with or without a problem: no note.
  let menu = await openOn(nav());
  expect(item(menu, PLUGINS).textContent).not.toContain(NOTE);
  closeMenu(menu);
  await menuGone();
  failing("k1", ALPHA);
  await waitFor(() => button("Plugins and MCP: notes-server"));
  menu = await openOn(nav());
  expect(item(menu, PLUGINS).textContent).not.toContain(NOTE);
  expect(item(menu, PLUGINS)).toHaveAttribute("aria-checked", "true");
  closeMenu(menu);
  await menuGone();

  // Hidden while a problem lasts: unticked, pickable, and the note at its end.
  await flip(PLUGINS);
  expect(button("Plugins and MCP: notes-server")).toBeInTheDocument();
  menu = await openOn(nav());
  const choice = item(menu, PLUGINS);
  expect(choice).toHaveAttribute("aria-checked", "false");
  expect(choice).not.toHaveAttribute("aria-disabled", "true");
  expect((choice.textContent ?? "").trim().endsWith(NOTE)).toBe(true);
  for (const other of VIEWS.filter(([, n]) => n !== PLUGINS)) {
    expect(item(menu, other[1]).textContent).not.toContain(NOTE);
  }
  closeMenu(menu);
  await menuGone();

  // Hidden without a problem: no note.
  closed("k1");
  await waitFor(() => noButton(PLUGINS));
  menu = await openOn(nav());
  expect(item(menu, PLUGINS).textContent).not.toContain(NOTE);
  expect(item(menu, PLUGINS)).toHaveAttribute("aria-checked", "false");
  closeMenu(menu);
  await menuGone();

  // Ticked again while the problem lasts: it stays once the problem clears.
  failing("k1", ALPHA);
  await waitFor(() => button("Plugins and MCP: notes-server"));
  menu = await openOn(nav());
  act(() => {
    fireEvent.click(item(menu, PLUGINS));
  });
  await menuGone();
  expect(stored() ?? []).toEqual([]);
  closed("k1");
  await waitFor(() => button(`${PLUGINS}$`));
  expect(drawn()).toEqual(ALL);
});

test("a_hidden_view_stays_open", async () => {
  await renderApp();
  fireEvent.click(button("Search"));
  expect(screen.getByRole("complementary", { name: "Search" })).toBeInTheDocument();
  expect(button("Search")).toHaveAttribute("aria-pressed", "true");

  await flip("Search", button("Search"));
  await waitFor(() => noButton("Search"));
  expect(screen.getByRole("complementary", { name: "Search" })).toBeInTheDocument();
  expect(stored()).toEqual(["search"]);

  // Another view replaces it; the button stays hidden.
  fireEvent.click(button("Files"));
  await waitFor(() =>
    expect(screen.queryByRole("complementary", { name: "Search" })).not.toBeInTheDocument(),
  );
  expect(screen.getByRole("complementary", { name: "Files" })).toBeInTheDocument();
  noButton("Search");

  // A view whose button is hidden later, while it is open, also stays.
  await flip("Files", button("Files"));
  await waitFor(() => noButton("Files"));
  expect(screen.getByRole("complementary", { name: "Files" })).toBeInTheDocument();
  expect(drawn()).toEqual(ALL.filter((n) => n !== "Search" && n !== "Files"));
});
