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

const COLLAPSE_DEFAULT_KEY = "peroun.collapseGroupsByDefault";
const COLLAPSED_KEY = "peroun.collapsedGroups";
const EXPANDED_KEY = "peroun.expandedGroups";
const HIDDEN_KEY = "peroun.hiddenGroups";
const GROUP_NAMES = ["alpha", "Other sessions", "(no folder)"];

const row = (
  id: string,
  title: string,
  cwd: string | null,
  updatedMs: number,
  userMessages = 1,
) => ({
  id,
  parentId: null,
  title,
  cwd,
  gitBranch: null,
  updatedMs,
  userMessages,
  childCount: 0,
});

const looseRow = row("n1", "Loose chat", null, 900);
const alphaRow = row("a1", "Alpha work", "/work/alpha", 500);
const alphaOlderRow = row("a2", "Alpha older", "/work/alpha", 300);

const renderApp = async () => {
  const mod = (await import("../../src/App")) as { default: ComponentType };
  const App = mod.default;
  return render(<App />);
};

const stored = (key: string): unknown => JSON.parse(localStorage.getItem(key) ?? "[]");

const groupHeadings = () =>
  screen
    .getAllByRole("heading", { level: 2 })
    .map((h) => h.textContent?.trim() ?? "")
    .filter((text) => GROUP_NAMES.includes(text));

const activity = () => within(screen.getByRole("navigation", { name: "Activity" }));

beforeEach(() => {
  resetApi();
  localStorage.clear();
  localStorage.setItem(COLLAPSE_DEFAULT_KEY, "false");
  tauri.setTheme.mockReset();
  tauri.setTheme.mockResolvedValue(undefined);
  installMatchMedia(false);
  mocks.listSessions.mockResolvedValue([looseRow, alphaRow, alphaOlderRow]);
});

afterEach(cleanup);

test("no_folder_sessions_group_last_as_other_sessions", async () => {
  await renderApp();
  await screen.findByRole("option", { name: "Alpha work" });
  expect(screen.getByRole("button", { name: "Other sessions" })).toBeInTheDocument();
  expect(groupHeadings()).toEqual(["alpha", "Other sessions"]);
  expect(screen.queryByRole("heading", { name: "(no folder)" })).not.toBeInTheDocument();
  expect(screen.queryByText("(no folder)")).not.toBeInTheDocument();
});

