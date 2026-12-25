import "@testing-library/jest-dom/vitest";
import { cleanup, fireEvent, render, screen, waitFor, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import { SessionSidebar } from "../../src/SessionSidebar";
import { setSessionMarks } from "../../src/workspace/sessionMeta";
import { mocks } from "../workspace/helpers";

vi.mock("../../src/api", async () => (await import("../workspace/helpers")).createApiMock());

const FILTER_KEY = "peroun.sessionFilter";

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
  row("id-4", "Gamma notes", "/work/gamma", 300),
];
const TITLES = Object.fromEntries(ROWS.map((r) => [r.id, r.title]));

const CHOICES = ["All", "Needs you", "Running", "Unread", "Pinned", "Archived"];

type LiveStates = Readonly<Record<string, "needsYou" | "running">>;

const renderSidebar = async (liveStates?: LiveStates) => {
  const view = render(<SessionSidebar onSelect={() => {}} liveStates={liveStates} />);
  await waitFor(() => expect(mocks.listSessions).toHaveBeenCalled());
  return view;
};

const shownTitles = () =>
  screen
    .queryAllByRole("option")
    .map((o) => o.getAttribute("aria-label") ?? o.textContent ?? "")
    .map((label) => Object.values(TITLES).find((t) => label.includes(t)) ?? label);

const expectShown = async (ids: string[]) => {
  await waitFor(() => expect(shownTitles().sort()).toEqual(ids.map((id) => TITLES[id]).sort()));
};

const openFilter = async (current: string) => {
  fireEvent.click(screen.getByRole("button", { name: `Filter: ${current}` }));
  return screen.findByRole("menu");
};

const pick = async (current: string, choice: string) => {
  const menu = await openFilter(current);
  fireEvent.click(within(menu).getByRole("menuitemradio", { name: choice }));
  await waitFor(() => expect(screen.queryByRole("menu")).not.toBeInTheDocument());
  expect(screen.getByRole("button", { name: `Filter: ${choice}` })).toBeInTheDocument();
};

const storedFilter = () => {
  const raw = localStorage.getItem(FILTER_KEY);
  if (raw === null) return null;
  try {
    return JSON.parse(raw) as unknown;
  } catch {
    return raw;
  }
};

beforeEach(() => {
  localStorage.clear();
  mocks.listSessions.mockResolvedValue(ROWS);
  mocks.searchSessions.mockResolvedValue([]);
});

afterEach(() => {
  cleanup();
  for (const id of Object.keys(TITLES)) {
    setSessionMarks(id, { name: "", pinned: false, archived: false, unread: false });
  }
  localStorage.clear();
});

test("filter_menu_lists_choices", async () => {
  await renderSidebar();
  await expectShown(["id-1", "id-2", "id-3", "id-4"]);
  expect(screen.getByRole("searchbox", { name: "Search sessions" })).toBeInTheDocument();

  const menu = await openFilter("All");
  const items = within(menu).getAllByRole("menuitemradio");
  expect(items).toEqual(CHOICES.map((name) => within(menu).getByRole("menuitemradio", { name })));
  expect(within(menu).getByRole("menuitemradio", { name: "All" })).toHaveAttribute(
    "aria-checked",
    "true",
  );
  for (const name of CHOICES.slice(1)) {
    expect(within(menu).getByRole("menuitemradio", { name })).toHaveAttribute(
      "aria-checked",
      "false",
    );
  }
});

test("filters_by_marks", async () => {
  setSessionMarks("id-1", { unread: true });
  setSessionMarks("id-2", { pinned: true });
  setSessionMarks("id-3", { archived: true });
  await renderSidebar();
  await expectShown(["id-1", "id-2", "id-4"]);

  await pick("All", "Unread");
  await expectShown(["id-1"]);

  await pick("Unread", "Pinned");
  await expectShown(["id-2"]);

  await pick("Pinned", "Archived");
  await expectShown(["id-3"]);

  await pick("Archived", "All");
  await expectShown(["id-1", "id-2", "id-4"]);
});

test("filters_by_live_state", async () => {
  await renderSidebar({ "id-2": "needsYou", "id-3": "running" });
  await expectShown(["id-1", "id-2", "id-3", "id-4"]);

  await pick("All", "Needs you");
  await expectShown(["id-2"]);

  await pick("Needs you", "Running");
  await expectShown(["id-3"]);
});

test("empty_filter_says_so", async () => {
  await renderSidebar();
  await expectShown(["id-1", "id-2", "id-3", "id-4"]);
  expect(screen.queryByText("No sessions match this filter.")).not.toBeInTheDocument();

  await pick("All", "Unread");

  expect(await screen.findByText("No sessions match this filter.")).toBeInTheDocument();
  expect(screen.queryAllByRole("option")).toHaveLength(0);
});

test("filter_is_kept", async () => {
  setSessionMarks("id-2", { pinned: true });
  const first = await renderSidebar();
  await expectShown(["id-1", "id-2", "id-3", "id-4"]);

  await pick("All", "Pinned");
  await expectShown(["id-2"]);
  expect(storedFilter()).toBe("pinned");

  first.unmount();
  await renderSidebar();
  expect(await screen.findByRole("button", { name: "Filter: Pinned" })).toBeInTheDocument();
  await expectShown(["id-2"]);
});

test("search_matches_custom_names", async () => {
  setSessionMarks("id-2", { name: "Alpha work" });
  setSessionMarks("id-4", { name: "my Alpha copy" });
  mocks.searchSessions.mockResolvedValue([
    { session: ROWS[2], matchedIn: "title", viaChild: null },
    { session: ROWS[3], matchedIn: "prompt", viaChild: null },
  ]);
  await renderSidebar();
  expect(await screen.findByRole("option", { name: "Alpha work" })).toBeInTheDocument();

  fireEvent.change(screen.getByRole("searchbox", { name: "Search sessions" }), {
    target: { value: "alpha" },
  });

  await waitFor(() => expect(mocks.searchSessions).toHaveBeenCalledWith("alpha", 50));
  await waitFor(() =>
    expect(screen.queryByRole("option", { name: "Fix the parser" })).not.toBeInTheDocument(),
  );
  await waitFor(() => expect(screen.getAllByRole("option")).toHaveLength(3));
  const order = ["Beta chores", "my Alpha copy", "Alpha work"];
  const options = order.map((name) => screen.getByRole("option", { name }));
  expect(options).toHaveLength(3);
  expect(screen.getAllByRole("option", { name: "Alpha work" })).toHaveLength(1);
  expect(screen.getAllByRole("option")).toEqual(options);
});
