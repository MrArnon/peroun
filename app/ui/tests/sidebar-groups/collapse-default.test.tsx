import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor } from "@testing-library/react";
import type { ComponentType } from "react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { collapseByDefault, isGroupCollapsed } from "../../src/groupPrefs";
import { SessionSidebar } from "../../src/SessionSidebar";
import { installMatchMedia, tauri } from "../theme/harness";
import { mocks, resetApi } from "../workspace/helpers";

vi.mock("@xterm/xterm", async () => (await import("../workspace/helpers")).xtermMock());
vi.mock("@xterm/addon-fit", async () => (await import("../workspace/helpers")).fitMock());
vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());
await import("../../src/api");

const COLLAPSE_DEFAULT_KEY = "peroun.collapseGroupsByDefault";
const EXPANDED_KEY = "peroun.expandedGroups";
const COLLAPSED_KEY = "peroun.collapsedGroups";
const LABEL = "Collapse repository groups by default";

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

const indexListeners = new Set<() => void>();

const renderApp = async () => {
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  return render(<App />);
};

const loadSettingsView = async () => {
  const mod = (await import("../../src/workspace/SettingsView")) as unknown as Record<
    string,
    ComponentType | undefined
  >;
  const view = mod.SettingsView ?? mod.default;
  if (!view) throw new Error("SettingsView is not exported");
  return view;
};

const stored = (key: string) => JSON.parse(localStorage.getItem(key) ?? "[]");
const toggle = (name: string) => screen.getByRole("button", { name });

beforeEach(() => {
  resetApi();
  localStorage.clear();
  localStorage.removeItem(COLLAPSE_DEFAULT_KEY);
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  indexListeners.clear();
  mocks.listSessions.mockResolvedValue([alphaRow, betaRow]);
  mocks.onIndexUpdated.mockImplementation((cb: () => void) => {
    indexListeners.add(cb);
    return () => {
      indexListeners.delete(cb);
    };
  });
});

afterEach(cleanup);

test("groups_start_collapsed", async () => {
  await renderApp();
  const alpha = await screen.findByRole("button", { name: "alpha" });
  const beta = toggle("beta");
  expect(alpha).toHaveAttribute("aria-expanded", "false");
  expect(beta).toHaveAttribute("aria-expanded", "false");
  for (const button of [alpha, beta]) {
    expect(button).toBeEnabled();
    expect(button).not.toHaveAttribute("tabindex", "-1");
  }
  expect(screen.queryByRole("option", { name: "Alpha work" })).not.toBeInTheDocument();
  expect(screen.queryByRole("option", { name: "Beta work" })).not.toBeInTheDocument();
});

test("opened_group_stays_open_across_reloads", async () => {
  const first = await renderApp();
  const alpha = await screen.findByRole("button", { name: "alpha" });
  expect(alpha).toHaveAttribute("aria-expanded", "false");

  fireEvent.click(alpha);
  expect(toggle("alpha")).toHaveAttribute("aria-expanded", "true");
  expect(await screen.findByRole("option", { name: "Alpha work" })).toBeInTheDocument();
  expect(toggle("beta")).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByRole("option", { name: "Beta work" })).not.toBeInTheDocument();
  expect(stored(EXPANDED_KEY)).toEqual(["alpha"]);
  expect(stored(COLLAPSED_KEY)).toEqual([]);

  first.unmount();
  await renderApp();
  expect(await screen.findByRole("option", { name: "Alpha work" })).toBeInTheDocument();
  expect(toggle("alpha")).toHaveAttribute("aria-expanded", "true");
  expect(toggle("beta")).toHaveAttribute("aria-expanded", "false");

  mocks.listSessions.mockResolvedValue([
    alphaRow,
    betaRow,
    row("a2", "Alpha follow-up", "/work/alpha", 1200),
  ]);
  expect(indexListeners.size).toBeGreaterThan(0);
  await act(async () => {
    for (const cb of [...indexListeners]) cb();
  });
  expect(await screen.findByRole("option", { name: "Alpha follow-up" })).toBeInTheDocument();
  expect(screen.getByRole("option", { name: "Alpha work" })).toBeInTheDocument();
  expect(toggle("alpha")).toHaveAttribute("aria-expanded", "true");
  expect(stored(EXPANDED_KEY)).toEqual(["alpha"]);

  fireEvent.click(toggle("alpha"));
  expect(toggle("alpha")).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByRole("option", { name: "Alpha work" })).not.toBeInTheDocument();
  expect(screen.queryByRole("option", { name: "Alpha follow-up" })).not.toBeInTheDocument();
  expect(stored(EXPANDED_KEY)).toEqual([]);
});

