import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";
import {
  acpLive,
  badgeIn,
  CUSTOM,
  defaultRow,
  expectCodeBadge,
  FOUND_ONE,
  FOUND_UNCONSENTED,
  installAgentMocks,
  lastStart,
  listedRow,
  MISSING,
} from "./fixtures";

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
const LISTED_ROW = listedRow(FOUND_ONE.id, "acp-fake-1", "Listed fake work", "/work/alpha", 800);
const PANEL_LINE = /This agent['’]s history opens by resuming the session/;

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  installAgentMocks();
  mocks.listSessions.mockResolvedValue([DEFAULT_ROW, LISTED_ROW]);
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.clear();
});

const rowOption = (title: string) => screen.findByRole("option", { name: new RegExp(title) });

const precedes = (a: Node, b: Node) =>
  (a.compareDocumentPosition(b) & Node.DOCUMENT_POSITION_FOLLOWING) !== 0;

const openListed = async () => {
  fireEvent.click(await rowOption("Listed fake work"));
  await screen.findByText(PANEL_LINE);
  return screen.findByRole("button", { name: "Resume" });
};

const contextMenuOn = async (target: HTMLElement) => {
  fireEvent.contextMenu(target, { clientX: 40, clientY: 60 });
  return screen.findByRole("menu");
};

const closeMenu = async (menu: HTMLElement) => {
  const active = document.activeElement;
  fireEvent.keyDown(active instanceof HTMLElement && menu.contains(active) ? active : menu, {
    key: "Escape",
  });
  await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
};

test("sidebar_rows_show_the_badge", async () => {
  await renderApp();
  const listed = await rowOption("Listed fake work");
  await waitFor(() => expect(badgeIn(listed)).not.toBeNull());
  const badge = badgeIn(listed);
  expectCodeBadge(badge, FOUND_ONE.name);
  expect(precedes(within(listed).getByText("Listed fake work"), badge as HTMLElement)).toBe(true);
  expect(badgeIn(await rowOption("Default fake work"))).toBeNull();
});

test("listed_rows_open_the_resume_panel", async () => {
  await renderApp();
  const resume = await openListed();
  expect(resume).toBeEnabled();
  expect(mocks.getTranscript).not.toHaveBeenCalled();
  expect(mocks.agentStart).not.toHaveBeenCalled();
});

test("resume_starts_the_agent_with_its_session_id", async () => {
  await renderApp();
  fireEvent.click(await openListed());
  await waitFor(() => expect(mocks.agentStart).toHaveBeenCalledTimes(1));
  expect(lastStart()).toEqual(
    expect.objectContaining({
      cwd: "/work/alpha",
      resumeId: "acp-fake-1",
      agentId: FOUND_ONE.id,
      initGit: false,
    }),
  );
  expect("profileId" in lastStart()).toBe(false);
  expect("permissionMode" in lastStart()).toBe(false);
  expect(await screen.findByRole("tab", { name: /alpha/ })).toBeInTheDocument();
  expect(mocks.getTranscript).not.toHaveBeenCalled();
});

test("resume_focuses_an_open_session", async () => {
  mocks.agentList.mockResolvedValue([
    acpLive("k1", "/work/alpha", FOUND_ONE.id, "acp-fake-1"),
    acpLive("k2", "/work/beta", null, "default-fake-2"),
  ]);
  await renderApp();
  const alphaTab = await screen.findByRole("tab", { name: /alpha/ });
  const betaTab = await screen.findByRole("tab", { name: /beta/ });
  fireEvent.click(betaTab);
  await waitFor(() => expect(betaTab).toHaveAttribute("aria-selected", "true"));

  fireEvent.click(await openListed());
  await waitFor(() => expect(alphaTab).toHaveAttribute("aria-selected", "true"));
  expect(mocks.agentStart).not.toHaveBeenCalled();
});

test("listed_and_acp_sessions_offer_no_rename", async () => {
  mocks.agentList.mockResolvedValue([acpLive("k1", "/work/beta", FOUND_ONE.id, "acp-live-1")]);
  await renderApp();

  const listedMenu = await contextMenuOn(await rowOption("Listed fake work"));
  expect(within(listedMenu).queryByRole("menuitem", { name: "Rename…" })).toBeNull();
  await closeMenu(listedMenu);

  const liveRow = await screen.findByRole("button", { name: /^beta — / });
  const liveMenu = await contextMenuOn(liveRow);
  expect(within(liveMenu).queryByRole("menuitem", { name: "Rename…" })).toBeNull();
  await closeMenu(liveMenu);

  const plainMenu = await contextMenuOn(await rowOption("Default fake work"));
  expect(within(plainMenu).getByRole("menuitem", { name: "Rename…" })).toBeInTheDocument();
  await closeMenu(plainMenu);
});

const REFRESH = "Refresh agent sessions…";

// The design names "the sidebar's menu" without its trigger, so each menu button is tried.
const openRefresh = async () => {
  const sidebar = screen.getByRole("complementary", { name: "Sessions" });
  const triggers = within(sidebar)
    .getAllByRole("button")
    .filter((b) => b.hasAttribute("aria-haspopup"));
  for (const trigger of triggers) {
    fireEvent.click(trigger);
    const menu = await screen.findByRole("menu", {}, { timeout: 500 }).catch(() => null);
    if (!menu) continue;
    const item = within(menu).queryByRole("menuitem", { name: REFRESH });
    if (item) {
      fireEvent.click(item);
      return sidebar;
    }
    await closeMenu(menu);
  }
  throw new Error(`no menu of the sidebar offers ${REFRESH}`);
};

test("refresh_agent_sessions_from_the_menu", async () => {
  await renderApp();
  await rowOption("Default fake work");
  await waitFor(() => expect(mocks.agentsList).toHaveBeenCalled());

  const sidebar = await openRefresh();
  const one = await screen.findByRole("menuitem", { name: FOUND_ONE.name });
  expect(screen.getByRole("menuitem", { name: CUSTOM.name })).toBeInTheDocument();
  for (const name of [FOUND_UNCONSENTED.name, MISSING.name, `${MISSING.command} (not found)`]) {
    expect(screen.queryByRole("menuitem", { name })).toBeNull();
  }
  fireEvent.click(one);
  await waitFor(() => expect(mocks.agentsRefreshHistory).toHaveBeenCalledWith(FOUND_ONE.id));
  expect(mocks.agentsRefreshHistory).toHaveBeenCalledTimes(1);
  expect(await within(sidebar).findByText(/\b7 sessions\b/)).toBeInTheDocument();

  mocks.agentsRefreshHistory.mockRejectedValue(new Error("Fake agent does not list (fake)"));
  await openRefresh();
  fireEvent.click(await screen.findByRole("menuitem", { name: FOUND_ONE.name }));
  expect(await within(sidebar).findByText(/Fake agent does not list \(fake\)/)).toBeInTheDocument();
});
