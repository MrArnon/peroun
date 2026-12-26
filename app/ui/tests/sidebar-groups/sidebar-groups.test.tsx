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

const COLLAPSED_KEY = "peroun.collapsedGroups";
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

const alphaRow = row("a1", "Alpha work", "/work/alpha", 500);
const betaRow = row("b1", "Beta work", "/work/beta", 900);

const renderApp = async () => {
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  return render(<App />);
};

const seed = () => {
  mocks.listSessions.mockResolvedValue([alphaRow, betaRow]);
};

beforeEach(() => {
  resetApi();
  localStorage.clear();
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  seed();
});

afterEach(cleanup);

const activity = () => within(screen.getByRole("navigation", { name: "Activity" }));

test("group_collapses_and_remembers", async () => {
  const first = await renderApp();
  const toggle = await screen.findByRole("button", { name: "alpha" });
  expect(toggle).toHaveAttribute("aria-expanded", "true");
  expect(await screen.findByRole("option", { name: "Alpha work" })).toBeInTheDocument();

  fireEvent.click(toggle);
  expect(screen.getByRole("button", { name: "alpha" })).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByRole("option", { name: "Alpha work" })).not.toBeInTheDocument();
  expect(screen.getByRole("option", { name: "Beta work" })).toBeInTheDocument();
  expect(JSON.parse(localStorage.getItem(COLLAPSED_KEY) ?? "[]")).toEqual(["alpha"]);

  first.unmount();
  await renderApp();
  const again = await screen.findByRole("button", { name: "alpha" });
  expect(again).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByRole("option", { name: "Alpha work" })).not.toBeInTheDocument();
  expect(await screen.findByRole("option", { name: "Beta work" })).toBeInTheDocument();

  fireEvent.click(again);
  expect(screen.getByRole("button", { name: "alpha" })).toHaveAttribute("aria-expanded", "true");
  expect(await screen.findByRole("option", { name: "Alpha work" })).toBeInTheDocument();
  expect(JSON.parse(localStorage.getItem(COLLAPSED_KEY) ?? "[]")).toEqual([]);
});

test("hide_and_show_repository", async () => {
  await renderApp();
  fireEvent.click(await screen.findByRole("button", { name: "Options for alpha" }));
  const menu = await screen.findByRole("menu");
  fireEvent.click(within(menu).getByRole("menuitem", { name: "Hide this repository" }));

  await waitFor(() =>
    expect(screen.queryByRole("option", { name: "Alpha work" })).not.toBeInTheDocument(),
  );
  expect(screen.queryByRole("button", { name: "Options for alpha" })).not.toBeInTheDocument();
  expect(screen.getByRole("option", { name: "Beta work" })).toBeInTheDocument();
  expect(JSON.parse(localStorage.getItem(HIDDEN_KEY) ?? "[]")).toEqual(["alpha"]);

  fireEvent.click(activity().getByRole("button", { name: "Settings" }));
  const settings = screen.getByRole("complementary", { name: "Settings" });
  expect(await within(settings).findByRole("heading", { name: "Sessions" })).toBeInTheDocument();
  expect(within(settings).queryByRole("button", { name: "Show beta" })).not.toBeInTheDocument();
  fireEvent.click(within(settings).getByRole("button", { name: "Show alpha" }));
  expect(JSON.parse(localStorage.getItem(HIDDEN_KEY) ?? "[]")).toEqual([]);
  expect(within(settings).queryByRole("button", { name: "Show alpha" })).not.toBeInTheDocument();

  fireEvent.click(activity().getByRole("button", { name: "Sessions" }));
  expect(await screen.findByRole("option", { name: "Alpha work" })).toBeInTheDocument();
  expect(screen.getByRole("option", { name: "Beta work" })).toBeInTheDocument();
});

test("search_finds_hidden_sessions_marked", async () => {
  localStorage.setItem(HIDDEN_KEY, JSON.stringify(["alpha"]));
  mocks.searchSessions.mockResolvedValue([
    { session: alphaRow, matchedIn: "title", viaChild: null },
    { session: betaRow, matchedIn: "title", viaChild: null },
  ]);
  await renderApp();
  await screen.findByRole("option", { name: "Beta work" });
  expect(screen.queryByRole("option", { name: "Alpha work" })).not.toBeInTheDocument();

  fireEvent.change(screen.getByRole("searchbox", { name: "Search sessions" }), {
    target: { value: "work" },
  });

  const hidden = await screen.findByRole("option", { name: "Alpha work" });
  expect(within(hidden).getByText("Hidden")).toBeInTheDocument();
  const visible = screen.getByRole("option", { name: "Beta work" });
  expect(within(visible).queryByText("Hidden")).not.toBeInTheDocument();
  expect(screen.getAllByText("Hidden")).toHaveLength(1);
});
