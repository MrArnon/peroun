import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SessionSidebar } from "../../src/SessionSidebar";
import { META_KEY, setSessionMarks } from "../../src/workspace/sessionMeta";
import { mocks } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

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

const ROWS = [
  row("id-1", "Fix the parser", "/work/alpha", 900),
  row("id-2", "Tidy the docs", "/work/alpha", 700),
  row("id-3", "Beta chores", "/work/beta", 500),
];

const renderSidebar = async () => {
  render(<SessionSidebar onSelect={() => {}} />);
  await screen.findByRole("option", { name: "Beta chores" });
};

const filterButton = (name = "Filter: All") => screen.getByRole("button", { name });

beforeEach(() => {
  localStorage.clear();
  mocks.listSessions.mockResolvedValue(ROWS);
  mocks.searchSessions.mockResolvedValue([]);
});

afterEach(() => {
  cleanup();
  for (const { id } of ROWS) setSessionMarks(id, { name: "", pinned: false, unread: false });
  localStorage.clear();
});

test("the filter button closes its open menu when the press moves focus to it", async () => {
  await renderSidebar();
  fireEvent.click(filterButton());
  const menu = await screen.findByRole("menu");
  await waitFor(() => expect(menu).toContainElement(document.activeElement as HTMLElement));

  fireEvent.pointerDown(filterButton());
  act(() => filterButton().focus());
  fireEvent.pointerUp(filterButton());
  fireEvent.click(filterButton());

  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  expect(filterButton()).toHaveAttribute("aria-expanded", "false");
});

test("the filter button closes its open menu when the press drops focus to the page", async () => {
  await renderSidebar();
  fireEvent.click(filterButton());
  const menu = await screen.findByRole("menu");
  await waitFor(() => expect(menu).toContainElement(document.activeElement as HTMLElement));

  fireEvent.pointerDown(filterButton());
  act(() => (document.activeElement as HTMLElement).blur());
  fireEvent.pointerUp(filterButton());
  fireEvent.click(filterButton());

  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
});

test("focus leaving the filter menu for elsewhere closes it", async () => {
  await renderSidebar();
  fireEvent.click(filterButton());
  const menu = await screen.findByRole("menu");
  await waitFor(() => expect(menu).toContainElement(document.activeElement as HTMLElement));

  act(() => screen.getByRole("searchbox", { name: "Search sessions" }).focus());

  await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
});

test("the check mark is not part of a filter choice's name", async () => {
  await renderSidebar();
  fireEvent.click(filterButton());
  const menu = await screen.findByRole("menu");
  const all = within(menu).getByRole("menuitemradio", { name: "All" });
  expect(all).toHaveAttribute("aria-checked", "true");
  expect(all).toHaveTextContent("✓");
});

test("name matches in search sit in one group of their own", async () => {
  setSessionMarks("id-1", { name: "Alpha one" });
  setSessionMarks("id-2", { name: "Alpha two" });
  mocks.searchSessions.mockResolvedValue([
    { session: ROWS[2], matchedIn: "title", viaChild: null },
  ]);
  await renderSidebar();

  fireEvent.change(screen.getByRole("searchbox", { name: "Search sessions" }), {
    target: { value: "alpha" },
  });

  await screen.findByRole("heading", { name: "Matching names" });
  expect(screen.getAllByRole("option")).toHaveLength(3);
  const groups = within(screen.getByRole("listbox", { name: "Sessions" })).getAllByRole("group");
  expect(groups).toHaveLength(2);
  expect(
    within(groups[1])
      .getAllByRole("option")
      .map((o) => o.getAttribute("aria-label")),
  ).toEqual(["Alpha one", "Alpha two"]);
  expect(screen.queryAllByRole("heading", { name: "alpha" })).toHaveLength(0);
});

test("a filter whose rows sit only in hidden repositories says the filter matches nothing", async () => {
  localStorage.setItem("peroun.hiddenGroups", JSON.stringify(["alpha"]));
  setSessionMarks("id-1", { unread: true });
  localStorage.setItem("peroun.sessionFilter", "unread");
  await act(async () => {
    render(<SessionSidebar onSelect={() => {}} />);
  });
  await waitFor(() => expect(mocks.listSessions).toHaveBeenCalled());

  expect(await screen.findByText("No sessions match this filter.")).toBeInTheDocument();
  expect(screen.queryByText(/All repositories are hidden/)).not.toBeInTheDocument();
});

