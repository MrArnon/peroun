import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen, within } from "@testing-library/react";
import { afterEach, beforeEach, expect, test, vi } from "vitest";
import * as api from "../src/api";
import { SessionSidebar } from "../src/SessionSidebar";
import { StatusBar } from "../src/StatusBar";

vi.mock("../src/api", () => ({
  listSessions: vi.fn(),
  searchSessions: vi.fn(),
  sessionChildren: vi.fn(),
  indexStatus: vi.fn(),
  onIndexUpdated: vi.fn(),
}));

type Row = {
  id: string;
  parentId: string | null;
  title: string;
  cwd: string | null;
  gitBranch: string | null;
  updatedMs: number;
  userMessages: number;
  childCount: number;
};

const row = (
  id: string,
  title: string,
  cwd: string | null,
  updatedMs: number,
  extra: Partial<Row> = {},
): Row => ({
  id,
  parentId: null,
  title,
  cwd,
  gitBranch: null,
  updatedMs,
  userMessages: 1,
  childCount: 0,
  ...extra,
});

const idle = { indexing: false, filesDone: 0, filesTotal: 0, sessions: 0, lastError: null };

let indexUpdated: (() => void) | null = null;

beforeEach(() => {
  vi.useFakeTimers();
  indexUpdated = null;
  vi.mocked(api.listSessions).mockResolvedValue([]);
  vi.mocked(api.searchSessions).mockResolvedValue([]);
  vi.mocked(api.sessionChildren).mockResolvedValue([]);
  vi.mocked(api.indexStatus).mockResolvedValue(idle);
  vi.mocked(api.onIndexUpdated).mockImplementation((cb: () => void) => {
    indexUpdated = cb;
    return () => {};
  });
});

afterEach(() => {
  cleanup();
  vi.useRealTimers();
  vi.clearAllMocks();
});

const flush = async (ms = 0) => {
  await act(async () => {
    await vi.advanceTimersByTimeAsync(ms);
  });
};

const renderSidebar = async (onSelect: (id: string) => void = () => {}) => {
  render(<SessionSidebar onSelect={onSelect} />);
  await flush();
};

const searchBox = () => screen.getByRole("searchbox", { name: "Search sessions" });

test("groups_by_repo_newest_first", async () => {
  vi.mocked(api.listSessions).mockResolvedValue([
    row("a1", "Alpha old", "/work/alpha", 100),
    row("b1", "Beta newest", "/work/beta", 900),
    row("a2", "Alpha new", "/work/alpha", 500),
  ]);
  await renderSidebar();

  expect(api.listSessions).toHaveBeenCalledWith({ repo: null, limit: 500, offset: 0 });
  const headings = screen.getAllByRole("heading", { level: 2 }).map((h) => h.textContent);
  expect(headings).toEqual(["beta", "alpha"]);
  const names = screen
    .getAllByRole("option")
    .map((o) => o.getAttribute("aria-label") ?? o.textContent ?? "");
  const order = ["Beta newest", "Alpha new", "Alpha old"];
  const positions = order.map((t) => names.findIndex((n) => n.includes(t)));
  expect(positions.every((p) => p >= 0)).toBe(true);
  expect([...positions].sort((x, y) => x - y)).toEqual(positions);
  expect(
    within(screen.getByRole("listbox", { name: "Sessions" })).getAllByRole("option"),
  ).toHaveLength(3);
});

test("no_folder_label", async () => {
  vi.mocked(api.listSessions).mockResolvedValue([row("n1", "Loose chat", null, 10)]);
  await renderSidebar();

  expect(screen.getByRole("heading", { level: 2, name: "Other sessions" })).toBeInTheDocument();
  expect(screen.queryByRole("heading", { level: 2, name: "(no folder)" })).not.toBeInTheDocument();
  expect(screen.queryByRole("option", { name: "Loose chat" })).not.toBeInTheDocument();
  fireEvent.click(screen.getByRole("button", { name: "Other sessions" }));
  expect(screen.getByRole("option", { name: "Loose chat" })).toBeInTheDocument();
});

test("expand_subagents_calls_children", async () => {
  vi.mocked(api.listSessions).mockResolvedValue([
    row("p1", "Parent", "/work/alpha", 100, { childCount: 2 }),
    row("p2", "Solo parent", "/work/beta", 50, { childCount: 1 }),
  ]);
  vi.mocked(api.sessionChildren).mockResolvedValue([
    row("c1", "Child one", "/work/alpha", 90, { parentId: "p1" }),
    row("c2", "Child two", "/work/alpha", 80, { parentId: "p1" }),
  ]);
  await renderSidebar();

  expect(screen.getByRole("button", { name: "1 subagent" })).toBeInTheDocument();
  expect(screen.queryByRole("option", { name: "Child one" })).not.toBeInTheDocument();
  expect(api.sessionChildren).not.toHaveBeenCalled();

  fireEvent.click(screen.getByRole("button", { name: "2 subagents" }));
  await flush();

  expect(api.sessionChildren).toHaveBeenCalledWith("p1");
  expect(screen.getByRole("option", { name: "Child one" })).toBeInTheDocument();
  expect(screen.getByRole("option", { name: "Child two" })).toBeInTheDocument();
});