test("setting_off_restores_open_groups", async () => {
  localStorage.setItem(COLLAPSE_DEFAULT_KEY, "false");
  localStorage.setItem(COLLAPSED_KEY, JSON.stringify(["beta"]));
  expect(collapseByDefault()).toBe(false);
  const prefs = { collapseByDefault: false, collapsed: ["beta"], expanded: ["beta"] };
  expect(isGroupCollapsed("alpha", prefs)).toBe(false);
  expect(isGroupCollapsed("beta", prefs)).toBe(true);
  expect(isGroupCollapsed("alpha", { ...prefs, collapseByDefault: true })).toBe(true);
  expect(isGroupCollapsed("beta", { ...prefs, collapseByDefault: true })).toBe(false);

  await renderApp();
  expect(await screen.findByRole("option", { name: "Alpha work" })).toBeInTheDocument();
  expect(toggle("alpha")).toHaveAttribute("aria-expanded", "true");
  expect(toggle("beta")).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByRole("option", { name: "Beta work" })).not.toBeInTheDocument();

  fireEvent.click(toggle("beta"));
  expect(toggle("beta")).toHaveAttribute("aria-expanded", "true");
  expect(await screen.findByRole("option", { name: "Beta work" })).toBeInTheDocument();
  expect(stored(COLLAPSED_KEY)).toEqual([]);
  expect(stored(EXPANDED_KEY)).toEqual([]);
});

test("setting_persists_and_applies_at_once", async () => {
  const SettingsView = await loadSettingsView();
  render(
    <>
      <SettingsView />
      <SessionSidebar onSelect={() => {}} />
    </>,
  );

  const box = await screen.findByRole("checkbox", { name: LABEL });
  expect(box).toBeChecked();
  const gitBox = screen.getByRole("checkbox", {
    name: "Create a git repository when a folder has none",
  });
  expect(gitBox.compareDocumentPosition(box) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy();

  const alpha = await screen.findByRole("button", { name: "alpha" });
  expect(alpha).toHaveAttribute("aria-expanded", "false");
  expect(toggle("beta")).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByRole("option", { name: "Alpha work" })).not.toBeInTheDocument();

  fireEvent.click(box);
  expect(screen.getByRole("checkbox", { name: LABEL })).not.toBeChecked();
  expect(localStorage.getItem(COLLAPSE_DEFAULT_KEY)).toBe("false");
  await waitFor(() => expect(toggle("alpha")).toHaveAttribute("aria-expanded", "true"));
  expect(toggle("beta")).toHaveAttribute("aria-expanded", "true");
  expect(screen.getByRole("option", { name: "Alpha work" })).toBeInTheDocument();
  expect(screen.getByRole("option", { name: "Beta work" })).toBeInTheDocument();

  fireEvent.click(screen.getByRole("checkbox", { name: LABEL }));
  expect(screen.getByRole("checkbox", { name: LABEL })).toBeChecked();
  expect(localStorage.getItem(COLLAPSE_DEFAULT_KEY)).toBe("true");
  await waitFor(() => expect(toggle("alpha")).toHaveAttribute("aria-expanded", "false"));
  expect(toggle("beta")).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByRole("option", { name: "Alpha work" })).not.toBeInTheDocument();
  expect(screen.queryByRole("option", { name: "Beta work" })).not.toBeInTheDocument();
});

test("search_shows_all_groups_open", async () => {
  mocks.searchSessions.mockResolvedValue([
    { session: alphaRow, matchedIn: "title", viaChild: null },
    { session: betaRow, matchedIn: "title", viaChild: null },
  ]);
  await renderApp();
  expect(await screen.findByRole("button", { name: "alpha" })).toHaveAttribute(
    "aria-expanded",
    "false",
  );
  expect(toggle("beta")).toHaveAttribute("aria-expanded", "false");

  const search = screen.getByRole("searchbox", { name: "Search sessions" });
  fireEvent.change(search, { target: { value: "work" } });
  expect(await screen.findByRole("option", { name: "Alpha work" })).toBeInTheDocument();
  expect(screen.getByRole("option", { name: "Beta work" })).toBeInTheDocument();

  fireEvent.change(search, { target: { value: "" } });
  await waitFor(() =>
    expect(screen.queryByRole("option", { name: "Alpha work" })).not.toBeInTheDocument(),
  );
  expect(screen.queryByRole("option", { name: "Beta work" })).not.toBeInTheDocument();
  expect(toggle("alpha")).toHaveAttribute("aria-expanded", "false");
});