test("stored entries that are not well formed show nothing and are dropped on the next write", async () => {
  const sessions = { "id-1": { name: 7, unread: "yes", at: 1 }, "id-2": null };
  localStorage.setItem(META_KEY, JSON.stringify({ version: 1, sessions }));
  vi.resetModules();
  const meta = await import("../../src/workspace/sessionMeta");

  expect(meta.displayName("id-1", "Agent title")).toBe("Agent title");
  meta.setSessionMarks("id-3", { pinned: true });

  const saved = JSON.parse(localStorage.getItem(META_KEY) as string).sessions;
  expect(Object.keys(saved)).toEqual(["id-3"]);
  expect(meta.sessionMarks("id-1")).toBeUndefined();
  meta.setSessionMarks("id-3", { pinned: false });
});

test("a context menu event inside the open menu does not reach the webview", async () => {
  await renderSidebar();
  fireEvent.contextMenu(screen.getByRole("option", { name: "Fix the parser" }));
  const menu = await screen.findByRole("menu", { name: "Session" });

  expect(fireEvent.contextMenu(within(menu).getByRole("menuitem", { name: "Pin" }))).toBe(false);
});

test("a press on the filter button released elsewhere closes the menu", async () => {
  await renderSidebar();
  fireEvent.click(filterButton());
  const menu = await screen.findByRole("menu");
  await waitFor(() => expect(menu).toContainElement(document.activeElement as HTMLElement));

  fireEvent.pointerDown(filterButton());
  act(() => (document.activeElement as HTMLElement).blur());
  fireEvent.pointerUp(document.body);

  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
  expect(filterButton()).toHaveAttribute("aria-expanded", "false");
});

test("a cancelled press on the filter button closes the menu", async () => {
  await renderSidebar();
  fireEvent.click(filterButton());
  const menu = await screen.findByRole("menu");
  await waitFor(() => expect(menu).toContainElement(document.activeElement as HTMLElement));

  fireEvent.pointerDown(filterButton());
  act(() => filterButton().focus());
  fireEvent.pointerCancel(filterButton());

  expect(screen.queryByRole("menu")).not.toBeInTheDocument();
});

test("a press inside the filter menu released elsewhere leaves it open", async () => {
  await renderSidebar();
  fireEvent.click(filterButton());
  const menu = await screen.findByRole("menu");
  await waitFor(() => expect(menu).toContainElement(document.activeElement as HTMLElement));

  fireEvent.pointerDown(within(menu).getByRole("menuitemradio", { name: "Unread" }));
  fireEvent.pointerUp(document.body);

  expect(screen.getByRole("menu")).toBeInTheDocument();
});

test("stored marks of the wrong type do not show and do not break search", async () => {
  const sessions = { "id-1": { name: 7, unread: "yes", pinned: "yes", at: 1 }, "id-2": "x" };
  localStorage.setItem(META_KEY, JSON.stringify({ version: 1, sessions }));
  act(() => {
    dispatchEvent(new StorageEvent("storage", { key: META_KEY }));
  });
  await renderSidebar();

  const fix = screen.getByRole("option", { name: "Fix the parser" });
  expect(fix).not.toHaveAttribute("data-unread");
  expect(fix).not.toHaveAccessibleDescription(/Unread/);
  expect(screen.queryByRole("heading", { name: "Pinned" })).not.toBeInTheDocument();

  fireEvent.change(screen.getByRole("searchbox", { name: "Search sessions" }), {
    target: { value: "7" },
  });
  await waitFor(() => expect(mocks.searchSessions).toHaveBeenCalled());
  expect(screen.getByRole("listbox", { name: "Sessions" })).toBeInTheDocument();
});

test("a stored name of the wrong type leaves the rename field empty", async () => {
  const sessions = { "id-1": { name: 7, at: 1 } };
  localStorage.setItem(META_KEY, JSON.stringify({ version: 1, sessions }));
  act(() => {
    dispatchEvent(new StorageEvent("storage", { key: META_KEY }));
  });
  await renderSidebar();

  fireEvent.contextMenu(screen.getByRole("option", { name: "Fix the parser" }));
  fireEvent.click(await screen.findByRole("menuitem", { name: "Rename…" }));
  const dialog = await screen.findByRole("dialog", { name: "Rename session" });
  expect(within(dialog).getByRole("textbox", { name: "Session name" })).toHaveValue("");
  fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
});
