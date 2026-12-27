import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import { acpLive, defaultRow, FOUND_ONE, installAgentMocks, listedRow } from "./fixtures";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

await import("../../src/api");

const renderApp = async () => {
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  return render(<App />);
};

const DEFAULT_ROW = defaultRow("d-fake-1", "Default fake work", "/work/alpha", 900);
const TRICKY = "Fake\u202Etitle\u200B";
const TRICKY_ROW = listedRow(FOUND_ONE.id, "acp-fake-9", TRICKY, "/work/alpha", 800);
const PANEL_LINE = /This agent['’]s history opens by resuming the session/;

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  installAgentMocks();
  mocks.listSessions.mockResolvedValue([DEFAULT_ROW, TRICKY_ROW]);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const sidebar = () => screen.getByRole("complementary", { name: "Sessions" });

const openListMenu = async () => {
  fireEvent.click(within(sidebar()).getByRole("button", { name: "Session list actions" }));
  return screen.findByRole("menu", { name: "Session list" });
};

test("listed_titles_show_hidden_marks", async () => {
  await renderApp();
  const row = await screen.findByRole("option", { name: /<U\+202E>/ });
  expect(row).toHaveAccessibleName(expect.stringContaining("Fake<U+202E>title<U+200B>"));
  expect(row.textContent).not.toContain("\u202E");

  fireEvent.click(row);
  await screen.findByText(PANEL_LINE);
  const heading = screen.getByRole("heading", { level: 2, name: /<U\+202E>/ });
  expect(heading.textContent).toBe("Fake<U+202E>title<U+200B>");
  expect(screen.getByRole("region", { name: /<U\+202E>/ })).toBeInTheDocument();
  const tab = screen.getByRole("tab", { name: /<U\+202E>/ });
  expect(tab.textContent).toContain("Fake<U+202E>title<U+200B>");
  expect(tab.textContent).not.toContain("\u202E");
  expect(
    screen.getByRole("button", { name: "Close Fake<U+202E>title<U+200B>" }),
  ).toBeInTheDocument();
});

test("a_listed_row_without_an_agent_session_id_starts_nothing", async () => {
  mocks.listSessions.mockResolvedValue([
    {
      ...listedRow(FOUND_ONE.id, "x", "No id fake work", "/work/alpha", 800),
      agentSessionId: null,
    },
  ]);
  await renderApp();
  fireEvent.click(await screen.findByRole("option", { name: /No id fake work/ }));
  await screen.findByText(PANEL_LINE);
  fireEvent.click(screen.getByRole("button", { name: "Resume" }));
  expect(await screen.findByRole("alert")).toHaveTextContent(
    "This session has no agent session id",
  );
  expect(mocks.agentStart).not.toHaveBeenCalled();
});

test("the_session_menu_describes_its_agent", async () => {
  mocks.agentList.mockResolvedValue([acpLive("k1", "/work/beta", FOUND_ONE.id, "acp-live-1")]);
  await renderApp();
  await waitFor(() => expect(mocks.agentsList).toHaveBeenCalled());
  const liveRow = await screen.findByRole("button", { name: /^beta — / });
  fireEvent.contextMenu(liveRow, { clientX: 40, clientY: 60 });
  const menu = await screen.findByRole("menu", { name: "Session" });
  await waitFor(() => expect(menu).toHaveAccessibleDescription(FOUND_ONE.name));
});

test("the_refresh_item_opens_a_submenu_of_code_names", async () => {
  await renderApp();
  await waitFor(() => expect(mocks.agentsList).toHaveBeenCalled());
  const item = within(await openListMenu()).getByRole("menuitem", {
    name: "Refresh agent sessions…",
  });
  expect(item).toHaveAttribute("aria-haspopup", "menu");
  fireEvent.click(item);
  const agent = await screen.findByRole("menuitem", { name: FOUND_ONE.name });
  expect(agent.querySelector("code")).toHaveTextContent(FOUND_ONE.name);
});

test("the_status_line_is_present_and_cleared_while_refreshing", async () => {
  await renderApp();
  await waitFor(() => expect(mocks.agentsList).toHaveBeenCalled());
  const status = within(sidebar()).getByRole("status");
  expect(status).toBeEmptyDOMElement();

  const pick = async () => {
    fireEvent.click(
      within(await openListMenu()).getByRole("menuitem", { name: "Refresh agent sessions…" }),
    );
    fireEvent.click(await screen.findByRole("menuitem", { name: FOUND_ONE.name }));
  };
  await pick();
  await waitFor(() => expect(status).toHaveTextContent(/\b7 sessions\b/));

  let finish: (v: { supported: boolean; count: number }) => void = () => {};
  mocks.agentsRefreshHistory.mockReturnValue(
    new Promise((resolve) => {
      finish = resolve;
    }),
  );
  await pick();
  await waitFor(() => expect(status).toBeEmptyDOMElement());
  finish({ supported: true, count: 7 });
  await waitFor(() => expect(status).toHaveTextContent(/\b7 sessions\b/));
});
