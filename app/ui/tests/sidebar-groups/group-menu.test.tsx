import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

const HIDDEN_KEY = "peroun.hiddenGroups";

const row = (id: string, title: string, cwd: string, updatedMs: number) => ({
  id,
  parentId: null,
  title,
  cwd,
  gitBranch: null,
  updatedMs,
  userMessages: 1,
  childCount: 0,
});

const rows = [
  row("a1", "Alpha work", "/work/alpha", 900),
  row("b1", "Beta work", "/work/beta", 500),
  row("c1", "Gamma work", "/work/gamma", 100),
];

const renderApp = async () => {
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  return render(<App />);
};

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  mocks.listSessions.mockResolvedValue(rows);
});

afterEach(cleanup);

const openMenu = async (label: string) => {
  const trigger = await screen.findByRole("button", { name: `Options for ${label}` });
  fireEvent.click(trigger);
  return { trigger, menu: await screen.findByRole("menu") };
};

test("escape_closes_menu_and_returns_focus", async () => {
  await renderApp();
  const { trigger, menu } = await openMenu("alpha");
  expect(within(menu).getByRole("menuitem", { name: "Hide this repository" })).toHaveFocus();
  fireEvent.keyDown(menu, { key: "Escape" });
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  expect(trigger).toHaveFocus();
});

test("tab_closes_menu", async () => {
  await renderApp();
  const { menu } = await openMenu("alpha");
  fireEvent.keyDown(menu, { key: "Tab" });
  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
});

test("hiding_moves_focus_to_next_group_toggle", async () => {
  await renderApp();
  const { menu } = await openMenu("alpha");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Hide this repository" }));
  await waitFor(() => expect(screen.getByRole("button", { name: "beta" })).toHaveFocus());
});

test("hiding_last_group_focuses_previous_toggle", async () => {
  await renderApp();
  const { menu } = await openMenu("gamma");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Hide this repository" }));
  await waitFor(() => expect(screen.getByRole("button", { name: "beta" })).toHaveFocus());
});

test("all_hidden_shows_note_and_focuses_search", async () => {
  localStorage.setItem(HIDDEN_KEY, JSON.stringify(["beta", "gamma"]));
  await renderApp();
  const { menu } = await openMenu("alpha");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Hide this repository" }));
  expect(
    await screen.findByText("All repositories are hidden. Show them in Settings."),
  ).toBeInTheDocument();
  expect(screen.getByRole("searchbox", { name: "Search sessions" })).toHaveFocus();
});

test("hidden_group_is_skipped_by_arrow_navigation", async () => {
  localStorage.setItem(HIDDEN_KEY, JSON.stringify(["beta"]));
  await renderApp();
  const alpha = await screen.findByRole("option", { name: "Alpha work" });
  alpha.focus();
  fireEvent.keyDown(alpha, { key: "ArrowDown" });
  expect(screen.getByRole("option", { name: "Gamma work" })).toHaveFocus();
});

test("settings_hidden_list_follows_sidebar", async () => {
  await renderApp();
  const { menu } = await openMenu("alpha");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Hide this repository" }));
  fireEvent.click(
    within(screen.getByRole("navigation", { name: "Activity" })).getByRole("button", {
      name: "Settings",
    }),
  );
  const settings = screen.getByRole("complementary", { name: "Settings" });
  expect(await within(settings).findByRole("button", { name: "Show alpha" })).toBeInTheDocument();
});

test("settings_empty_state_when_nothing_hidden", async () => {
  await renderApp();
  fireEvent.click(
    within(screen.getByRole("navigation", { name: "Activity" })).getByRole("button", {
      name: "Settings",
    }),
  );
  const settings = screen.getByRole("complementary", { name: "Settings" });
  expect(
    await within(settings).findByText(
      "To hide a repository, open the options menu on its group in the sidebar.",
    ),
  ).toBeInTheDocument();
  expect(within(settings).queryByText("No repositories are hidden.")).not.toBeInTheDocument();
});