test("other_sessions_starts_collapsed", async () => {
  const first = await renderApp();
  await screen.findByRole("option", { name: "Alpha work" });
  expect(screen.getByRole("button", { name: "alpha" })).toHaveAttribute("aria-expanded", "true");
  const toggle = screen.getByRole("button", { name: "Other sessions" });
  expect(toggle).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByRole("option", { name: "Loose chat" })).not.toBeInTheDocument();

  fireEvent.click(toggle);
  expect(screen.getByRole("button", { name: "Other sessions" })).toHaveAttribute(
    "aria-expanded",
    "true",
  );
  expect(await screen.findByRole("option", { name: "Loose chat" })).toBeInTheDocument();
  expect(stored(EXPANDED_KEY)).toEqual(["(no folder)"]);
  expect(stored(COLLAPSED_KEY)).not.toContain("(no folder)");

  first.unmount();
  await renderApp();
  expect(await screen.findByRole("option", { name: "Loose chat" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Other sessions" })).toHaveAttribute(
    "aria-expanded",
    "true",
  );
});

test("other_sessions_has_no_hide_menu", async () => {
  await renderApp();
  expect(await screen.findByRole("button", { name: "Options for alpha" })).toBeInTheDocument();
  expect(screen.getByRole("button", { name: "Other sessions" })).toBeInTheDocument();
  expect(
    screen.queryByRole("button", { name: "Options for Other sessions" }),
  ).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Options for (no folder)" })).not.toBeInTheDocument();
});

test("empty_sessions_left_out_of_the_list", async () => {
  mocks.listSessions.mockResolvedValue([
    alphaRow,
    row("a3", "Alpha blank", "/work/alpha", 700, 0),
    row("b1", "Beta blank", "/work/beta", 800, 0),
  ]);
  const first = await renderApp();
  expect(await screen.findByRole("option", { name: "Alpha work" })).toBeInTheDocument();
  expect(screen.queryByRole("option", { name: "Alpha blank" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "beta" })).not.toBeInTheDocument();
  expect(screen.queryByRole("heading", { name: "No sessions yet" })).not.toBeInTheDocument();
  first.unmount();

  mocks.listSessions.mockResolvedValue([
    row("a3", "Alpha blank", "/work/alpha", 700, 0),
    row("n2", "Loose blank", null, 900, 0),
  ]);
  await renderApp();
  expect(await screen.findByRole("heading", { name: "No sessions yet" })).toBeInTheDocument();
  expect(screen.queryByRole("option", { name: "Alpha blank" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "alpha" })).not.toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Other sessions" })).not.toBeInTheDocument();
});

test("search_still_finds_empty_sessions", async () => {
  const blank = row("a3", "Alpha blank", "/work/alpha", 300, 0);
  const looseHit = row("n3", "Loose hit", null, 900);
  mocks.listSessions.mockResolvedValue([alphaRow, blank]);
  mocks.searchSessions.mockResolvedValue([
    { session: looseHit, matchedIn: "title", viaChild: null },
    { session: blank, matchedIn: "title", viaChild: null },
  ]);
  await renderApp();
  await screen.findByRole("option", { name: "Alpha work" });
  expect(screen.queryByRole("option", { name: "Alpha blank" })).not.toBeInTheDocument();

  fireEvent.change(screen.getByRole("searchbox", { name: "Search sessions" }), {
    target: { value: "hit" },
  });

  expect(await screen.findByRole("option", { name: "Alpha blank" })).toBeInTheDocument();
  const names = screen
    .getAllByRole("option")
    .map((o) => o.getAttribute("aria-label") ?? o.textContent ?? "");
  const blankAt = names.findIndex((n) => n.includes("Alpha blank"));
  const looseAt = names.findIndex((n) => n.includes("Loose hit"));
  expect(blankAt).toBeGreaterThanOrEqual(0);
  expect(looseAt).toBeGreaterThan(blankAt);
});

test("folder_named_like_the_group_stays_separate", async () => {
  mocks.listSessions.mockResolvedValue([
    looseRow,
    row("f1", "Named folder work", "/work/Other sessions", 300),
  ]);
  await renderApp();
  expect(await screen.findByRole("option", { name: "Named folder work" })).toBeInTheDocument();

  const toggles = screen.getAllByRole("button", { name: "Other sessions" });
  expect(toggles).toHaveLength(2);
  expect(toggles[0]).toHaveAttribute("aria-expanded", "true");
  expect(toggles[1]).toHaveAttribute("aria-expanded", "false");
  expect(screen.queryByRole("option", { name: "Loose chat" })).not.toBeInTheDocument();

  const menus = screen.getAllByRole("button", { name: "Options for Other sessions" });
  expect(menus).toHaveLength(1);
  expect(toggles[1].compareDocumentPosition(menus[0]) & Node.DOCUMENT_POSITION_PRECEDING).toBe(
    Node.DOCUMENT_POSITION_PRECEDING,
  );

  fireEvent.click(toggles[1]);
  expect(await screen.findByRole("option", { name: "Loose chat" })).toBeInTheDocument();
  expect(screen.getByRole("option", { name: "Named folder work" })).toBeInTheDocument();
  expect(stored(EXPANDED_KEY)).toEqual(["(no folder)"]);
});

test("old_hidden_no_folder_entry", async () => {
  localStorage.setItem(HIDDEN_KEY, JSON.stringify(["(no folder)"]));
  await renderApp();
  expect(await screen.findByRole("option", { name: "Alpha work" })).toBeInTheDocument();
  expect(screen.queryByRole("button", { name: "Other sessions" })).not.toBeInTheDocument();
  expect(screen.queryByRole("heading", { name: "Other sessions" })).not.toBeInTheDocument();

  fireEvent.click(activity().getByRole("button", { name: "Settings" }));
  const settings = screen.getByRole("complementary", { name: "Settings" });
  await waitFor(() => expect(settings).toHaveTextContent("Other sessions"));
  expect(settings).not.toHaveTextContent("(no folder)");
  const show = within(settings).getByRole("button", { name: "Show Other sessions" });

  fireEvent.click(show);
  expect(stored(HIDDEN_KEY)).toEqual([]);
  fireEvent.click(activity().getByRole("button", { name: "Sessions" }));
  await waitFor(() =>
    expect(screen.getByRole("button", { name: "Other sessions" })).toBeInTheDocument(),
  );
});