test("search_debounced_150ms", async () => {
  vi.mocked(api.listSessions).mockResolvedValue([row("a1", "Alpha", "/work/alpha", 100)]);
  await renderSidebar();

  fireEvent.change(searchBox(), { target: { value: "needle" } });
  await flush(149);
  expect(api.searchSessions).not.toHaveBeenCalled();

  await flush(1);
  expect(api.searchSessions).toHaveBeenCalledTimes(1);
  expect(api.searchSessions).toHaveBeenCalledWith("needle", 50);
});

test("subagent_hit_badge", async () => {
  const parent = row("p1", "Parent hit", "/work/alpha", 100);
  const direct = row("d1", "Direct hit", "/work/alpha", 90);
  vi.mocked(api.listSessions).mockResolvedValue([parent, direct]);
  vi.mocked(api.searchSessions).mockResolvedValue([
    { session: parent, matchedIn: "prompt", viaChild: "c1" },
    { session: direct, matchedIn: "title", viaChild: null },
  ]);
  await renderSidebar();

  fireEvent.change(searchBox(), { target: { value: "hit" } });
  await flush(150);

  const viaChild = screen.getByRole("option", { name: "Parent hit" });
  const plain = screen.getByRole("option", { name: "Direct hit" });
  expect(within(viaChild).getByText("in subagent")).toBeInTheDocument();
  expect(within(plain).queryByText("in subagent")).not.toBeInTheDocument();
  expect(screen.getAllByText("in subagent")).toHaveLength(1);
});

test("clear_search_restores_list", async () => {
  const alpha = row("a1", "Alpha", "/work/alpha", 100);
  const beta = row("b1", "Beta", "/work/beta", 200);
  vi.mocked(api.listSessions).mockResolvedValue([alpha, beta]);
  vi.mocked(api.searchSessions).mockResolvedValue([
    { session: alpha, matchedIn: "title", viaChild: null },
  ]);
  await renderSidebar();

  fireEvent.change(searchBox(), { target: { value: "alpha" } });
  await flush(150);
  expect(screen.getAllByRole("option")).toHaveLength(1);
  expect(screen.queryByRole("option", { name: "Beta" })).not.toBeInTheDocument();

  fireEvent.change(searchBox(), { target: { value: "" } });
  await flush(150);
  expect(screen.getAllByRole("option")).toHaveLength(2);
  expect(screen.getByRole("option", { name: "Beta" })).toBeInTheDocument();
  expect(screen.getByRole("heading", { level: 2, name: "beta" })).toBeInTheDocument();
});

test("refetch_on_index_updated", async () => {
  vi.mocked(api.listSessions).mockResolvedValue([row("a1", "Alpha", "/work/alpha", 100)]);
  await renderSidebar();
  expect(api.onIndexUpdated).toHaveBeenCalled();
  const calls = vi.mocked(api.listSessions).mock.calls.length;

  vi.mocked(api.listSessions).mockResolvedValue([
    row("a1", "Alpha", "/work/alpha", 100),
    row("z1", "Fresh arrival", "/work/alpha", 300),
  ]);
  expect(indexUpdated).not.toBeNull();
  await act(async () => {
    indexUpdated?.();
  });
  await flush();

  expect(vi.mocked(api.listSessions).mock.calls.length).toBeGreaterThan(calls);
  expect(screen.getByRole("option", { name: "Fresh arrival" })).toBeInTheDocument();
});

test("keyboard_select", async () => {
  const onSelect = vi.fn();
  vi.mocked(api.listSessions).mockResolvedValue([
    row("s1", "First", "/work/alpha", 300),
    row("s2", "Second", "/work/alpha", 200),
    row("s3", "Third", "/work/alpha", 100),
  ]);
  await renderSidebar(onSelect);

  const first = screen.getByRole("option", { name: "First" });
  act(() => first.focus());
  expect(first).toHaveFocus();

  fireEvent.keyDown(first, { key: "ArrowDown" });
  const second = screen.getByRole("option", { name: "Second" });
  expect(second).toHaveFocus();

  fireEvent.keyDown(second, { key: "ArrowDown" });
  fireEvent.keyDown(screen.getByRole("option", { name: "Third" }), { key: "ArrowUp" });
  expect(second).toHaveFocus();

  fireEvent.keyDown(second, { key: "Enter" });
  expect(onSelect).toHaveBeenCalledTimes(1);
  expect(onSelect).toHaveBeenCalledWith("s2");

  fireEvent.click(screen.getByRole("option", { name: "Third" }));
  expect(onSelect).toHaveBeenLastCalledWith("s3");
  expect(screen.getByRole("option", { name: "Third" })).toHaveAttribute("aria-selected", "true");
});

test("status_bar_indexing_and_idle", async () => {
  vi.mocked(api.indexStatus).mockResolvedValue({
    indexing: true,
    filesDone: 3,
    filesTotal: 10,
    sessions: 7,
    lastError: null,
  });
  const view = render(<StatusBar />);
  await flush();
  expect(screen.getByRole("status")).toHaveTextContent("Indexing 3/10");

  view.unmount();
  vi.mocked(api.listSessions).mockResolvedValue([]);
  vi.mocked(api.indexStatus).mockResolvedValue({
    indexing: false,
    filesDone: 50,
    filesTotal: 50,
    sessions: 42,
    lastError: null,
  });
  render(<StatusBar />);
  await flush();
  expect(screen.getByRole("status")).toHaveTextContent("42 sessions");
  expect(screen.getByRole("status")).not.toHaveTextContent("Indexing");
});
