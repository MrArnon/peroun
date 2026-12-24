import "@testing-library/jest-dom/vitest";
import { act, cleanup, fireEvent, render, screen } from "@testing-library/react";
import { afterEach, expect, test, vi } from "vitest";
import type { SessionRow } from "../../src/api";
import * as api from "../../src/api";
import { groupSessions, listedSessions, NO_FOLDER, OTHER_SESSIONS } from "../../src/grouping";
import { isGroupCollapsed } from "../../src/groupPrefs";
import { SessionSidebar } from "../../src/SessionSidebar";

vi.mock("../../src/api", () => ({
  listSessions: vi.fn(),
  searchSessions: vi.fn(),
  sessionChildren: vi.fn(),
  onIndexUpdated: vi.fn(() => () => {}),
}));

const row = (id: string, cwd: string | null, updatedMs: number, userMessages = 1): SessionRow => ({
  id,
  parentId: null,
  title: `Session ${id}`,
  cwd,
  gitBranch: null,
  updatedMs,
  userMessages,
  childCount: 0,
});

afterEach(() => {
  cleanup();
  vi.restoreAllMocks();
  localStorage.removeItem("peroun.hiddenGroups");
});

test("the no-folder group is last even when newest, and keeps its key", () => {
  const groups = groupSessions([
    row("n1", null, 900),
    row("a1", "/w/alpha", 100),
    row("b1", "C:\\w\\beta", 500),
  ]);
  expect(groups.map((g) => [g.key, g.label])).toEqual([
    ["beta", "beta"],
    ["alpha", "alpha"],
    [NO_FOLDER, OTHER_SESSIONS],
  ]);
});

test("listed sessions keep rows with a user message, in order", () => {
  const rows = [row("a", "/w/x", 3), row("b", "/w/x", 2, 0), row("c", null, 1, 2)];
  expect(listedSessions(rows).map((r) => r.id)).toEqual(["a", "c"]);
});

test("a group that starts collapsed follows only the expanded list", () => {
  const base = { collapsed: [] as string[], expanded: [] as string[], startsCollapsed: true };
  expect(isGroupCollapsed("k", { ...base, collapseByDefault: false })).toBe(true);
  expect(isGroupCollapsed("k", { ...base, collapseByDefault: false, collapsed: ["k"] })).toBe(true);
  expect(isGroupCollapsed("k", { ...base, collapseByDefault: false, expanded: ["k"] })).toBe(false);
});

test("a group whose name has a space is named by its heading", async () => {
  vi.mocked(api.listSessions).mockResolvedValue([row("f1", "/w/My repo", 10)]);
  render(<SessionSidebar />);
  expect(await screen.findByRole("group", { name: "My repo" })).toBeInTheDocument();
});

test("a heading id never matches another group's body id", async () => {
  vi.mocked(api.listSessions).mockResolvedValue([
    row("a1", "/w/alpha", 20),
    row("b1", "/w/body-alpha", 10),
  ]);
  const { container } = render(<SessionSidebar />);
  expect(await screen.findByRole("group", { name: "alpha" })).toBeInTheDocument();
  expect(screen.getByRole("group", { name: "body-alpha" })).toBeInTheDocument();
  const ids = [...container.querySelectorAll("[id]")].map((el) => el.id);
  expect(new Set(ids).size).toBe(ids.length);
  const alpha = screen.getByRole("button", { name: "alpha" });
  const body = document.getElementById(alpha.getAttribute("aria-controls") ?? "");
  expect(body).toContainElement(screen.getByRole("option", { name: "Session a1" }));
});

test("a hide that fails to store leaves no focus target for a later list change", async () => {
  vi.mocked(api.listSessions).mockResolvedValue([
    row("a1", "/w/alpha", 20),
    row("b1", "/w/beta", 10),
  ]);
  render(
    <>
      <button type="button">Elsewhere</button>
      <SessionSidebar />
    </>,
  );
  fireEvent.click(await screen.findByRole("button", { name: "Options for alpha" }));
  const setItem = vi.spyOn(Storage.prototype, "setItem").mockImplementation(() => {
    throw new Error("full");
  });
  fireEvent.click(screen.getByRole("menuitem", { name: "Hide this repository" }));
  setItem.mockRestore();
  expect(screen.getByRole("button", { name: "alpha" })).toBeInTheDocument();

  const elsewhere = screen.getByRole("button", { name: "Elsewhere" });
  elsewhere.focus();
  act(() => {
    localStorage.setItem("peroun.hiddenGroups", JSON.stringify(["beta"]));
    window.dispatchEvent(new StorageEvent("storage", { key: "peroun.hiddenGroups" }));
  });
  expect(screen.queryByRole("button", { name: "beta" })).not.toBeInTheDocument();
  expect(elsewhere).toHaveFocus();
});
